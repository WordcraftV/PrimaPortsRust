//! Collecteur Linux : ce qui est branché sur le PC, dans le même format que sous Windows.
use super::sysfs::{read, Root};
use super::usb::{category, inputs, is_phone, Access, Topology, Usb};
use super::{audio, bluetooth, display, net, power, storage, typec};
use crate::live::EjectResult;
use crate::model::{now_iso, Computer, Device, Keyboard, Link, Port, Power, Snapshot};
use crate::names::vendor_name;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Relevés d'un instant, sans collecte complète
pub mod system {
    pub use super::net::{allow_wifi_details, net_samples, want_wifi_details};
    pub use super::power::power_now;
    pub use crate::live::{NetSample, PowerNow};
}

pub struct Collector {
    root: Root,
    computer: Option<Computer>,
    /// Portable ; d'un seul bloc (portable ou tout-en-un)
    shape: Option<(bool, bool)>,
    /// Appareil USB (« 1-4.2 ») → numéro de branchement et identifiant, gardé tant qu'il reste branché
    ids: HashMap<String, (i64, String)>,
}

impl Default for Collector {
    fn default() -> Self {
        Self::new()
    }
}

/// Éjecte un appareil USB (identifiant donné par une collecte). Peut durer plusieurs minutes : tout ce qui attend d'être écrit
/// sur la clé l'est d'abord.
pub fn eject(target: &str) -> EjectResult {
    storage::eject(&Root::default(), target)
}

/// Où est branché un appareil USB
struct Place {
    port: Option<usize>,
    /// Hubs traversés, du plus proche de l'appareil au plus proche du PC
    hubs: Vec<String>,
    /// Un de ces hubs a sa propre alimentation
    powered: bool,
    /// Station Thunderbolt dont le contrôleur USB porte l'appareil
    dock: Option<String>,
}

impl Collector {
    pub fn new() -> Self {
        Self::at("/")
    }
    /// Lit une autre arborescence que celle du PC (essais)
    pub fn at(dir: impl Into<std::path::PathBuf>) -> Self {
        Collector { root: Root::at(dir), computer: None, shape: None, ids: HashMap::new() }
    }

    pub fn collect(&mut self) -> Snapshot {
        let root = self.root.clone();
        let root = &root;
        let (laptop, one_piece) = *self.shape.get_or_insert_with(|| {
            let laptop = power::is_laptop(root);
            (laptop, laptop || power::is_all_in_one(root))
        });
        let usb = Topology::read(root);
        let sockets = typec::read_all(root);
        let supplies = power::supplies(root);
        self.assign_ids(&usb);
        let id = |d: &Usb| self.ids[&d.name].1.clone();

        // ------------------------------------------------------------ prises du PC
        let (mut ports, lane_port, socket_port) = find_ports(&usb, &sockets, one_piece);
        let place = |d: &Usb| -> Place {
            let chain = usb.chain(d);
            let lane = usb.lane(d);
            let dock = lane.map(|i| &usb.lanes[i]).filter(|l| l.external).map(|l| format!("DOCK:{}", l.controller));
            Place {
                port: lane.and_then(|i| lane_port.get(&i).copied()),
                hubs: chain[1..].iter().map(|h| hub_name(h)).collect(),
                powered: dock.is_some() || chain[1..].iter().any(|h| h.self_powered),
                dock,
            }
        };
        // Ajoute à un appareil sa prise, sa vitesse et sa puissance déclarée
        let set_usb_info = |d: &mut Device, u: &Usb, ports: &mut Vec<Port>| {
            let at = place(u);
            if let Some(p) = at.port {
                d.port_type = Some(ports[p].kind.clone());
                d.port_ref = Some(ports[p].id.clone());
                ports[p].device_id.get_or_insert_with(|| d.id.clone());
            }
            if !at.hubs.is_empty() {
                d.add_info("via", at.hubs.join(" → "));
            }
            d.powered_by_hub = at.powered;
            d.dock = at.dock;
            d.speed_mbps = (u.speed > 0.0).then_some(u.speed);
            d.capable_mbps = u.capable;
            if u.max_ma >= 0 {
                d.milliamps = Some(u.max_ma);
                d.self_powered = u.self_powered && u.max_ma == 0;
                if !d.self_powered {
                    d.watts = Some((u.max_ma as f64 * 5.0 / 1000.0 * 100.0).round() / 100.0);
                }
            }
        };

        let mut devices: Vec<Device> = Vec::new();
        let mut keyboards: Vec<Keyboard> = Vec::new();
        let external: Vec<&Usb> = usb.devices.iter().filter(|d| !d.is_hub() && !d.is_billboard() && usb.is_external(d, one_piece)).collect();
        let adapters = net::adapters(root);

        // ------------------------------------------------------------ appareils USB
        for &u in &external {
            let entries = inputs(u);
            let name = u.product.clone().or_else(|| u.vendor()).unwrap_or_else(|| format!("USB {:04X}:{:04X}", u.vid, u.pid));
            // Avant le tri qui suit : une clé piégée peut être à la fois carte réseau, disque et clavier
            if entries.iter().any(|i| i.can_type()) {
                keyboards.push(Keyboard { id: id(u), name: name.clone() });
            }
            if u.is_storage() || adapters.iter().any(|a| usb.owner(&a.device).is_some_and(|o| o.name == u.name)) {
                continue; // traité avec les disques ou le réseau
            }
            let mut d = Device::new(id(u), category(u, &entries), name, "usb");
            d.vendor = u.vendor();
            d.status = if u.authorized { "connected" } else { "error" }.into();
            // Souris ou casque sans fil derrière son récepteur : le pilote connaît souvent son nom et sa pile
            let wireless: Vec<&power::Supply> = supplies.iter().filter(|s| s.of_device() && s.dir.starts_with(&u.dir)).collect();
            let mut functions: Vec<String> = Vec::new();
            for f in wireless.iter().filter_map(|s| s.model().map(String::from)).chain(entries.iter().map(|i| i.name.clone())).chain(u.interfaces.iter().filter_map(|i| i.label.clone())) {
                if !f.is_empty() && f != d.name && !functions.contains(&f) && functions.len() < 12 {
                    functions.push(f);
                }
            }
            d.add_info("usbId", format!("VID {} · PID {:04X}", u.vid4(), u.pid));
            d.add_info("functions", functions.join(", "));
            d.add_info("driver", u.drivers().join(", "));
            d.add_info("state", if u.authorized { "ok" } else { "blocked" });
            d.battery = wireless.iter().filter_map(|s| s.percent()).min();
            set_usb_info(&mut d, u, &mut ports);
            devices.push(d);
        }

        // ------------------------------------------------------------ stockage USB (clés, disques externes)
        let mut seen: HashMap<String, u32> = HashMap::new();
        for disk in storage::disks(root, &usb) {
            let Some(&u) = external.iter().find(|d| d.name == disk.usb) else { continue }; // disque interne relié en USB
            // Un lecteur de cartes montre un disque par emplacement
            let n = seen.entry(u.name.clone()).and_modify(|n| *n += 1).or_insert(1);
            let own = if *n > 1 { format!("{}#{n}", id(u)) } else { id(u) };
            let mut d = Device::new(own, "storage", if disk.model.is_empty() { u.product.clone().unwrap_or_default() } else { disk.model }, "usb");
            d.vendor = u.vendor();
            if disk.size > 0.0 {
                d.add_info("capacity", disk.size);
            }
            d.add_info("media", if disk.removable { "removable" } else { "external" });
            d.add_info("serial", u.serial.clone().unwrap_or_default());
            let (mut total, mut free) = (0.0, 0.0);
            for v in &disk.volumes {
                let letter = v.mount.file_name().map(|n| super::sysfs::clean(&n.to_string_lossy())).unwrap_or_else(|| "/".into());
                let label = if v.label.is_empty() || v.label == letter { Value::Null } else { json!(v.label) };
                d.info.push(("volume".into(), json!({ "letter": letter, "label": label, "fs": v.fs, "size": v.size, "free": v.free })));
                total += v.size;
                free += v.free;
            }
            if total > 0.0 {
                d.usage = Some((100.0 * (1.0 - free / total)).round() as i64);
            }
            set_usb_info(&mut d, u, &mut ports);
            d.eject = Some(storage::target(u));
            devices.push(d);
        }

        // ------------------------------------------------------------ écrans externes
        let screens = display::screens(root);
        let has_usbc = ports.iter().any(|p| p.kind == "usb-c");
        let mut raw_displays = Vec::new();
        // Une seule prise USB‑C transporte une image, et un seul écran externe : c'est forcément lui
        let carrying: Vec<&str> = sockets.iter().filter(|t| t.video).map(|t| t.name.as_str()).collect();
        let dp = screens.iter().filter(|s| s.connection == Some("dp")).count();
        for s in &screens {
            let model = if s.model.is_empty() { "INCONNU" } else { &s.model };
            let did = format!("DISPLAY\\{model}\\0&{}-{}", s.gpu, s.connector);
            let socket = s.typec.as_deref().or(if s.connection == Some("dp") && dp == 1 && carrying.len() == 1 { Some(carrying[0]) } else { None });
            raw_displays.push(json!({ "instance": did, "connector": s.connector, "typec": s.typec, "output": s.output(), "mode": s.mode.map(|m| m.info()) }));
            let Some(conn) = s.connection else { continue }; // intégré ou virtuel
            let name = [&s.edid.name, &s.model, &s.connector].into_iter().find(|n| !n.is_empty()).cloned().unwrap_or_default();
            let mut d = Device::new(did, "display", name, conn);
            d.vendor = (!s.edid.vendor.is_empty()).then(|| s.edid.vendor.clone());
            d.add_info("model", s.model.clone());
            d.add_info("diagonal", s.edid.diagonal.map(Value::from).unwrap_or(Value::Null));
            d.add_info("serial", s.edid.serial.clone());
            if s.edid.year > 1990 {
                d.add_info("made", json!({ "year": s.edid.year, "week": s.edid.week }));
            }
            if conn == "dp" && has_usbc {
                d.add_info("note", "usbc-dp");
            }
            d.add_info("mode", s.mode.map(|m| m.info()).unwrap_or(Value::Null));
            d.port_type = Some(conn.into());
            d.output = Some(s.output());
            d.port_seen = socket.and_then(|t| socket_port.get(t)).map(|&p| ports[p].id.clone());
            devices.push(d);
        }

        // ------------------------------------------------------------ Bluetooth (appareils connectés)
        for b in bluetooth::connected(root) {
            let raw: String = b.address.chars().filter(char::is_ascii_hexdigit).collect();
            let mut d = Device::new(format!("{}\\DEV_{raw}", if b.low_energy { "BTHLE" } else { "BTHENUM" }), b.category, b.name, if b.low_energy { "bluetooth-le" } else { "bluetooth" });
            d.tags = vec!["bluetooth".into()];
            d.add_info("btAddress", b.address.clone());
            d.port_type = Some("bluetooth".into());
            d.battery = b.battery.or_else(|| supplies.iter().find(|s| s.serial().is_some_and(|x| x.eq_ignore_ascii_case(&b.address))).and_then(|s| s.percent()));
            devices.push(d);
        }

        // ------------------------------------------------------------ prises jack du PC
        let jacks = if root.is_real() { audio::jacks(&audio::cards(root, |d| usb.owner(d).is_some_and(|u| usb.is_external(u, one_piece)))) } else { vec![] };
        for j in audio::plugged(&jacks) {
            let mut d = Device::new(format!("JACK:{}", j.name), "audio", j.name, "jack");
            d.name_key = Some(if j.input { "jackIn" } else { "jackOut" }.into());
            d.add_info("role", if j.input { "in" } else { "out" });
            d.port_type = Some("jack".into());
            devices.push(d);
        }

        // ------------------------------------------------------------ stations Thunderbolt 3 (contrôleur USB à part)
        let mut controllers: Vec<&str> = usb.lanes.iter().filter(|l| l.external).map(|l| l.controller.as_str()).collect();
        controllers.dedup();
        let routers = if controllers.is_empty() { vec![] } else { display::thunderbolt(root) };
        for c in &controllers {
            let mut d = Device::new(format!("DOCK:{c}"), "dock", "", "thunderbolt");
            d.name_key = Some("dockTb".into());
            // Une seule station Thunderbolt : son nom est celui qu'elle donne
            if let ([(_, maker, model)], 1) = (routers.as_slice(), controllers.len()) {
                d.vendor = (!maker.is_empty()).then(|| maker.clone());
                if !model.is_empty() {
                    (d.name, d.name_key) = (model.clone(), None);
                }
            }
            d.port_type = Some("thunderbolt".into());
            d.self_powered = true;
            let inner = usb.lanes.iter().filter(|l| l.controller == *c).filter_map(|l| usb.device(l.device.as_deref()?)).next();
            d.vendor = d.vendor.or_else(|| inner.and_then(|u| vendor_name(&u.vid4())).map(String::from));
            devices.push(d);
        }

        // ------------------------------------------------------------ réseau : câble, Wi‑Fi, réseau mobile, partage de connexion
        for a in &adapters {
            let owner = usb.owner(&a.device);
            let conn = match a.kind {
                net::NetKind::Wifi => "wifi",
                net::NetKind::Cellular => "cellular",
                net::NetKind::Bluetooth => "bluetooth-pan",
                // Téléphone qui partage sa connexion par câble USB (Android, iPhone)
                net::NetKind::Wired if matches!(a.driver.as_str(), "rndis_host" | "ipheth") || owner.is_some_and(is_phone) => "usb-tether",
                net::NetKind::Wired if owner.is_some() => "ethernet-usb",
                net::NetKind::Wired => "ethernet",
            };
            let fallback = || match a.kind {
                net::NetKind::Wifi => "Wi‑Fi".into(),
                net::NetKind::Bluetooth => "Bluetooth".into(),
                net::NetKind::Cellular => "4G / 5G".into(),
                net::NetKind::Wired => "Ethernet".to_string(),
            };
            let name = owner.and_then(|u| u.product.clone()).or_else(|| Some(a.description.clone()).filter(|d| !d.is_empty())).unwrap_or_else(fallback);
            let mut d = Device::new(a.id.clone(), "network", name, conn);
            if conn == "usb-tether" {
                d.name_key = Some("usbTether".into());
            }
            d.vendor = owner.and_then(Usb::vendor);
            d.add_info("iface", a.name.clone());
            d.add_info("mac", a.mac.clone());
            if let Some(w) = &a.wifi {
                w.describe(&mut d);
            }
            match (a.kind, owner) {
                (net::NetKind::Wired, Some(u)) => {
                    if usb.is_external(u, one_piece) {
                        set_usb_info(&mut d, u, &mut ports);
                    } else {
                        d.port_type = Some("ethernet".into());
                    }
                }
                (net::NetKind::Wired, None) => match controllers.as_slice() {
                    // Carte réseau PCI Express d'une station Thunderbolt
                    [c] if read(&a.device, "removable").as_deref() == Some("removable") => d.dock = Some(format!("DOCK:{c}")),
                    _ => d.port_type = Some("ethernet".into()),
                },
                (net::NetKind::Wifi, _) => d.port_type = Some("wifi".into()),
                (net::NetKind::Cellular, _) => d.port_type = Some("cellular".into()),
                (net::NetKind::Bluetooth, _) => d.port_type = Some("bluetooth".into()),
            }
            d.speed_mbps = (a.mbps > 0.0).then_some(a.mbps); // vitesse de la liaison, pas celle de l'adaptateur USB
            devices.push(d);
        }

        // ------------------------------------------------------------ ce qui est branché directement sur chaque prise
        for (pi, p) in ports.iter_mut().enumerate() {
            let mut top: Vec<&Usb> = lane_port.iter().filter(|(_, &x)| x == pi).filter_map(|(&l, _)| usb.device(usb.lanes[l].device.as_deref()?)).collect();
            top.sort_by_key(|d| (d.speed < 5000.0, d.name.clone())); // voie USB 3 d'abord
            p.link = link(&usb, &top);
        }

        // ------------------------------------------------------------ alimentation
        let r = power::reading(&supplies);
        let r1 = |v: f64| (v * 10.0).round() / 10.0;
        let charge_w = r.battery.rate.filter(|w| r.battery.charging && *w > 0).map(|w| r1(w as f64 / 1000.0));
        let out_w = r.battery.rate.filter(|w| *w < 0).map(|w| r1(-(w as f64) / 1000.0));
        let (draw_w, drain_w) = if r.on_ac { (None, out_w) } else { (out_w, None) };
        if r.on_ac {
            devices.push(Device::mains(laptop, r.has_battery, charge_w));
        }
        // Prise USB‑C par laquelle le PC est alimenté, s'il n'y en a qu'une
        let feeding: Vec<&typec::TypeC> = sockets.iter().filter(|t| t.powers_pc && r.on_ac).collect();
        let feeding = if feeding.len() == 1 { Some(feeding[0]) } else { None };
        let left = r.battery.rate.zip(r.battery.remaining_mwh).filter(|(w, _)| !r.on_ac && *w < -500).map(|(w, wh)| wh as i64 * 60 / -(w as i64));
        let power = Power {
            on_ac: r.on_ac,
            has_battery: r.has_battery,
            laptop: Some(laptop),
            battery_percent: r.percent,
            charging: r.battery.charging,
            charge_w,
            draw_w,
            drain_w,
            voltage: r.battery.voltage_mv.map(|v| (v as f64 / 10.0).round() / 100.0),
            capacity_wh: r.battery.full_mwh.map(|v| r1(v as f64 / 1000.0)),
            remaining_wh: r.battery.remaining_mwh.map(|v| r1(v as f64 / 1000.0)),
            remaining_minutes: left.filter(|m| (1..48 * 60).contains(m)),
            health_percent: r.battery.health(),
            cycles: r.battery.cycles,
            usb_w: r1(devices.iter().filter(|d| !d.powered_by_hub && d.category != "power").filter_map(|d| d.watts).sum::<f64>() + 0.0), // une somme vide vaut « -0 »
            charger_seen_w: feeding.and_then(|t| t.source_w).or(r.charger_w).filter(|_| r.on_ac),
            charger_port: feeding.and_then(|t| socket_port.get(&t.name)).map(|&p| ports[p].id.clone()),
            ..Default::default()
        };

        Snapshot {
            generated_at: now_iso(),
            computer: self.computer.get_or_insert_with(|| computer(root)).clone(),
            devices,
            ports,
            power,
            advice: vec![],
            keyboards,
            diagnostic: json!({
                "lanes": usb.lanes.iter().map(|l| {
                    let u = l.device.as_deref().and_then(|n| usb.device(n));
                    json!({
                        "hub": format!("{} {}", l.controller, l.hub), "root": true, "port": l.port, "user": l.access == Access::Outside, "access": format!("{:?}", l.access),
                        "typeC": l.typec, "usb3": l.usb3, "peer": l.peer, "location": format!("{:x}", l.location), "ext": l.external, "connected": u.is_some(),
                        "speed": u.map(|u| u.speed), "capable": u.and_then(|u| u.capable), "vid": u.map(Usb::vid4), "pid": u.map(|u| format!("{:04X}", u.pid)),
                        "isHub": u.is_some_and(Usb::is_hub), "removable": u.and_then(|u| u.removable), "ma": u.map(|u| u.max_ma), "self": u.map(|u| u.self_powered),
                    })
                }).collect::<Vec<_>>(),
                "displays": raw_displays,
                "typec": sockets.iter().map(|t| json!({ "name": t.name, "partner": t.partner, "powersPc": t.powers_pc, "video": t.video, "sourceW": t.source_w, "lanes": t.lanes })).collect::<Vec<_>>(),
                "outputs": display::outputs(root).into_iter().map(|(n, s)| format!("{n} {s}")).collect::<Vec<_>>(),
                "jacks": jacks.iter().map(|(n, on)| format!("{n} {}", if *on { "on" } else { "off" })).collect::<Vec<_>>(),
            }),
        }
    }

    /// Identifiant de chaque appareil, du même modèle que sous Windows : le numéro de série quand il y en a un (l'appareil est
    /// reconnu sur toutes les prises), sinon sa place. Deux appareils au même numéro : le second est désigné par sa place.
    fn assign_ids(&mut self, usb: &Topology) {
        self.ids.retain(|name, (number, _)| usb.device(name).is_some_and(|d| d.number == *number));
        for d in &usb.devices {
            if self.ids.contains_key(&d.name) {
                continue;
            }
            let model = format!("USB\\VID_{:04X}&PID_{:04X}", d.vid, d.pid);
            let serial = d.serial.as_deref().map(|s| s.replace('\\', "_")).filter(|s| s.len() <= 200 && s.as_bytes().get(1) != Some(&b'&') && s.chars().any(|c| c.is_alphanumeric() && c != '0'));
            let known = serial.map(|s| format!("{model}\\{s}")).filter(|id| !self.ids.values().any(|(_, x)| x == id));
            let own = known.unwrap_or_else(|| {
                let (at, lane) = (d.name.split_once('-').map_or("", |(_, p)| p), usb.lane(d).map(|i| &usb.lanes[i]));
                format!("{model}\\0&{}{}{at}", lane.map_or("", |l| &l.controller), if lane.is_some_and(|l| l.usb3) { "s" } else { "h" })
            });
            self.ids.insert(d.name.clone(), (d.number, own));
        }
    }
}

/// Un hub traversé a toujours un nom : sans lui, l'appareil semblerait branché directement sur le PC
fn hub_name(h: &Usb) -> String {
    h.product.clone().unwrap_or_else(|| "USB Hub".into())
}

/// Prises du PC : voies USB réunies par prise physique, puis prises USB‑C que seul leur contrôleur connaît.
/// Renvoie aussi la prise de chaque voie, et celle de chaque connecteur USB‑C.
fn find_ports(usb: &Topology, sockets: &[typec::TypeC], one_piece: bool) -> (Vec<Port>, HashMap<usize, usize>, HashMap<String, usize>) {
    let lanes = &usb.lanes;
    // Une voie dont le fabricant ne dit rien n'apparaît que si un appareil externe y est branché
    let shown = |i: usize| match lanes[i].access {
        _ if lanes[i].external => false,
        Access::Outside => true,
        Access::Inside => false,
        Access::Unknown => lanes[i].device.as_deref().and_then(|n| usb.device(n)).is_some_and(|d| usb.is_external(d, one_piece)),
    };
    // Prise interne de la carte mère, occupée par un composant du PC
    let inside = |i: usize| !lanes[i].external && lanes[i].device.as_deref().and_then(|n| usb.device(n)).is_some_and(|d| usb.is_part(d));
    // Même prise : voies que le noyau dit jumelles, même connecteur USB‑C, ou même emplacement déclaré. Beaucoup de PC
    // donnent le même emplacement à toutes leurs prises : il ne compte que s'il désigne une voie USB 2 et ses voies USB 3.
    let mut group: Vec<usize> = (0..lanes.len()).collect();
    let mut join = |a: usize, b: usize| {
        let (from, to) = (group[a].max(group[b]), group[a].min(group[b]));
        group.iter_mut().filter(|g| **g == from).for_each(|g| *g = to);
    };
    let names: Vec<String> = lanes.iter().map(|l| l.name()).collect();
    for a in 0..lanes.len() {
        for b in (0..lanes.len()).filter(|&b| b != a && !lanes[a].external && !lanes[b].external) {
            let same_place = lanes[a].location != 0 && lanes[a].location == lanes[b].location && {
                let here: Vec<bool> = lanes.iter().filter(|l| l.location == lanes[a].location && !l.external).map(|l| l.usb3).collect();
                here.iter().filter(|u| !**u).count() == 1 && (2..=3).contains(&here.len())
            };
            if lanes[a].peer.as_deref() == Some(&names[b]) || (lanes[a].typec.is_some() && lanes[a].typec == lanes[b].typec) || same_place {
                join(a, b);
            }
        }
    }
    let linked = !sockets.is_empty() && sockets.iter().all(|t| lanes.iter().any(|l| l.typec.as_deref() == Some(&t.name)));
    let (mut ports, mut lane_port, mut socket_port) = (Vec::<Port>::new(), HashMap::new(), HashMap::new());
    for g in 0..lanes.len() {
        let of: Vec<usize> = (0..lanes.len()).filter(|&i| group[i] == g).collect();
        if !of.iter().any(|&i| shown(i)) || of.iter().any(|&i| inside(i)) {
            continue;
        }
        let kind = if of.iter().any(|&i| lanes[i].typec.is_some()) {
            "usb-c"
        } else if linked {
            "usb-a" // toutes les prises USB‑C sont connues, et celle-ci n'en est pas une
        } else {
            "usb"
        };
        let part = |i: usize| format!("{}|{}{}", lanes[i].controller, if lanes[i].usb3 { "s" } else { "h" }, lanes[i].port);
        let mut p = Port::new(of.iter().map(|&i| part(i)).collect::<Vec<_>>().join("+"), kind, of.iter().any(|&i| lanes[i].usb3));
        let speed = of.iter().filter_map(|&i| usb.device(lanes[i].device.as_deref()?)).map(|d| d.speed).fold(0.0, f64::max);
        p.ss_plus = speed >= 10_000.0;
        p.seen_mbps = (speed > 10_000.0).then_some(speed);
        for &i in &of {
            lane_port.insert(i, ports.len());
            if let Some(t) = &lanes[i].typec {
                socket_port.insert(t.clone(), ports.len());
            }
        }
        ports.push(p);
    }
    // Prise USB‑C que le noyau ne relie à aucune voie USB : montrée seulement quand elle sert au courant ou à l'image,
    // sinon elle compterait deux fois
    for t in sockets.iter().filter(|t| (t.powers_pc || t.video) && !socket_port.contains_key(&t.name)).collect::<Vec<_>>() {
        socket_port.insert(t.name.clone(), ports.len());
        ports.push(Port::new(format!("typec|{}", t.name), "usb-c", true));
    }
    // Numéro d'ordre quand plusieurs prises sont du même type (USB‑A 2.0 n°1, n°2…)
    for i in 0..ports.len() {
        let same = |p: &Port| p.kind == ports[i].kind && p.usb3 == ports[i].usb3;
        if ports.iter().filter(|p| same(p)).count() > 1 {
            let n = ports[..i].iter().filter(|p| same(p)).count() as u32 + 1;
            ports[i].n = Some(n);
        }
    }
    (ports, lane_port, socket_port)
}

/// Ce qui est branché directement sur une prise. Un hub USB 3 y apparaît deux fois, une par bus : `top`, le plus rapide d'abord.
fn link(usb: &Topology, top: &[&Usb]) -> Option<Link> {
    let first = top.first()?;
    // Le hub et ce qui y est branché directement, sans descendre dans un autre hub : l'écran branché en USB derrière une
    // station ne doit pas faire passer la station pour l'écran
    let tree: Vec<&Usb> = top.iter().flat_map(|d| std::iter::once(*d).chain(usb.children(&d.name).filter(|c| !c.is_hub()))).collect();
    fn billboard(usb: &Topology, d: &Usb, depth: u32) -> bool {
        d.is_billboard() || (depth > 0 && usb.children(&d.name).any(|c| billboard(usb, c, depth - 1)))
    }
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v.dedup();
        v
    };
    Some(Link {
        vid: first.vid4(),
        pid: format!("{:04X}", first.pid),
        hub: first.is_hub(),
        billboard: top.iter().any(|d| billboard(usb, d, 4)),
        name: first.product.clone(),
        vendor: first.vendor(),
        self_powered: first.self_powered,
        milliamps: (first.max_ma >= 0).then_some(first.max_ma),
        vids: sorted(tree.iter().map(|d| d.vid4()).collect()),
        parts: sorted(tree.iter().filter_map(|d| d.product.clone()).take(24).collect()),
    })
}

/// Le PC : nom, fabricant, modèle, système
fn computer(root: &Root) -> Computer {
    let dmi = root.path("sys/class/dmi/id");
    // Valeurs de remplissage laissées par certains fabricants
    let field = |f: &str| read(&dmi, f).filter(|v| !["to be filled by o.e.m.", "default string", "system product name", "system manufacturer", "system version", "not specified", "none"].contains(&v.to_lowercase().as_str())).unwrap_or_default();
    let (maker, mut model) = (field("sys_vendor"), field("product_name"));
    // Lenovo range le nom commercial (« ThinkPad T14 Gen 3 ») dans la version, et une référence dans le nom
    if maker.eq_ignore_ascii_case("lenovo") && !field("product_version").is_empty() {
        model = field("product_version");
    }
    let board = |f: &str| read(&root.path("proc/device-tree"), f).map(|s| s.trim_matches('\0').to_string());
    let os = std::fs::read_to_string(root.path("etc/os-release")).unwrap_or_default();
    let os = super::sysfs::pairs(&os).find(|(k, _)| *k == "PRETTY_NAME").map(|(_, v)| v.trim_matches('"').to_string());
    Computer {
        name: read(&root.path("proc/sys/kernel"), "hostname").unwrap_or_default(),
        maker: if maker.is_empty() { field("board_vendor") } else { maker },
        model: [model, field("board_name"), board("model").unwrap_or_default()].into_iter().find(|m| !m.is_empty()).unwrap_or_default(),
        os: os.unwrap_or_else(|| "Linux".into()),
    }
}
