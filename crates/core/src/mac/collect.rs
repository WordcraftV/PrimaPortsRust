//! Collecteur du Mac : ce qui y est branché, dans le même format que sous Windows et Linux.
use super::display::{self, Shown};
use super::net::{self, Link as Connection, NetKind};
use super::registry::{Node, Registry};
use super::sockets::{self, Kind, Socket};
use super::sound::{self, Sound};
use super::storage::{self, Mount, Wire};
use super::usb::{self, Connector, Topology, Usb};
use super::{power, thunderbolt};
use crate::model::{now_iso, Computer, Device, Keyboard, Link, Port, Power, Snapshot};
use crate::names::{bluetooth_category, fingerprint, vendor_name};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Pile des claviers et souris d'Apple, reliés sans fil
pub const WIRELESS: &str = "AppleDeviceManagementHIDEventService";
pub const NETWORK: &str = "IONetworkInterface";
/// Adaptateur vidéo USB : ses écrans n'existent que pour macOS
const DISPLAYLINK: u16 = 0x17E9;

/// Relevés d'un instant, sans collecte complète
#[cfg(target_os = "macos")]
pub mod system {
    pub use super::super::net::{allow_wifi_details, name_wanted, net_samples, want_wifi_details};
    pub use crate::live::{NetSample, PowerNow};

    pub fn power_now() -> PowerNow {
        let p = super::power::read(&super::super::sys::photograph(super::super::WANTS_POWER));
        let draw_w = p.battery.rate.filter(|w| p.has_battery && !p.on_ac && *w < 0).map(|w| (-w as f64 / 100.0).round() / 10.0);
        PowerNow { on_ac: p.on_ac, has_battery: p.has_battery, draw_w }
    }
}
#[cfg(target_os = "macos")]
pub use storage::eject;

/// Tout ce que macOS dit à un instant donné
#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub registry: Registry,
    pub shown: Vec<Shown>,
    pub sounds: Vec<Sound>,
    pub links: Vec<Connection>,
    pub mounts: Vec<Mount>,
    pub computer: Computer,
}

#[derive(Default)]
pub struct Collector {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    computer: Option<Computer>,
    /// Appareil USB → identifiant, gardé tant qu'il reste branché
    ids: HashMap<u64, String>,
    /// Appareils USB dont un disque a déjà été vu : sans lui, ils ont été éjectés
    drives: HashSet<u64>,
}

/// Où est branché un appareil USB
struct Place {
    port: Option<usize>,
    /// Hubs traversés, du plus proche de l'appareil au plus proche du Mac
    hubs: Vec<String>,
    dock: Option<String>,
}

impl Collector {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(target_os = "macos")]
    pub fn collect(&mut self) -> Snapshot {
        let computer = self.computer.get_or_insert_with(computer).clone();
        let r = Reading { registry: super::sys::photograph(super::WANTS), shown: display::shown(), sounds: sound::all(), links: net::links(), mounts: storage::mounts(), computer };
        self.assemble(&r)
    }

    pub fn assemble(&mut self, read: &Reading) -> Snapshot {
        let r = &read.registry;
        let usb = Topology::read(r);
        let sockets = sockets::read(r);
        let routers = thunderbolt::read(r);
        let supply = power::read(r);
        let laptop = supply.has_battery || read.computer.model.starts_with("MacBook");
        self.assign_ids(&usb);
        let id = |d: &Usb| self.ids[&d.id].clone();

        // ------------------------------------------------------------ prises du Mac
        let Found { mut ports, lane_port, socket_port, inner_port } = find_ports(&usb, &sockets, read.computer.model.starts_with("MacBook"));
        // Station Thunderbolt : la prise qui la porte, ou son contrôleur USB à part
        let dock_id = |x: &thunderbolt::Router| format!("DOCK:TB:{}", fingerprint(&format!("{}|{}|{:?}|{}", x.maker, x.model, x.socket, x.depth)));
        let port_of_number = |n: i64| sockets.iter().position(|s| s.kind == Kind::UsbC && s.number == n).and_then(|i| socket_port[i]);
        let place = |d: &Usb| -> Place {
            let chain = usb.chain(d);
            let lane = usb.lane(d);
            let far = lane.is_some_and(|l| l.external);
            let dock = if far { routers.iter().find(|x| x.depth == 1).map(&dock_id) } else { None };
            let port = lane.and_then(|l| lane_port.get(&l.id)).or_else(|| chain.iter().find_map(|x| inner_port.get(&x.id)));
            Place { port: if far { None } else { port.copied() }, hubs: chain[1..].iter().filter(|h| !usb.is_inner_hub(h)).map(|h| h.product.clone().unwrap_or_else(|| "USB Hub".into())).collect(), dock }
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
            d.powered_by_hub = at.dock.is_some();
            d.dock = at.dock;
            d.speed_mbps = (u.speed > 0.0).then_some(u.speed);
            d.capable_mbps = u.capable();
            if let Some(ma) = u.max_ma {
                d.milliamps = Some(ma);
                d.watts = Some((ma as f64 * 5.0 / 1000.0 * 100.0).round() / 100.0);
            }
        };

        let mut devices: Vec<Device> = Vec::new();
        let mut keyboards: Vec<Keyboard> = Vec::new();
        let external: Vec<&Usb> = usb.devices.iter().filter(|d| !d.is_hub() && !d.is_billboard() && usb.is_external(d)).collect();
        let disks = storage::disks(r, &read.mounts);
        let disk_owner: Vec<Option<u64>> = disks.iter().map(|(n, _)| usb.owner(r, n).map(|u| u.id)).collect();
        self.drives.retain(|id| usb.device(*id).is_some());
        self.drives.extend(disk_owner.iter().flatten());
        // Carte réseau USB, téléphone qui partage sa connexion : appareil qui porte chaque connexion
        let interface = |name: &str| r.all(NETWORK).find(|n| n.props.text("BSD Name").as_deref() == Some(name));
        let net_owner: Vec<Option<&Usb>> = read.links.iter().map(|l| usb.owner(r, interface(&l.name)?)).collect();

        // ------------------------------------------------------------ appareils USB
        for &u in &external {
            let name = u.product.clone().or_else(|| u.vendor()).unwrap_or_else(|| format!("USB {:04X}:{:04X}", u.vid, u.pid));
            // Avant le tri qui suit : une clé piégée peut être à la fois carte réseau, disque et clavier
            if u.can_type() {
                keyboards.push(Keyboard { id: id(u), name: name.clone() });
            }
            let ejected = u.is_storage() && self.drives.contains(&u.id) && !u.can_type();
            if ejected || disk_owner.contains(&Some(u.id)) || net_owner.iter().flatten().any(|o| o.id == u.id) {
                continue; // traité avec les disques ou le réseau, ou disque éjecté qui attend d'être débranché
            }
            let mut d = Device::new(id(u), if u.is_storage() { "storage" } else { u.category() }, name, "usb");
            d.vendor = u.vendor();
            let mut functions: Vec<String> = Vec::new();
            for f in u.interfaces.iter().filter_map(|i| i.label.clone()) {
                if f != d.name && !functions.contains(&f) && functions.len() < 12 {
                    functions.push(f);
                }
            }
            d.add_info("usbId", format!("VID {} · PID {:04X}", u.vid4(), u.pid));
            d.add_info("functions", functions.join(", "));
            set_usb_info(&mut d, u, &mut ports);
            devices.push(d);
        }

        // ------------------------------------------------------------ clés USB, disques externes, cartes SD
        let mut seen: HashMap<u64, u32> = HashMap::new();
        for ((_, disk), owner) in disks.iter().zip(&disk_owner) {
            let owner = owner.and_then(|id| usb.device(id));
            if disk.wire == Wire::Usb && !owner.is_some_and(|u| usb.is_external(u)) {
                continue; // lecteur de cartes interne d'un ancien Mac, vide
            }
            let own = match owner {
                // Un lecteur de cartes montre un disque par emplacement
                Some(u) => match *seen.entry(u.id).and_modify(|n| *n += 1).or_insert(1) {
                    1 => id(u),
                    n => format!("{}#{n}", id(u)),
                },
                None => format!("DISK\\{}", fingerprint(&format!("{}|{}", disk.model, disk.size))),
            };
            let name = Some(disk.model.clone()).filter(|m| !m.is_empty()).or_else(|| owner?.product.clone()).unwrap_or_default();
            let mut d = Device::new(own, "storage", name, match disk.wire {
                Wire::Usb => "usb",
                Wire::SdCard => "sd",
                Wire::Thunderbolt => "thunderbolt",
            });
            if d.name.is_empty() || disk.wire == Wire::SdCard {
                d.name_key = Some(if disk.wire == Wire::SdCard { "sdCard" } else { "disk" }.into());
            }
            d.vendor = owner.and_then(Usb::vendor);
            if disk.size > 0.0 {
                d.add_info("capacity", disk.size);
            }
            d.add_info("media", if disk.removable { "removable" } else { "external" });
            d.add_info("serial", owner.and_then(|u| u.serial.clone()).unwrap_or_default());
            let (mut total, mut free) = (0.0, 0.0);
            for v in &disk.volumes {
                let letter = v.dir.file_name().map(|n| crate::names::clean(&n.to_string_lossy())).unwrap_or_else(|| "/".into());
                d.info.push(("volume".into(), json!({ "letter": letter, "label": Value::Null, "fs": v.fs, "size": v.size, "free": v.free })));
                total += v.size;
                free += v.free;
            }
            if total > 0.0 {
                d.usage = Some((100.0 * (1.0 - free / total)).round() as i64);
            }
            match (disk.wire, owner) {
                (_, Some(u)) => set_usb_info(&mut d, u, &mut ports),
                (Wire::SdCard, None) => {
                    let slot = sockets.iter().position(|s| s.kind == Kind::SdCard).and_then(|i| socket_port[i]);
                    d.port_type = Some("sd".into());
                    if let Some(p) = slot {
                        d.port_ref = Some(ports[p].id.clone());
                        ports[p].device_id = Some(d.id.clone());
                    }
                }
                _ => d.port_type = Some("thunderbolt".into()),
            }
            d.eject = Some(storage::target(disk));
            devices.push(d);
        }

        // ------------------------------------------------------------ écrans externes
        let screens = screens(&read.shown, r, &sockets);
        let virtual_display = if usb.devices.iter().any(|d| d.vid == DISPLAYLINK) { "usb-display" } else { "wireless-display" };
        let mut raw_displays = Vec::new();
        for (i, s) in screens.iter().enumerate() {
            let conn = match (s.socket.map(|x| sockets[x].kind), s.known.as_ref()) {
                (Some(Kind::Hdmi), _) => "hdmi",
                (Some(_), _) => "dp",
                (None, Some(k)) => k.connection.unwrap_or("video"),
                (None, None) => virtual_display,
            };
            let maker = s.known.as_ref().map(|k| k.edid.vendor.clone()).filter(|v| !v.is_empty()).unwrap_or_else(|| display::maker(s.shown.vendor));
            let model = if maker.is_empty() { "INCONNU".into() } else { format!("{maker}{:04X}", s.shown.product) };
            // Deux écrans du même modèle : distingués par leur numéro de série, sinon par leur rang
            let twin = screens[..i].iter().filter(|o| (o.shown.vendor, o.shown.product, o.shown.serial) == (s.shown.vendor, s.shown.product, s.shown.serial)).count();
            let did = format!("DISPLAY\\{model}\\0&{}{}", fingerprint(&s.shown.serial.to_string()), if twin > 0 { format!("&{twin}") } else { String::new() });
            let edid = s.known.as_ref().map(|k| k.edid.clone()).unwrap_or_default();
            raw_displays.push(json!({ "model": model, "connection": conn, "socket": s.socket.map(|x| sockets[x].name.clone()), "output": s.known.as_ref().map(|k| fingerprint(&k.output)), "mode": s.shown.mode.map(|m| m.info()) }));
            let name = [&edid.name, &model].into_iter().find(|n| !n.is_empty() && *n != "INCONNU").cloned().unwrap_or_default();
            let mut d = Device::new(did, "display", name, conn);
            if s.known.is_none() {
                d.name_key = Some("virtualDisplay".into());
            }
            d.vendor = (!maker.is_empty()).then_some(maker);
            d.add_info("model", if model == "INCONNU" { String::new() } else { model });
            d.add_info("diagonal", display::diagonal(&s.shown).map(Value::from).unwrap_or(Value::Null));
            d.add_info("serial", edid.serial);
            if edid.year > 1990 {
                d.add_info("made", json!({ "year": edid.year, "week": edid.week }));
            }
            // Aucun Mac récent n'a de prise DisplayPort : l'image passe forcément par une prise USB‑C, même si macOS ne dit pas laquelle
            let hidden = conn == "dp" && s.socket.is_none();
            if hidden {
                d.add_info("note", "usbc-which");
            }
            d.add_info("mode", s.shown.mode.map(|m| m.info()).unwrap_or(Value::Null));
            d.port_type = Some(if hidden { "usb-c" } else { conn }.into());
            match s.socket.and_then(|x| Some((x, socket_port[x]?))) {
                Some((x, p)) if sockets[x].kind == Kind::Hdmi => {
                    d.port_ref = Some(ports[p].id.clone());
                    ports[p].display = Some(d.id.clone());
                    ports[p].device_id = Some(d.id.clone());
                }
                Some((_, p)) => d.port_seen = Some(ports[p].id.clone()),
                // macOS n'a pas dit par quelle prise passe l'image : l'utilisateur peut l'indiquer
                None => d.output = s.known.as_ref().map(|k| fingerprint(&k.output)),
            }
            devices.push(d);
        }

        // ------------------------------------------------------------ Bluetooth (appareils connectés)
        for b in bluetooth(r, &read.sounds) {
            devices.push(b);
        }

        // ------------------------------------------------------------ prise casque
        for j in sound::jacks(&read.sounds) {
            let mut d = Device::new(format!("JACK:{}", if j.input { "in" } else { "out" }), "audio", j.name, "jack");
            d.name_key = Some(if j.input { "jackIn" } else { "jackOut" }.into());
            d.add_info("role", if j.input { "in" } else { "out" });
            d.port_type = Some("jack".into());
            devices.push(d);
        }

        // ------------------------------------------------------------ appareils Thunderbolt et USB4
        for x in &routers {
            let mut d = Device::new(dock_id(x), "dock", x.model.clone(), "thunderbolt");
            if x.model.is_empty() {
                d.name_key = Some("dockTb".into());
            }
            d.vendor = (!x.maker.is_empty()).then(|| x.maker.clone());
            d.port_type = Some("thunderbolt".into());
            d.self_powered = true;
            // Prise du Mac qui le porte ; au-delà du premier, il est branché sur le précédent
            match x.socket.and_then(port_of_number) {
                Some(p) if x.depth == 1 => {
                    d.port_type = Some(ports[p].kind.clone());
                    d.port_ref = Some(ports[p].id.clone());
                    ports[p].device_id = Some(d.id.clone());
                }
                _ if x.depth > 1 => d.dock = routers.iter().find(|y| y.socket == x.socket && y.depth == 1).map(&dock_id),
                _ => {}
            }
            devices.push(d);
        }

        // ------------------------------------------------------------ réseau : câble, Wi‑Fi, partage de connexion
        for (l, owner) in read.links.iter().zip(&net_owner) {
            let above = interface(&l.name).map(|n| r.above(n)).unwrap_or_default();
            let class = |needle: &str| above.iter().any(|id| r.steps.get(id).is_some_and(|s| s.class.contains(needle)));
            if class("AppleUSBDevice") {
                continue; // liaison privée d'Apple entre deux Mac reliés par un câble
            }
            let conn = match l.kind {
                NetKind::Wifi => "wifi",
                NetKind::Cellular => "cellular",
                NetKind::Bluetooth => "bluetooth-pan",
                NetKind::Wired if owner.is_some_and(Usb::is_phone) || l.label.contains("iPhone") || l.label.contains("iPad") => "usb-tether",
                NetKind::Wired if owner.is_some() => "ethernet-usb",
                NetKind::Wired => "ethernet",
            };
            let fallback = if l.label.is_empty() { "Ethernet".to_string() } else { l.label.clone() };
            let mut d = Device::new(net::id_of(&l.name), "network", owner.and_then(|u| u.product.clone()).unwrap_or(fallback), conn);
            if conn == "usb-tether" {
                d.name_key = Some("usbTether".into());
            }
            d.vendor = owner.and_then(Usb::vendor);
            d.add_info("iface", l.name.clone());
            d.add_info("mac", l.mac.clone());
            if let Some(w) = &l.wifi {
                w.describe(&mut d);
                if w.ssid.is_empty() {
                    d.add_info("wifiAccess", if net::name_wanted() { "denied" } else { "ask" });
                }
            }
            match (l.kind, owner) {
                (NetKind::Wired, Some(u)) if usb.is_external(u) => set_usb_info(&mut d, u, &mut ports),
                // Carte réseau d'une station Thunderbolt
                (NetKind::Wired, None) if class("IOThunderbolt") || r.steps.is_empty() => d.dock = routers.iter().find(|x| x.depth == 1).map(&dock_id),
                (NetKind::Wired, _) => d.port_type = Some("ethernet".into()),
                (NetKind::Wifi, _) => d.port_type = Some("wifi".into()),
                (NetKind::Cellular, _) => d.port_type = Some("cellular".into()),
                (NetKind::Bluetooth, _) => d.port_type = Some("bluetooth".into()),
            }
            d.speed_mbps = (l.mbps > 0.0).then_some(l.mbps); // vitesse de la liaison, pas celle de l'adaptateur USB
            devices.push(d);
        }

        // ------------------------------------------------------------ ce qui est branché directement sur chaque prise
        for (pi, p) in ports.iter_mut().enumerate() {
            let here = |d: &Usb| inner_port.get(&d.id) == Some(&pi) || d.parent.is_none() && d.lane.is_some_and(|l| lane_port.get(&l) == Some(&pi));
            let mut top: Vec<&Usb> = usb.devices.iter().filter(|d| here(d)).collect();
            top.sort_by_key(|d| (d.speed < 5000.0, d.location)); // voie USB 3 d'abord
            p.link = link(&usb, &top);
        }

        // ------------------------------------------------------------ alimentation
        let r1 = |v: f64| (v * 10.0).round() / 10.0;
        let b = &supply.battery;
        let charge_w = b.rate.filter(|w| b.charging && *w > 0).map(|w| r1(w as f64 / 1000.0));
        let out_w = b.rate.filter(|w| *w < 0).map(|w| r1(-(w as f64) / 1000.0));
        let (draw_w, drain_w) = if supply.on_ac { (None, out_w) } else { (out_w, None) };
        if supply.on_ac {
            let mut d = Device::mains(laptop, supply.has_battery, charge_w);
            d.add_info("model", supply.charger.clone().unwrap_or_default());
            devices.push(d);
        }
        // Prise par laquelle le Mac est alimenté
        let feeding = sockets.iter().position(|s| s.charger_w.is_some()).or_else(|| sockets.iter().position(|s| s.kind == Kind::MagSafe && s.connected)).filter(|_| supply.on_ac);
        let power = Power {
            on_ac: supply.on_ac,
            has_battery: supply.has_battery,
            laptop: Some(laptop),
            battery_percent: supply.percent,
            charging: b.charging,
            charge_w,
            draw_w,
            drain_w,
            voltage: b.voltage_mv.map(|v| (v as f64 / 10.0).round() / 100.0),
            capacity_wh: b.full_mwh.map(|v| r1(v as f64 / 1000.0)),
            remaining_wh: b.remaining_mwh.map(|v| r1(v as f64 / 1000.0)),
            remaining_minutes: supply.minutes,
            health_percent: b.health(),
            cycles: b.cycles,
            usb_w: r1(devices.iter().filter(|d| !d.powered_by_hub && d.category != "power").filter_map(|d| d.watts).sum::<f64>() + 0.0), // une somme vide vaut « -0 »
            charger_seen_w: supply.charger_w.or_else(|| sockets[feeding?].charger_w),
            charger_port: feeding.and_then(|i| socket_port[i]).map(|p| ports[p].id.clone()),
            load_w: supply.load_w.filter(|_| supply.on_ac),
            ..Default::default()
        };

        Snapshot {
            generated_at: now_iso(),
            computer: read.computer.clone(),
            devices,
            ports,
            power,
            advice: vec![],
            keyboards,
            diagnostic: json!({
                "sockets": sockets.iter().map(Socket::json).collect::<Vec<_>>(),
                "lanes": usb.lanes.iter().map(|l| json!({ "name": l.name, "controller": l.controller_name, "location": format!("{:08x}", l.location), "usb3": l.usb3, "connector": format!("{:?}", l.connector), "socket": l.socket, "number": l.number, "companion": l.companion, "ext": l.external })).collect::<Vec<_>>(),
                "usb": usb.devices.iter().map(|d| json!({
                    "at": format!("{:08x}", d.location), "vid": d.vid4(), "pid": format!("{:04X}", d.pid), "class": d.class, "speed": d.speed, "version": format!("{:04x}", d.version), "ma": d.max_ma,
                    "hub": d.is_hub(), "builtIn": d.built_in, "lane": usb.lane(d).map(|l| l.name.clone()), "direct": d.parent.is_none(), "interfaces": d.interfaces.iter().map(|i| format!("{:02x}.{:02x}.{:02x}", i.class, i.sub, i.proto)).collect::<Vec<_>>(), "inputs": d.inputs,
                })).collect::<Vec<_>>(),
                "displays": raw_displays,
                "thunderbolt": routers.iter().map(|x| json!({ "maker": x.maker, "model": x.model, "depth": x.depth, "socket": x.socket })).collect::<Vec<_>>(),
                "sounds": read.sounds.iter().map(|s| format!("{} {}{}{}", String::from_utf8_lossy(&s.wire), if s.input { "in" } else { "" }, if s.output { "out" } else { "" }, s.source.map_or(String::new(), |x| format!(" {}", String::from_utf8_lossy(&x))))).collect::<Vec<_>>(),
                "powerOut": supply.out,
                "registry": raw(r),
            }),
        }
    }

    /// Identifiant de chaque appareil, du même modèle que sous Windows : le numéro de série quand il y en a un (l'appareil est
    /// reconnu sur toutes les prises), sinon sa place. Deux appareils au même numéro : le second est désigné par sa place.
    fn assign_ids(&mut self, usb: &Topology) {
        self.ids.retain(|id, _| usb.device(*id).is_some());
        for d in &usb.devices {
            if self.ids.contains_key(&d.id) {
                continue;
            }
            let model = format!("USB\\VID_{:04X}&PID_{:04X}", d.vid, d.pid);
            let serial = d.serial.as_deref().map(|s| s.replace('\\', "_")).filter(|s| s.len() <= 200 && s.as_bytes().get(1) != Some(&b'&') && s.chars().any(|c| c.is_alphanumeric() && c != '0'));
            let own = serial.map(|s| format!("{model}\\{s}")).filter(|id| !self.ids.values().any(|x| x == id)).unwrap_or_else(|| format!("{model}\\0&{:08X}", d.location));
            self.ids.insert(d.id, own);
        }
    }
}

/// Éléments bruts qui décrivent les prises, pour comprendre un Mac inconnu. Ni numéro de série, ni nom, ni adresse : seules
/// passent les propriétés dont le contenu est technique.
fn raw(r: &Registry) -> Value {
    const HIDDEN: [&str; 14] = ["serial", "uuid", "address", "uid", "name", "guid", "hash", "description string", "manufacturer", "edid", "signature", "personality", "entitlement", "key"];
    let keep = |k: &str| {
        let l = k.to_lowercase();
        !HIDDEN.iter().any(|h| l.contains(h)) || ["PowerSourceName"].contains(&k)
    };
    let node = |n: &Node| {
        let props: serde_json::Map<String, Value> = n.props.0.iter().filter(|(k, _)| keep(k)).map(|(k, v)| (k.clone(), scrub(v.json(), &keep))).collect();
        json!({ "of": n.of, "class": n.class, "props": props, "above": r.above(n).iter().take(6).filter_map(|id| r.steps.get(id)).map(|s| if s.class == usb::DEVICE { s.class.clone() } else { format!("{} {}", s.class, s.name) }).collect::<Vec<_>>() })
    };
    let wanted = [sockets::SOCKET, sockets::TRANSPORT, sockets::SOURCE, usb::PORT, thunderbolt::SWITCH, power::BATTERY, display::FRAMEBUFFER];
    Value::Array(wanted.iter().flat_map(|c| r.all(c)).take(160).map(node).collect())
}
fn scrub(v: Value, keep: &dyn Fn(&str) -> bool) -> Value {
    match v {
        Value::Object(m) => Value::Object(m.into_iter().filter(|(k, _)| keep(k)).map(|(k, v)| (k, scrub(v, keep))).collect()),
        Value::Array(a) => Value::Array(a.into_iter().map(|v| scrub(v, keep)).collect()),
        v => v,
    }
}

struct Found {
    ports: Vec<Port>,
    /// Prise de chaque voie USB
    lane_port: HashMap<u64, usize>,
    /// Prise affichée pour chaque prise que macOS nomme
    socket_port: Vec<Option<usize>>,
    /// Prise d'un appareil relié par un hub monté dans le Mac
    inner_port: HashMap<u64, usize>,
}
/// Prises du Mac : celles que macOS nomme (puces Apple), puis les voies USB qui n'appartiennent à aucune d'elles
fn find_ports(usb: &Topology, sockets: &[Socket], macbook: bool) -> Found {
    let (mut ports, mut lane_port, mut socket_port): (Vec<Port>, HashMap<u64, usize>, Vec<Option<usize>>) = (Vec::new(), HashMap::new(), vec![None; sockets.len()]);
    for (i, s) in sockets.iter().enumerate() {
        let kind = match s.kind {
            Kind::UsbC => "usb-c",
            Kind::UsbA => "usb-a",
            Kind::MagSafe => "magsafe",
            Kind::Hdmi => "hdmi",
            Kind::SdCard => "sd",
            Kind::Other => continue,
        };
        let mut p = Port::new(format!("mac|{}", s.name), kind, s.usb3());
        p.thunderbolt = s.thunderbolt();
        p.ss_plus = s.usb3() && s.kind == Kind::UsbC;
        p.place = s.place.clone();
        socket_port[i] = Some(ports.len());
        ports.push(p);
    }
    let named = |l: &usb::Lane| {
        let by_name = l.socket.as_deref().and_then(|n| n.strip_prefix("Port-")).and_then(|n| sockets.iter().position(|s| s.name == n));
        // Sinon, par le numéro que porte son contrôleur, puis par le rang de celui-ci (« usb-drd1 » : deuxième prise)
        let usbc = |n: i64| sockets.iter().position(|s| s.kind == Kind::UsbC && s.number == n);
        let rank = || l.name.strip_prefix("usb-drd").and_then(|r| r.split('-').next()).and_then(|n| n.parse::<i64>().ok()).map(|n| n + 1);
        by_name.or_else(|| usbc(l.number?)).or_else(|| usbc(rank()?))
    };
    let mut alone: Vec<&usb::Lane> = Vec::new();
    for l in usb.lanes.iter().filter(|l| !l.external) {
        match named(l).and_then(|i| socket_port[i]) {
            Some(p) => {
                lane_port.insert(l.id, p);
            }
            None => alone.push(l),
        }
    }
    let inner_port = behind_inner_hub(usb, sockets, &socket_port, &lane_port);
    // Voies sans prise nommée (Mac Intel, prises USB‑A des Mac de bureau) : montrées quand un appareil y est branché. Les Mac que
    // macOS 13 accepte n'ont que des prises USB 3, et les portables que des USB‑C : l'appareil n'occupe parfois que la voie USB 2
    let placed = |hub: &Usb| usb.children(hub.id).any(|c| inner_port.contains_key(&c.id));
    let used = |l: &usb::Lane| usb.devices.iter().find(|d| d.parent.is_none() && d.lane == Some(l.id) && (usb.is_external(d) || d.is_hub() && !d.built_in && !placed(d)));
    for l in &alone {
        if lane_port.contains_key(&l.id) || used(l).is_none() {
            continue;
        }
        let pair = alone.iter().find(|o| o.id != l.id && o.controller == l.controller && o.usb3 != l.usb3 && !lane_port.contains_key(&o.id) && twins(usb, l, o));
        let of: Vec<&&usb::Lane> = std::iter::once(l).chain(pair).collect();
        let kind = if macbook || of.iter().any(|l| l.connector == Connector::C) {
            "usb-c"
        } else if of.iter().any(|l| l.connector == Connector::A) {
            "usb-a"
        } else {
            "usb"
        };
        of.iter().for_each(|l| {
            lane_port.insert(l.id, ports.len());
        });
        // Même prise, qu'un appareil USB 2 ou USB 3 y soit branché : ses voies sont toujours dans le même ordre
        let mut lanes: Vec<String> = of.iter().map(|l| format!("{:08x}", l.location)).collect();
        lanes.sort();
        ports.push(Port::new(lanes.join("+"), kind, true));
    }
    for (l, &p) in &lane_port {
        let speed = usb.devices.iter().filter(|d| d.lane == Some(*l)).map(|d| d.speed).fold(0.0, f64::max);
        ports[p].ss_plus |= speed >= 10_000.0;
        if speed > ports[p].seen_mbps.unwrap_or(10_000.0) {
            ports[p].seen_mbps = Some(speed);
        }
    }
    // Numéro d'ordre quand plusieurs prises sont du même type
    for i in 0..ports.len() {
        let same = |p: &Port| p.kind == ports[i].kind && p.usb3 == ports[i].usb3;
        if ports.iter().filter(|p| same(p)).count() > 1 {
            let n = ports[..i].iter().filter(|p| same(p)).count() as u32 + 1;
            ports[i].n = Some(n);
        }
    }
    Found { ports, lane_port, socket_port, inner_port }
}
/// Prises avant d'un Mac mini ou d'un Mac Studio : un hub monté dans le Mac les dessert. macOS les nomme aussi, mais sans dire laquelle
/// est au bout de chaque sortie du hub : celles qui sont occupées, dans l'ordre
fn behind_inner_hub(usb: &Topology, sockets: &[Socket], socket_port: &[Option<usize>], lane_port: &HashMap<u64, usize>) -> HashMap<u64, usize> {
    let plugged: Vec<&Usb> = usb.devices.iter().filter(|d| usb.is_external(d) && d.parent.and_then(|p| usb.device(p)).is_some_and(|h| usb.is_inner_hub(h))).collect();
    // Seules les prises reliées directement à la puce négocient la puissance (« CC »)
    let simple = sockets.iter().zip(socket_port).filter(|(s, _)| s.is_usb() && !s.supported.is_empty() && !s.carries("CC"));
    let free: Vec<(&Socket, usize)> = simple.filter_map(|(s, p)| Some((s, (*p)?))).filter(|(_, p)| !lane_port.values().any(|x| x == p)).collect();
    let busy: Vec<usize> = free.iter().filter(|(s, _)| s.connected).map(|(_, p)| *p).collect();
    let mut outlets: Vec<u32> = plugged.iter().map(|d| d.outlet()).collect();
    outlets.sort_unstable();
    outlets.dedup();
    let port = |outlet: u32| match outlets.iter().position(|o| *o == outlet) {
        Some(rank) if busy.len() == outlets.len() => busy.get(rank).copied(),
        _ => free.get((outlet as usize).checked_sub(1)?).map(|(_, p)| *p),
    };
    plugged.iter().filter_map(|d| Some((d.id, port(d.outlet())?))).collect()
}
/// Voies USB 2 et USB 3 de la même prise : l'une désigne l'autre, ou chacune porte une moitié du même hub
fn twins(usb: &Topology, a: &usb::Lane, b: &usb::Lane) -> bool {
    let names = |x: &usb::Lane, y: &usb::Lane| x.companion.as_deref().is_some_and(|c| c.rsplit('/').next().is_some_and(|last| last.split('@').next() == Some(&y.name) && last.ends_with(&format!("{:08x}", y.location))));
    let hub = |l: &usb::Lane| usb.devices.iter().find(|d| d.parent.is_none() && d.lane == Some(l.id) && d.is_hub()).map(|d| d.vid);
    names(a, b) || names(b, a) || hub(a).is_some_and(|v| hub(b) == Some(v))
}

/// Écran externe, ce que le registre en dit, et la prise par laquelle passe son image
struct Screen {
    shown: Shown,
    known: Option<display::Known>,
    socket: Option<usize>,
}

fn screens(shown: &[Shown], r: &Registry, sockets: &[Socket]) -> Vec<Screen> {
    let mut known = display::known(r);
    let mut out: Vec<Screen> = shown
        .iter()
        .filter(|s| !s.built_in)
        .map(|s| {
            let i = known.iter().position(|k| (k.vendor, k.product) == (s.vendor, s.product));
            Screen { shown: s.clone(), known: i.map(|i| known.remove(i)), socket: None }
        })
        .collect();
    let mut videos: Vec<(usize, &sockets::Video)> = sockets.iter().enumerate().flat_map(|(i, s)| s.video.iter().map(move |v| (i, v))).collect();
    // Prise dont le contrôleur connaît le modèle de l'écran
    for s in &mut out {
        let same = |v: &sockets::Video| v.product == Some(s.shown.product as i64) && v.vendor.is_none_or(|x| x == s.shown.vendor as i64) || v.name.is_some() && v.name.as_deref() == s.known.as_ref().map(|k| k.edid.name.as_str());
        if let Some(i) = videos.iter().position(|(_, v)| same(v)) {
            s.socket = Some(videos.remove(i).0);
        }
    }
    // Sinon par élimination : l'écran HDMI est sur la prise HDMI, et le dernier écran sur la dernière prise
    let real = |s: &Screen| s.known.is_some() && s.socket.is_none();
    for hdmi in [true, false] {
        let of = |s: &Screen| real(s) && (s.known.as_ref().is_some_and(|k| k.connection == Some("hdmi")) == hdmi);
        let left: Vec<usize> = videos.iter().enumerate().filter(|(_, (i, _))| (sockets[*i].kind == Kind::Hdmi) == hdmi).map(|(n, _)| n).collect();
        if let ([one], 1) = (left.as_slice(), out.iter().filter(|s| of(s)).count()) {
            let at = videos.remove(*one).0;
            out.iter_mut().find(|s| of(s)).unwrap().socket = Some(at);
        }
    }
    if let ([(at, _)], 1) = (videos.as_slice(), out.iter().filter(|s| real(s)).count()) {
        out.iter_mut().find(|s| real(s)).unwrap().socket = Some(*at);
    }
    out
}

/// Appareils Bluetooth connectés : claviers, souris et manettes (registre), casques et enceintes (son)
fn bluetooth(r: &Registry, sounds: &[Sound]) -> Vec<Device> {
    let mut out: Vec<Device> = Vec::new();
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut add = |address: String, name: String, category: &str, low_energy: bool, battery: Option<i64>| {
        // Le même casque est vu par ses touches et par ses sorties audio ; l'adresse manque parfois d'un côté
        let known = |(a, n): &(String, String)| if a.is_empty() || address.is_empty() { *n == name } else { *a == address };
        if address.is_empty() && name.is_empty() || seen.iter().any(known) {
            return;
        }
        seen.push((address.clone(), name.clone()));
        let raw = if address.is_empty() { fingerprint(&name).to_uppercase() } else { address.replace(':', "") };
        let mut d = Device::new(format!("{}\\DEV_{raw}", if low_energy { "BTHLE" } else { "BTHENUM" }), category, name, if low_energy { "bluetooth-le" } else { "bluetooth" });
        d.tags = vec!["bluetooth".into()];
        d.add_info("btAddress", address);
        d.port_type = Some("bluetooth".into());
        d.battery = battery.filter(|p| (0..=100).contains(p));
        out.push(d);
    };
    let address = |n: &Node| ["DeviceAddress", "SerialNumber"].iter().filter_map(|k| n.props.text(k)).map(|t| sound::address(&t)).find(|a| !a.is_empty()).unwrap_or_default();
    // Un même appareil a souvent plusieurs entrées (clavier, touches multimédia…) : on les réunit
    let wireless: Vec<(&Node, String)> = r.all(usb::HID).filter(|n| n.props.text("Transport").is_some_and(|t| t.starts_with("Bluetooth"))).map(|n| (n, address(n))).collect();
    for (n, addr) in &wireless {
        let name = n.props.text("Product").unwrap_or_default();
        let same: Vec<&Node> = wireless.iter().filter(|(m, a)| if addr.is_empty() { m.props.text("Product").unwrap_or_default() == name } else { a == addr }).map(|(m, _)| *m).collect();
        let usages: Vec<(i64, i64)> = same.iter().flat_map(|m| usb::usages(m)).collect();
        let has = |u: i64| usages.contains(&(1, u));
        let first = usages.iter().find(|u| matches!(u, (1, 2) | (1, 6))).copied();
        let category = match () {
            _ if has(4) || has(5) => "gamepad",
            _ if first == Some((1, 6)) => "keyboard",
            _ if first == Some((1, 2)) => "mouse",
            _ => bluetooth_category(0, &name),
        };
        let battery = same.iter().find_map(|m| m.props.int("BatteryPercent")).or_else(|| r.all(WIRELESS).find(|m| if addr.is_empty() { m.props.text("Product").as_deref() == Some(&name) } else { &address(m) == addr })?.props.int("BatteryPercent"));
        let low = n.props.text("Transport").is_some_and(|t| t.contains("Low Energy"));
        // Claviers et souris d'Apple : macOS les nomme parfois d'après leur propriétaire
        add(addr.clone(), if name.is_empty() { vendor_name(&format!("{:04X}", n.props.int("VendorID").unwrap_or(0))).unwrap_or("Bluetooth").into() } else { name }, category, low, battery);
    }
    for (addr, name) in sound::bluetooth(sounds) {
        let category = match bluetooth_category(0, &name) {
            "phone" => "phone",
            _ => "audio",
        };
        add(addr, name, category, false, None);
    }
    out
}

/// Ce qui est branché directement sur une prise. Un hub USB 3 y apparaît deux fois, une par voie : `top`, la plus rapide d'abord.
fn link(usb: &Topology, top: &[&Usb]) -> Option<Link> {
    let first = top.first()?;
    // Le hub et ce qui y est branché directement, sans descendre dans un autre hub : l'écran branché en USB derrière une
    // station ne doit pas faire passer la station pour l'écran
    let tree: Vec<&Usb> = top.iter().flat_map(|d| std::iter::once(*d).chain(usb.children(d.id).filter(|c| !c.is_hub()))).collect();
    fn billboard(usb: &Topology, d: &Usb, depth: u32) -> bool {
        d.is_billboard() || (depth > 0 && usb.children(d.id).any(|c| billboard(usb, c, depth - 1)))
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
        self_powered: false,
        milliamps: first.max_ma,
        vids: sorted(tree.iter().map(|d| d.vid4()).collect()),
        parts: sorted(tree.iter().filter_map(|d| d.product.clone()).take(24).collect()),
    })
}

/// « MacBookPro16,1 » → « MacBook Pro (16,1) » : le nom commercial n'est écrit que dans les Mac à puce Apple
pub fn model_name(code: &str) -> String {
    let at = code.find(|c: char| c.is_ascii_digit()).unwrap_or(code.len());
    let (family, number) = code.split_at(at);
    let family = match family {
        "MacBookPro" => "MacBook Pro",
        "MacBookAir" => "MacBook Air",
        "Macmini" => "Mac mini",
        "MacPro" => "Mac Pro",
        "iMacPro" => "iMac Pro",
        f => f,
    };
    if number.is_empty() { family.into() } else { format!("{family} ({number})") }
}

/// Le Mac : nom, modèle, système
#[cfg(target_os = "macos")]
fn computer() -> Computer {
    let text = |key: &std::ffi::CStr| {
        let (mut buf, mut len) = ([0u8; 128], 128usize);
        let ok = unsafe { libc::sysctlbyname(key.as_ptr(), buf.as_mut_ptr() as *mut _, &mut len, std::ptr::null_mut(), 0) } == 0;
        if ok { crate::names::clean(String::from_utf8_lossy(&buf[..len.min(128)]).trim_matches('\0')) } else { String::new() }
    };
    let product = super::sys::Entry::at("IODeviceTree:/product").and_then(|e| e.get("product-name")).and_then(|p| p.text());
    Computer { name: net::computer_name(), maker: "Apple".into(), model: product.unwrap_or_else(|| model_name(&text(c"hw.model"))), os: format!("macOS {}", text(c"kern.osproductversion")).trim().into() }
}
