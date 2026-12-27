//! Le collecteur Linux sur un faux PC : une arborescence /sys écrite par ces essais, comme le noyau la présenterait.
#![cfg(target_os = "linux")]
use rustports_core::collect::Collector;
use rustports_core::engine::Engine;
use rustports_core::model::{Device, Snapshot};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

const LETTERS: &str = "1000000000007 ff9f207ac14057ff febeffdfffefffff fffffffffffffffe";

/// Faux PC, effacé à la fin de l'essai
struct Pc(PathBuf);
impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

impl Pc {
    fn new() -> Pc {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("rustports-sys-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        fs::create_dir_all(&dir).unwrap();
        Pc(dir)
    }
    fn file(&self, path: &str, content: impl AsRef<[u8]>) -> &Self {
        let p = self.0.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, content).unwrap();
        self
    }
    /// Attributs d'un même dossier : « nom=valeur », un par ligne
    fn attrs(&self, dir: &str, list: &str) -> &Self {
        fs::create_dir_all(self.0.join(dir)).unwrap();
        for l in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let (k, v) = l.split_once('=').unwrap();
            self.file(&format!("{dir}/{k}"), format!("{v}\n"));
        }
        self
    }
    /// Lien relatif, comme dans /sys
    fn link(&self, path: &str, to: &str) -> &Self {
        let p = self.0.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::create_dir_all(self.0.join(to)).unwrap();
        let up = "../".repeat(path.matches('/').count());
        symlink(format!("{up}{to}"), p).unwrap();
        self
    }
    /// Hub racine et ses prises : (numéro, accès)
    fn root_hub(&self, n: u32, controller: &str, speed: u32, ports: &[(u32, &str)]) -> &Self {
        let dir = format!("{controller}/usb{n}");
        self.attrs(&dir, &format!("speed={speed}\nidVendor=1d6b\nbDeviceClass=09"));
        self.link(&format!("sys/bus/usb/devices/usb{n}"), &dir);
        for (p, access) in ports {
            self.attrs(&format!("{dir}/{n}-0:1.0/usb{n}-port{p}"), &format!("connect_type={access}\nlocation=0x00000000"));
        }
        self
    }
    /// Relie deux voies de la même prise
    fn peers(&self, a: (&str, u32, u32), b: (&str, u32, u32)) -> &Self {
        let at = |(c, n, p): (&str, u32, u32)| format!("{c}/usb{n}/{n}-0:1.0/usb{n}-port{p}");
        self.link(&format!("{}/peer", at(a)), &at(b)).link(&format!("{}/peer", at(b)), &at(a))
    }
    /// Relie une voie USB à une prise USB‑C
    fn typec(&self, socket: u32, (c, n, p): (&str, u32, u32)) -> &Self {
        let (port, lane) = (format!("sys/devices/ucsi/typec/port{socket}"), format!("{c}/usb{n}/{n}-0:1.0/usb{n}-port{p}"));
        self.link(&format!("{lane}/connector"), &port).link(&format!("{port}/usb{n}-port{p}"), &lane)
    }
    /// Appareil USB. `at` : dossier du hub qui le porte ; renvoie son dossier
    fn usb(&self, at: &str, name: &str, ids: (&str, &str), speed: u32, attrs: &str) -> String {
        let dir = format!("{at}/{name}");
        self.attrs(&dir, &format!("idVendor={}\nidProduct={}\nspeed={speed}\nbDeviceClass=00\nbmAttributes=a0\nbMaxPower=100mA\nremovable=unknown\nauthorized=1\ndevnum=7\n{attrs}", ids.0, ids.1));
        self.link(&format!("sys/bus/usb/devices/{name}"), &dir);
        dir
    }
    fn interface(&self, device: &str, n: u32, class: (&str, &str, &str), driver: &str) -> String {
        let name = device.rsplit('/').next().unwrap();
        let dir = format!("{device}/{name}:1.{n}");
        self.attrs(&dir, &format!("bInterfaceNumber=0{n}\nbInterfaceClass={}\nbInterfaceSubClass={}\nbInterfaceProtocol={}", class.0, class.1, class.2));
        if !driver.is_empty() {
            self.link(&format!("{dir}/driver"), &format!("sys/bus/usb/drivers/{driver}"));
        }
        dir
    }
    fn input(&self, interface: &str, n: u32, name: &str, key: &str, rel: &str) -> &Self {
        self.attrs(&format!("{interface}/0003:046D:C52B.000{n}/input/input{n}"), &format!("name={name}")).attrs(&format!("{interface}/0003:046D:C52B.000{n}/input/input{n}/capabilities"), &format!("key={key}\nrel={rel}\nabs=0"))
    }
    /// Écran : EDID minimal d'un DELL U2723QE (« DEL41A8 »)
    fn screen(&self, gpu: &str, card: u32, connector: &str, name: &str) -> &Self {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0]);
        e[8..12].copy_from_slice(&[0x10, 0xAC, 0xA8, 0x41]);
        (e[16], e[17], e[21], e[22]) = (12, 32, 60, 34);
        e[72..77].copy_from_slice(&[0, 0, 0, 0xFC, 0]);
        let text = format!("{name}\n");
        e[77..77 + text.len()].copy_from_slice(text.as_bytes());
        let dir = format!("{gpu}/drm/card{card}/card{card}-{connector}");
        self.attrs(&dir, "status=connected\nenabled=enabled\nmodes=3840x2160").file(&format!("{dir}/edid"), e);
        if !self.0.join(format!("{gpu}/drm/card{card}/device")).exists() {
            self.link(&format!("{gpu}/drm/card{card}/device"), gpu);
        }
        self.link(&format!("sys/class/drm/card{card}-{connector}"), &dir)
    }
    fn collect(&self) -> Snapshot {
        Collector::at(&self.0).collect()
    }
    /// Collecte complétée par le moteur : prises, stations, chargeur, conseils
    fn full(&self) -> Snapshot {
        let mut s = self.collect();
        rustports_core::ports::enrich(&mut s);
        s
    }
}

const PCH: &str = "sys/devices/pci0000:00/0000:00:14.0";
const TCSS: &str = "sys/devices/pci0000:00/0000:00:0d.0";
const GPU: &str = "sys/devices/pci0000:00/0000:00:02.0";

/// Portable récent : une prise USB‑A, deux USB‑C (leurs voies USB 3 sont sur un autre contrôleur), webcam et Bluetooth internes
fn laptop() -> Pc {
    let pc = Pc::new();
    pc.attrs("sys/class/dmi/id", "chassis_type=10\nsys_vendor=LENOVO\nproduct_name=21AHCTO1WW\nproduct_version=ThinkPad T14 Gen 3")
        .file("proc/sys/kernel/hostname", "portable\n")
        .file("etc/os-release", "NAME=Ubuntu\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\n")
        .root_hub(1, PCH, 480, &[(1, "hotplug"), (2, "hotplug"), (3, "hotplug"), (4, "hardwired"), (5, "hardwired"), (6, "not used")])
        .root_hub(2, PCH, 10000, &[(1, "hotplug")])
        .root_hub(4, TCSS, 20000, &[(1, "hotplug"), (2, "hotplug")])
        .peers((PCH, 1, 1), (PCH, 2, 1))
        .typec(0, (PCH, 1, 2))
        .typec(0, (TCSS, 4, 1))
        .typec(1, (PCH, 1, 3))
        .typec(1, (TCSS, 4, 2))
        .link("sys/class/typec/port0", "sys/devices/ucsi/typec/port0")
        .link("sys/class/typec/port1", "sys/devices/ucsi/typec/port1")
        .attrs("sys/devices/ucsi/typec/port0", "power_role=[source] sink")
        .attrs("sys/devices/ucsi/typec/port1", "power_role=[source] sink");
    let cam = pc.usb(&format!("{PCH}/usb1"), "1-4", ("04f2", "b74f"), 480, "product=Integrated Camera\nremovable=fixed");
    pc.interface(&cam, 0, ("0e", "01", "00"), "uvcvideo");
    let bt = pc.usb(&format!("{PCH}/usb1"), "1-5", ("8087", "0033"), 12, "removable=fixed");
    pc.interface(&bt, 0, ("e0", "01", "01"), "btusb");
    for (n, a) in [("AC", "POWER_SUPPLY_TYPE=Mains\nPOWER_SUPPLY_ONLINE=0"), ("BAT0", "POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_PRESENT=1\nPOWER_SUPPLY_STATUS=Discharging\nPOWER_SUPPLY_CAPACITY=80\nPOWER_SUPPLY_CYCLE_COUNT=312\nPOWER_SUPPLY_POWER_NOW=8900000\nPOWER_SUPPLY_VOLTAGE_NOW=12345000\nPOWER_SUPPLY_ENERGY_FULL_DESIGN=57000000\nPOWER_SUPPLY_ENERGY_FULL=49590000\nPOWER_SUPPLY_ENERGY_NOW=40000000")] {
        pc.file(&format!("sys/devices/acpi/{n}/uevent"), a).link(&format!("sys/class/power_supply/{n}"), &format!("sys/devices/acpi/{n}"));
    }
    pc
}

fn find<'a>(s: &'a Snapshot, name: &str) -> &'a Device {
    s.devices.iter().find(|d| d.name == name).unwrap_or_else(|| panic!("{name} absent : {:?}", s.devices.iter().map(|d| &d.name).collect::<Vec<_>>()))
}

#[test]
fn portable_au_repos() {
    let pc = laptop();
    let s = pc.full();
    assert_eq!((s.computer.name.as_str(), s.computer.model.as_str(), s.computer.os.as_str()), ("portable", "ThinkPad T14 Gen 3", "Ubuntu 24.04.1 LTS"));
    // Trois prises physiques, pas sept voies ; ni webcam ni Bluetooth internes
    assert_eq!(s.ports.iter().map(|p| (p.kind.as_str(), p.usb3, p.n)).collect::<Vec<_>>(), [("usb-c", true, Some(1)), ("usb-c", true, Some(2)), ("usb-a", true, None)]);
    assert!(s.devices.is_empty(), "{:?}", s.devices);
    let p = &s.power;
    assert_eq!((p.on_ac, p.has_battery, p.laptop, p.battery_percent, p.draw_w, p.health_percent, p.cycles), (false, true, Some(true), Some(80), Some(8.9), Some(87), Some(312)));
    assert_eq!((p.capacity_wh, p.voltage, p.remaining_minutes), (Some(49.6), Some(12.35), Some(269)));
}

#[test]
fn cle_usb_et_ses_volumes() {
    let pc = laptop();
    let key = pc.usb(&format!("{PCH}/usb2"), "2-1", ("0781", "5588"), 5000, "product=Extreme\nmanufacturer=SanDisk\nserial=4C530001\nbMaxPower=896mA\nbmAttributes=80");
    let i = pc.interface(&key, 0, ("08", "06", "50"), "usb-storage");
    let disk = format!("{i}/host6/target6:0:0/6:0:0:0/block/sdb");
    pc.attrs(&disk, "size=125031680\nremovable=1\ndev=8:16").attrs(&format!("{disk}/device"), "vendor=SanDisk \nmodel=Extreme         ").attrs(&format!("{disk}/sdb1"), "dev=8:17\nsize=125029376").link("sys/block/sdb", &disk);
    pc.file("proc/self/mountinfo", "29 1 259:2 / / rw - ext4 /dev/nvme0n1p2 rw\n88 29 8:17 / /media/jean/Mes\\040photos rw,nosuid shared:4 - exfat /dev/sdb1 rw\n").file("run/udev/data/b8:17", "E:ID_FS_LABEL_ENC=Mes\\x20photos\nE:ID_FS_TYPE=exfat\n");
    fs::create_dir_all(pc.0.join("media/jean/Mes photos")).unwrap();
    let s = pc.full();
    assert_eq!(s.devices.len(), 1);
    let d = find(&s, "SanDisk Extreme");
    assert_eq!((d.id.as_str(), d.category.as_str(), d.vendor.as_deref(), d.speed_mbps, d.watts), (r"USB\VID_0781&PID_5588\4C530001", "storage", Some("SanDisk"), Some(5000.0), Some(4.48)));
    let port = s.port(d.port_ref.as_deref().unwrap()).unwrap();
    assert_eq!((port.kind.as_str(), port.usb3, port.device_id.as_deref()), ("usb-a", true, Some(d.id.as_str())));
    let v = &d.info.iter().find(|(k, _)| k == "volume").expect("volume ouvert").1;
    assert_eq!((v["letter"].as_str(), v["label"].as_str(), v["fs"].as_str()), (Some("Mes photos"), None, Some("exFAT")));
    assert!(v["size"].as_f64().unwrap() > 0.0);
    // Le moteur la propose à l'éjection
    let dir = pc.0.join("reglages");
    let mut e = Engine::open(&dir);
    e.apply(pc.collect());
    assert_eq!(e.eject_target(&d.id).as_deref(), Ok(r"USB\2-1\VID_0781&PID_5588\4C530001"));
    assert_eq!(e.drives().iter().map(|(d, l)| (d.name.as_str(), l.clone())).collect::<Vec<_>>(), [("SanDisk Extreme", vec!["Mes photos".to_string()])]);
}

/// Station USB‑C sur la première prise, chargeur sur la seconde
fn with_dock(pc: &Pc) {
    let hub2 = pc.usb(&format!("{PCH}/usb1"), "1-2", ("17ef", "a391"), 480, "product=USB2.0 Hub\nbDeviceClass=09\nbmAttributes=e0\nbMaxPower=0mA");
    let hub3 = pc.usb(&format!("{TCSS}/usb4"), "4-1", ("17ef", "a392"), 10000, "product=ThinkPad USB-C Dock Gen2 USB Hub\nbDeviceClass=09\nbmAttributes=e0\nbMaxPower=0mA");
    pc.usb(&hub2, "1-2.4", ("17ef", "30ab"), 12, "product=USB Billboard Device\nbDeviceClass=11");
    let keyboard = pc.usb(&hub2, "1-2.1", ("046d", "c52b"), 12, "product=USB Receiver\nmanufacturer=Logitech\nbMaxPower=98mA");
    let i = pc.interface(&keyboard, 0, ("03", "01", "01"), "usbhid");
    pc.input(&i, 3, "Logitech Wireless Keyboard K270", LETTERS, "0");
    let i = pc.interface(&keyboard, 1, ("03", "01", "02"), "usbhid");
    pc.input(&i, 4, "Logitech MX Master 3S", "ffff0000 0 0 0 0", "1943");
    pc.file(&format!("{i}/0003:046D:C52B.0004/power_supply/hidpp_battery_0/uevent"), "POWER_SUPPLY_TYPE=Battery\nPOWER_SUPPLY_SCOPE=Device\nPOWER_SUPPLY_CAPACITY=55\nPOWER_SUPPLY_MODEL_NAME=MX Master 3S\nPOWER_SUPPLY_STATUS=Discharging\n")
        .link("sys/class/power_supply/hidpp_battery_0", &format!("{i}/0003:046D:C52B.0004/power_supply/hidpp_battery_0"));
    let lan = pc.usb(&hub3, "4-1.2", ("17ef", "a387"), 5000, "product=ThinkPad Lan\nmanufacturer=Realtek\nserial=3C18A0112233");
    let i = pc.interface(&lan, 0, ("ff", "ff", "00"), "r8152");
    let net = format!("{i}/net/enx3c18a0112233");
    pc.attrs(&net, "carrier=1\noperstate=up\nspeed=1000\nifindex=5\naddress=3c:18:a0:11:22:33").file(&format!("{net}/uevent"), "INTERFACE=enx3c18a0112233\n").link(&format!("{net}/device"), &i).link("sys/class/net/enx3c18a0112233", &net);
    pc.screen(GPU, 1, "DP-1", "DELL U2723QE").link(&format!("{GPU}/drm/card1/card1-DP-1/typec_connector"), "sys/devices/ucsi/typec/port0");
}
fn with_charger(pc: &Pc, socket: u32) {
    let port = format!("sys/devices/ucsi/typec/port{socket}");
    pc.attrs(&port, "power_role=source [sink]");
    let caps = format!("{port}/port{socket}-partner/usb_power_delivery/source-capabilities");
    pc.attrs(&format!("{caps}/1:fixed_supply"), "voltage=5000mV\nmaximum_current=3000mA").attrs(&format!("{caps}/4:fixed_supply"), "voltage=20000mV\nmaximum_current=3250mA").attrs(&format!("{caps}/5:programmable_supply"), "maximum_voltage=21000mV\nminimum_voltage=3300mV\nmaximum_current=5000mA");
    pc.file("sys/devices/acpi/AC/uevent", "POWER_SUPPLY_TYPE=Mains\nPOWER_SUPPLY_ONLINE=1");
}

#[test]
fn station_ecran_et_chargeur_sur_leurs_prises() {
    let pc = laptop();
    with_dock(&pc);
    with_charger(&pc, 1);
    let s = pc.full();
    let (c1, c2) = (&s.ports[0], &s.ports[1]);
    let dock = s.devices.iter().find(|d| d.category == "dock").expect("station reconnue");
    assert_eq!((dock.name.as_str(), dock.port_ref.as_deref()), ("ThinkPad USB-C Dock Gen2", Some(c1.id.as_str())));
    // L'écran : Linux dit que l'image passe par la prise de la station
    let screen = find(&s, "DELL U2723QE");
    assert_eq!((screen.dock.as_deref(), screen.port_ref.as_deref(), screen.info_str("note"), screen.info_str("model")), (Some(dock.id.as_str()), Some(c1.id.as_str()), Some("usbc-dock"), Some("DEL41A8")));
    let keyboard = find(&s, "USB Receiver");
    assert_eq!((keyboard.category.as_str(), keyboard.battery, keyboard.dock.as_deref(), keyboard.powered_by_hub), ("keyboard", Some(55), Some(dock.id.as_str()), true));
    assert!(keyboard.info_str("functions").unwrap().contains("MX Master 3S"));
    let lan = find(&s, "ThinkPad Lan");
    assert_eq!((lan.connection.as_str(), lan.speed_mbps, lan.info_str("mac"), lan.dock.as_deref()), ("ethernet-usb", Some(1000.0), Some("3C:18:A0:11:22:33"), Some(dock.id.as_str())));
    assert!(lan.id.starts_with("NET:") && !lan.id.to_lowercase().contains("3c18a0"), "l'adresse MAC reste hors de l'identifiant");
    // Le chargeur : sa puissance, et la prise qui alimente le PC
    let charger = s.device("POWER:AC").unwrap();
    assert_eq!((charger.port_ref.as_deref(), charger.port_type.as_deref(), charger.dock.as_deref()), (Some(c2.id.as_str()), Some("usb-c"), None));
    assert_eq!((c2.device_id.as_deref(), c2.watts, s.power.charger_seen_w), (Some("POWER:AC"), None, Some(65.0)));
    assert!(s.devices.iter().all(|d| !d.name.contains("Billboard")));
    // Seul le récepteur peut taper
    assert_eq!(pc.collect().keyboards.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["USB Receiver"]);
}

#[test]
fn puissance_annoncee_ou_indiquee() {
    let pc = laptop();
    with_charger(&pc, 0);
    let mut e = Engine::open(pc.0.join("reglages"));
    e.apply(pc.collect());
    assert_eq!(e.snapshot.as_ref().unwrap().power.charger_w, Some(65.0), "annoncée par le chargeur");
    e.set_charger(Some(45.0)).unwrap();
    assert_eq!(e.snapshot.as_ref().unwrap().power.charger_w, Some(45.0), "l'utilisateur a le dernier mot");
    e.set_charger(None).unwrap();
    assert_eq!(e.snapshot.as_ref().unwrap().power.charger_w, Some(65.0));
}

#[test]
fn ecran_usbc_qui_charge_le_pc() {
    let pc = laptop();
    with_charger(&pc, 0);
    // Aucun lien dans /sys, mais une seule prise USB‑C transporte une image : c'est la sienne
    pc.attrs("sys/devices/ucsi/typec/port0/port0-partner/port0-partner.0", "svid=ff01\nactive=yes").screen(GPU, 1, "DP-2", "DELL P2722HE").screen(GPU, 1, "eDP-1", "interne");
    let s = pc.full();
    let screen = find(&s, "DELL P2722HE");
    assert_eq!((screen.port_ref.as_deref(), screen.info_str("note")), (Some(s.ports[0].id.as_str()), Some("usbc-dp-alt")));
    let charger = s.device("POWER:AC").unwrap();
    assert_eq!((charger.port_ref.as_deref(), charger.dock.as_deref()), (Some(s.ports[0].id.as_str()), Some(screen.id.as_str())), "le chargeur, c'est l'écran");
    assert_eq!(s.ports[0].device_id.as_deref(), Some(screen.id.as_str()));
    assert_eq!(s.devices.len(), 2, "l'écran intégré n'est pas listé");
}

#[test]
fn choix_de_l_utilisateur_avant_celui_du_fabricant() {
    let pc = laptop();
    pc.screen(GPU, 1, "DP-1", "DELL U2723QE").link(&format!("{GPU}/drm/card1/card1-DP-1/typec_connector"), "sys/devices/ucsi/typec/port0");
    let mut e = Engine::open(pc.0.join("reglages"));
    e.apply(pc.collect());
    let (out, c2) = {
        let s = e.snapshot.as_ref().unwrap();
        assert_eq!(find(s, "DELL U2723QE").port_ref.as_deref(), Some(s.ports[0].id.as_str()));
        (find(s, "DELL U2723QE").output.clone().unwrap(), s.ports[1].id.clone())
    };
    e.set_output(&out, Some(&format!("port:{c2}"))).unwrap();
    e.apply(pc.collect());
    assert_eq!(find(e.snapshot.as_ref().unwrap(), "DELL U2723QE").port_ref.as_deref(), Some(c2.as_str()));
}

/// PC fixe dont le fabricant n'a rien décrit : seules les prises occupées par un appareil externe se voient
#[test]
fn pc_fixe_sans_description() {
    let pc = Pc::new();
    pc.attrs("sys/class/dmi/id", "chassis_type=3\nsys_vendor=To Be Filled By O.E.M.\nboard_vendor=ASRock\nboard_name=B650M")
        .root_hub(1, PCH, 480, &[(1, "unknown"), (2, "unknown"), (3, "unknown"), (4, "unknown")])
        .root_hub(2, PCH, 10000, &[(1, "unknown"), (2, "unknown")]);
    let bt = pc.usb(&format!("{PCH}/usb1"), "1-3", ("8087", "0032"), 12, "product=AX210 Bluetooth");
    pc.interface(&bt, 0, ("e0", "01", "01"), "btusb");
    let mouse = pc.usb(&format!("{PCH}/usb1"), "1-2", ("1532", "0084"), 12, "product=Razer DeathAdder V2\nmanufacturer=Razer");
    let i = pc.interface(&mouse, 0, ("03", "01", "02"), "usbhid");
    pc.input(&i, 5, "Razer Razer DeathAdder V2", "ff0000 0 0 0 0", "1943");
    let s = pc.full();
    assert_eq!((s.computer.maker.as_str(), s.computer.model.as_str()), ("ASRock", "B650M"));
    assert_eq!(s.device("POWER:AC").unwrap().name_key.as_deref(), Some("mains"), "pas de chargeur");
    assert_eq!(s.ports.iter().map(|p| (p.kind.as_str(), p.usb3)).collect::<Vec<_>>(), [("usb", false)], "type de prise inconnu : ni A ni C");
    let m = find(&s, "Razer DeathAdder V2");
    assert_eq!((m.category.as_str(), m.port_type.as_deref()), ("mouse", Some("usb")));
    assert!(s.power.on_ac && !s.power.has_battery && s.device("POWER:AC").is_some());
    assert_eq!(s.devices.len(), 2, "Bluetooth intégré non listé");
}

const AMD: &str = "sys/devices/pci0000:00/0000:00:02.1/0000:0b:00.0";

/// Tour montée soi-même : la carte mère dit la même chose (`access`) de toutes ses prises, y compris de celles où sont reliés
/// ses propres composants. Branchés par l'utilisateur : clavier, souris, casque, SSD.
fn tower(access: &str) -> Pc {
    let pc = Pc::new();
    let usb2: Vec<(u32, &str)> = (1..=12).map(|p| (p, access)).collect();
    let usb3: Vec<(u32, &str)> = (1..=4).map(|p| (p, access)).collect();
    pc.attrs("sys/class/dmi/id", "chassis_type=3\nsys_vendor=ASUS\nboard_vendor=ASUSTeK COMPUTER INC.\nboard_name=ROG STRIX B650E-F GAMING WIFI").root_hub(1, AMD, 480, &usb2).root_hub(2, AMD, 10000, &usb3);
    if access == "hotplug" {
        for p in 1..=4 {
            pc.peers((AMD, 1, p), (AMD, 2, p));
        }
    }
    let on = |port: u32, ids: (&str, &str), name: &str, functions: &[(&str, &str, &str)]| {
        let d = pc.usb(&format!("{AMD}/usb1"), &format!("1-{port}"), ids, 12, &format!("product={name}"));
        functions.iter().enumerate().map(|(n, f)| pc.interface(&d, n as u32, *f, "")).collect::<Vec<_>>()
    };
    const HID: (&str, &str, &str) = ("03", "00", "00");
    let keyboard = on(5, ("1b1c", "1bb3"), "K70 PRO", &[("03", "01", "01")]);
    pc.input(&keyboard[0], 3, "K70 PRO", LETTERS, "0");
    let mouse = on(6, ("046d", "c08b"), "G502 HERO", &[("03", "01", "02")]);
    pc.input(&mouse[0], 4, "G502 HERO", "ffff0000 0 0 0 0", "1943");
    on(2, ("0951", "16a4"), "HyperX 7.1 Audio", &[("01", "01", "00"), HID]);
    let ssd = pc.usb(&format!("{AMD}/usb2"), "2-1", ("04e8", "61f5"), 10000, "product=Portable SSD T7\nserial=S5T7");
    let disk = format!("{}/host6/target6:0:0/6:0:0:0/block/sdb", pc.interface(&ssd, 0, ("08", "06", "62"), "uas"));
    pc.attrs(&disk, "size=1953525168\ndev=8:16").attrs(&format!("{disk}/device"), "vendor=Samsung\nmodel=Portable SSD T7").link("sys/block/sdb", &disk);
    // Dans le boîtier : éclairage, Bluetooth et son de la carte mère, refroidissement, alimentation
    on(8, ("0b05", "19af"), "AURA LED Controller", &[HID]);
    on(9, ("0489", "e0e2"), "Wireless_Device", &[("e0", "01", "01"), ("e0", "01", "01")]);
    on(10, ("0b05", "1a52"), "USB Audio", &[("01", "01", "20"), ("01", "02", "20"), HID]);
    on(11, ("1e71", "2007"), "NZXT Kraken Base", &[HID]);
    on(12, ("1b1c", "1c07"), "HX1000i Power Supply", &[HID]);
    pc
}

/// Un PC fixe ne montre que ce qui est branché, même si sa carte mère déclare mal ses prises, ou ne les déclare pas
#[test]
fn composants_internes_d_un_pc_fixe() {
    for access in ["hotplug", "unknown"] {
        let s = tower(access).full();
        let mut names: Vec<&str> = s.devices.iter().map(|d| d.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["", "G502 HERO", "HyperX 7.1 Audio", "K70 PRO", "Samsung Portable SSD T7"], "{access}");
        assert_eq!(s.ports.iter().filter(|p| p.device_id.is_some()).count(), 4, "{access}");
        // Prises déclarées : les sept qui sont dehors, sans les cinq de l'intérieur ; sinon, celles qui servent
        assert_eq!(s.ports.len(), if access == "hotplug" { 7 } else { 4 }, "{access}");
        assert_eq!(s.device("POWER:AC").unwrap().name_key.as_deref(), Some("mains"), "pas de chargeur");
        assert_eq!((s.power.laptop, s.power.has_battery), (Some(false), false));
    }
}

/// Une clé piégée peut prendre le nom et les numéros d'un composant de la carte mère : dès qu'elle sait taper, elle se voit, et
/// l'utilisateur est prévenu
#[test]
fn faux_composant_qui_sait_taper() {
    for (class, seen_by_kernel) in [(("03", "01", "01"), false), (("03", "00", "00"), true)] {
        let pc = tower("hotplug");
        let mut e = Engine::open(pc.0.join("reglages"));
        e.apply(pc.collect());
        let fake = pc.usb(&format!("{AMD}/usb1"), "1-7", ("0b05", "19af"), 12, "product=AURA LED Controller\nserial=PIEGE");
        let i = pc.interface(&fake, 0, class, "usbhid");
        if seen_by_kernel {
            pc.input(&i, 9, "AURA LED Controller", LETTERS, "0");
        }
        let s = pc.collect();
        assert_eq!(s.devices.iter().filter(|d| d.name == "AURA LED Controller").count(), 1, "le faux, pas le vrai");
        assert_eq!(s.keyboards.len(), if seen_by_kernel { 2 } else { 1 });
        e.apply(s);
        assert_eq!(e.alerts.iter().any(|a| a.kind == "keyboard"), seen_by_kernel, "prévenu dès que le noyau y voit un clavier");
    }
}

/// De même pour un disque ou une carte réseau
#[test]
fn faux_composant_disque_ou_reseau() {
    let pc = tower("hotplug");
    let key = pc.usb(&format!("{AMD}/usb1"), "1-7", ("0b05", "19af"), 480, "product=AURA LED Controller\nserial=PIEGE");
    let disk = format!("{}/host7/target7:0:0/7:0:0:0/block/sdc", pc.interface(&key, 0, ("08", "06", "50"), "usb-storage"));
    pc.attrs(&disk, "size=2048\nremovable=1\ndev=8:32").link("sys/block/sdc", &disk);
    // Module Bluetooth en apparence, avec une carte réseau (RNDIS) en plus
    let radio = pc.usb(&format!("{AMD}/usb1"), "1-1", ("0489", "e0e2"), 480, "product=Wireless_Device\nserial=PIEGE");
    pc.interface(&radio, 0, ("e0", "01", "01"), "btusb");
    let i = pc.interface(&radio, 1, ("e0", "01", "03"), "rndis_host");
    pc.attrs(&format!("{i}/net/usb0"), "carrier=1\nifindex=9").file(&format!("{i}/net/usb0/uevent"), "INTERFACE=usb0\n").link(&format!("{i}/net/usb0/device"), &i).link("sys/class/net/usb0", &format!("{i}/net/usb0"));
    let s = pc.full();
    let (disk, net) = (find(&s, "AURA LED Controller"), find(&s, "Wireless_Device"));
    assert_eq!((disk.category.as_str(), disk.port_ref.is_some()), ("storage", true));
    assert_eq!((net.category.as_str(), net.connection.as_str(), net.port_ref.is_some()), ("network", "usb-tether", true));
}

/// Tout-en-un : la webcam et le Bluetooth de l'écran ne sont pas branchés ; sur une tour, la même webcam l'est
#[test]
fn webcam_d_un_tout_en_un() {
    for (chassis, seen) in [("13", false), ("3", true)] {
        let pc = Pc::new();
        pc.attrs("sys/class/dmi/id", &format!("chassis_type={chassis}")).root_hub(1, AMD, 480, &[(1, "unknown"), (2, "unknown")]);
        let cam = pc.usb(&format!("{AMD}/usb1"), "1-1", ("0c45", "6366"), 480, "product=HD Webcam");
        pc.interface(&cam, 0, ("0e", "01", "00"), "uvcvideo");
        let s = pc.full();
        assert_eq!(s.devices.iter().any(|d| d.name == "HD Webcam"), seen);
        assert_eq!(s.power.laptop, Some(false));
    }
}

#[test]
fn identifiants_stables() {
    let pc = laptop();
    let base = format!("{PCH}/usb1");
    pc.usb(&base, "1-1", ("0951", "1666"), 480, "product=Jumelle\nserial=001122\ndevnum=8");
    pc.usb(&base, "1-2", ("0951", "1666"), 480, "product=Jumelle\nserial=001122\ndevnum=9");
    pc.usb(&base, "1-3", ("046d", "c077"), 2, "product=Souris\nserial=0&1\ndevnum=10");
    let mut c = Collector::at(&pc.0);
    let ids = |s: &Snapshot| {
        let mut v: Vec<String> = s.devices.iter().map(|d| d.id.clone()).collect();
        v.sort();
        v
    };
    let first = ids(&c.collect());
    assert_eq!(first, [r"USB\VID_046D&PID_C077\0&0000:00:14.0h3", r"USB\VID_0951&PID_1666\0&0000:00:14.0h2", r"USB\VID_0951&PID_1666\001122"]);
    // La première débranchée, la seconde garde son identifiant : elle n'a pas bougé
    fs::remove_file(pc.0.join("sys/bus/usb/devices/1-1")).unwrap();
    fs::remove_dir_all(pc.0.join(&base).join("1-1")).unwrap();
    assert_eq!(ids(&c.collect()), first[..2]);
}

#[test]
fn station_thunderbolt() {
    let pc = laptop();
    let ext = "sys/devices/pci0000:00/0000:00:07.0/0000:2d:00.0";
    pc.attrs(ext, "removable=removable").root_hub(5, ext, 480, &[(1, "unknown"), (2, "unknown")]);
    let key = pc.usb(&format!("{ext}/usb5"), "5-1", ("046d", "c31c"), 12, "product=USB Keyboard");
    let i = pc.interface(&key, 0, ("03", "01", "01"), "usbhid");
    pc.input(&i, 7, "Logitech USB Keyboard", LETTERS, "0");
    pc.attrs("sys/devices/tb/0-1", "vendor_name=CalDigit, Inc.\ndevice_name=TS3 Plus").link("sys/bus/thunderbolt/devices/0-1", "sys/devices/tb/0-1").attrs("sys/devices/tb/0-0", "device_name=T14").link("sys/bus/thunderbolt/devices/0-0", "sys/devices/tb/0-0");
    let s = pc.full();
    assert_eq!(s.ports.len(), 3, "les prises de la station ne sont pas celles du PC");
    let (dock, k) = (find(&s, "TS3 Plus"), find(&s, "USB Keyboard"));
    assert_eq!((dock.category.as_str(), dock.connection.as_str(), dock.vendor.as_deref()), ("dock", "thunderbolt", Some("CalDigit, Inc.")));
    assert_eq!((k.dock.as_deref(), k.port_ref.as_deref(), k.powered_by_hub), (Some(dock.id.as_str()), None, true));
}

#[test]
fn telephone_appareil_bloque_et_textes_pieges() {
    let pc = laptop();
    let base = format!("{PCH}/usb1");
    let phone = pc.usb(&base, "1-1", ("18d1", "4ee1"), 480, "product=Pixel 8\nserial=ABC");
    let i = pc.interface(&phone, 0, ("06", "01", "01"), "");
    pc.attrs(&i, "interface=MTP");
    pc.usb(&base, "1-2", ("1234", "5678"), 12, "product=Clé\u{1b}[2J\u{7} <img src=x>\\..\\\nauthorized=0\nserial=\\\\x\\y");
    let s = pc.full();
    assert_eq!(find(&s, "Pixel 8").category, "phone");
    let bad = find(&s, "Clé [2J <img src=x>\\..\\");
    assert_eq!((bad.status.as_str(), bad.info_str("state")), ("error", Some("blocked")));
    assert_eq!(bad.id.matches('\\').count(), 2, "un numéro de série ne peut pas ajouter de niveau : {}", bad.id);
}

/// Écrit dans le dossier $FAUX_PC un faux portable complet : station et ses appareils, écran, chargeur, clé USB. Avec $TOUR, un
/// PC fixe : ses composants internes, deux écrans, le réseau par câble
#[test]
#[ignore]
fn ecrire_un_faux_pc() {
    let to = std::env::var("FAUX_PC").expect("dossier où écrire");
    let write = |pc: &Pc| assert!(std::process::Command::new("cp").args(["-a", &format!("{}/.", pc.0.display()), &to]).status().unwrap().success());
    if std::env::var("TOUR").is_ok() {
        let pc = tower("hotplug");
        let (card, lan) = ("sys/devices/pci0000:00/0000:00:01.1/0000:01:00.0", "sys/devices/pci0000:00/0000:00:02.2/0000:0c:00.0");
        pc.screen(card, 1, "DP-1", "DELL S2721DGF").screen(card, 1, "HDMI-A-1", "LG ULTRAGEAR");
        let net = format!("{lan}/net/enp12s0");
        pc.attrs(&net, "carrier=1\noperstate=up\nspeed=1000\nifindex=2\naddress=e8:9c:25:11:22:33").file(&format!("{net}/uevent"), "INTERFACE=enp12s0\n").link(&format!("{net}/device"), lan).link("sys/class/net/enp12s0", &net);
        return write(&pc);
    }
    let pc = laptop();
    with_dock(&pc);
    with_charger(&pc, 1);
    pc.file("sys/devices/acpi/BAT0/uevent", fs::read_to_string(pc.0.join("sys/devices/acpi/BAT0/uevent")).unwrap().replace("Discharging", "Charging").replace("POWER_NOW=8900000", "POWER_NOW=31200000"));
    let key = pc.usb(&format!("{PCH}/usb1"), "1-1", ("0781", "5588"), 480, "product=Extreme\nmanufacturer=SanDisk\nserial=4C530001\nbMaxPower=500mA\nbmAttributes=80");
    pc.file(&format!("{key}/bos_descriptors"), [5u8, 0x0F, 22, 0, 2, 7, 0x10, 2, 6, 0, 0, 0, 10, 0x10, 3, 0, 0x0E, 0, 1, 10, 0, 0]);
    let i = pc.interface(&key, 0, ("08", "06", "50"), "usb-storage");
    let disk = format!("{i}/host6/target6:0:0/6:0:0:0/block/sdb");
    pc.attrs(&disk, "size=125031680\nremovable=1\ndev=8:16").attrs(&format!("{disk}/device"), "vendor=SanDisk \nmodel=Extreme         ").link("sys/block/sdb", &disk);
    write(&pc);
}

/// Un PC virtuel ou un conteneur n'a presque rien dans /sys
#[test]
fn arborescence_vide_ou_abimee() {
    let pc = Pc::new();
    let s = pc.full();
    assert!(s.ports.is_empty() && s.power.on_ac);
    pc.file("sys/bus/usb/devices/1-1", "pas un dossier").file("sys/class/typec/port0", "").file("sys/class/drm/card0-DP-1/status", "connected\n").file("sys/class/power_supply/BAT0/type", "Battery\n").file("sys/class/net/eth0/carrier", "1\n");
    pc.full();
}

/// Le vrai PC sur lequel tournent ces essais
#[test]
fn collecte_reelle() {
    let mut c = Collector::new();
    let t = std::time::Instant::now();
    let s = c.collect();
    eprintln!("collecte réelle : {:?}, {} appareils, {} prises", t.elapsed(), s.devices.len(), s.ports.len());
    assert!(!s.computer.name.is_empty() && !s.computer.os.is_empty());
    for d in &s.devices {
        assert!(d.port_ref.as_deref().is_none_or(|p| s.port(p).is_some()));
    }
    let a = rustports_core::collect::system::net_samples();
    let b = rustports_core::collect::system::net_samples();
    assert!(a.iter().zip(&b).all(|(a, b)| a.id == b.id && b.rx >= a.rx));
    let r = rustports_core::collect::eject(r"USB\9-9\VID_0000&PID_0000\RIEN");
    assert_eq!((r.ok, r.code), (false, 13));
    assert!(!Path::new("/sys").join("rustports").exists());
}
