//! Appareils USB d'un Mac, et les voies par lesquelles ils y sont reliés.
//!
//! Chaque contrôleur a des voies (« usb-drd0-port-hs » pour l'USB 2, « …-ss » pour l'USB 3) ; un appareil est sous une voie, ou sous
//! une prise d'un hub qui s'y trouve. Sur un Mac à puce Apple, chaque prise USB‑C a son propre contrôleur.
use super::registry::{Node, Registry};
use crate::names::{contains_any, is_gamepad_name, vendor_name};

pub const DEVICE: &str = "IOUSBHostDevice";
pub const INTERFACE: &str = "IOUSBHostInterface";
pub const PORT: &str = "AppleUSBHostPort";
pub const HID: &str = "IOHIDDevice";

/// Ce que le fabricant dit de la prise (« UsbConnector », valeurs de la norme ACPI)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Connector {
    A,
    C,
    /// Soudé, ou dans le boîtier
    Inside,
    #[default]
    Unknown,
}

/// Une voie USB du Mac
#[derive(Clone, Debug, Default)]
pub struct Lane {
    pub id: u64,
    pub name: String,
    pub controller: u64,
    pub controller_name: String,
    pub location: u32,
    pub usb3: bool,
    pub connector: Connector,
    /// Prise physique qui la porte (« Port-USB-C@2 »), quand macOS la nomme
    pub socket: Option<String>,
    /// Numéro que le Mac donne à cette prise
    pub number: Option<i64>,
    /// L'autre voie de la même prise
    pub companion: Option<String>,
    /// Contrôleur d'une station Thunderbolt, et non du Mac
    pub external: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Interface {
    pub number: i64,
    pub class: u8,
    pub sub: u8,
    pub proto: u8,
    pub label: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Usb {
    pub id: u64,
    /// Hub sur lequel il est branché
    pub parent: Option<u64>,
    pub lane: Option<u64>,
    pub location: u32,
    pub vid: u16,
    pub pid: u16,
    pub class: u8,
    /// Version de la norme annoncée (0x0210 : « 2.1 »)
    pub version: u16,
    pub speed: f64,
    /// Courant maximal demandé (mA), quand macOS le dit
    pub max_ma: Option<i64>,
    pub product: Option<String>,
    pub maker: Option<String>,
    pub serial: Option<String>,
    /// Monté dans le Mac, selon Apple
    pub built_in: bool,
    /// Impossible à débrancher, selon le hub qui le porte : aussi vrai de la carte réseau d'une station d'accueil
    pub fixed: bool,
    pub interfaces: Vec<Interface>,
    /// Ce qu'il sait envoyer, selon la norme HID : (page, usage)
    pub inputs: Vec<(i64, i64)>,
}

impl Usb {
    /// Sortie du hub qui le porte : son emplacement ajoute un chiffre à chaque hub traversé (0x02110000 : bus 02, sorties 1 puis 1)
    pub fn outlet(&self) -> u32 {
        (0..6).map(|i| self.location >> (4 * i) & 0xF).find(|n| *n != 0).unwrap_or(0)
    }
    pub fn is_hub(&self) -> bool {
        self.class == 0x09
    }
    /// Appareil « Billboard » : une station ou un écran USB‑C y annonce sa sortie vidéo
    pub fn is_billboard(&self) -> bool {
        self.class == 0x11 || (!self.interfaces.is_empty() && self.interfaces.iter().all(|i| i.class == 0x11))
    }
    pub fn has(&self, class: u8) -> bool {
        self.class == class || self.interfaces.iter().any(|i| i.class == class)
    }
    pub fn is_storage(&self) -> bool {
        self.interfaces.iter().any(|i| i.class == 0x08)
    }
    pub fn vid4(&self) -> String {
        format!("{:04X}", self.vid)
    }
    pub fn vendor(&self) -> Option<String> {
        vendor_name(&self.vid4()).map(String::from).or_else(|| self.maker.clone().filter(|m| useful_maker(m)))
    }
    /// Vitesse dont il est capable. Un disque USB 3 branché en USB 2 annonce la norme « 2.1 » ; un vrai disque USB 2, la « 2.0 ».
    /// D'autres appareils disent aussi « 2.1 » sans être USB 3 : on ne parle que des disques.
    pub fn capable(&self) -> Option<f64> {
        (self.is_storage() && self.version == 0x0210 && self.speed <= 480.0).then_some(5000.0)
    }
    /// Peut taper au clavier
    pub fn can_type(&self) -> bool {
        self.inputs.contains(&(1, 6))
    }
    pub fn is_phone(&self) -> bool {
        self.vid == 0x05AC && (0x1290..=0x12AF).contains(&self.pid) || self.interfaces.iter().any(|i| i.label.as_deref().is_some_and(|l| l.eq_ignore_ascii_case("mtp")) || (i.class, i.sub, i.proto) == (0xFF, 0x42, 1))
    }
    /// Famille de l'appareil, dans le même ordre que sous Windows et Linux
    pub fn category(&self) -> &'static str {
        let sends = |usage: i64| self.inputs.contains(&(1, usage));
        if self.is_phone() {
            "phone"
        } else if self.has(0x0E) || self.has(0x06) {
            "camera"
        } else if !self.can_type() && (sends(4) || sends(5) || is_gamepad_name(self.product.as_deref().unwrap_or(""))) {
            "gamepad"
        } else if self.can_type() && !self.is_mouse_first() {
            "keyboard"
        } else if sends(2) || self.inputs.iter().any(|(page, _)| *page == 0x0D) {
            "mouse"
        } else if self.has(0x01) {
            "audio"
        } else if self.interfaces.iter().any(|i| (i.class, i.sub, i.proto) == (0xE0, 1, 1)) {
            "network"
        } else if self.has(0x07) {
            "printer"
        } else {
            "usb"
        }
    }
    /// Beaucoup de souris savent aussi taper (touches programmables) : la première fonction dit ce qu'est l'appareil
    fn is_mouse_first(&self) -> bool {
        self.inputs.iter().find(|i| matches!(i, (1, 2) | (1, 6))) == Some(&(1, 2))
    }
}

/// Un fabricant qui ne se nomme pas (« Generic », « USB »…) n'apprend rien
fn useful_maker(m: &str) -> bool {
    let l = m.to_lowercase();
    l.chars().any(char::is_alphabetic) && !["generic", "usb", "unknown", "manufacturer", "vendor"].iter().any(|g| l == *g || l.starts_with(&format!("{g} ")))
}

/// Tout ce qui est relié en USB
#[derive(Clone, Debug, Default)]
pub struct Topology {
    pub lanes: Vec<Lane>,
    pub devices: Vec<Usb>,
}

impl Topology {
    pub fn read(r: &Registry) -> Topology {
        let mut t = Topology { lanes: r.all(PORT).filter_map(|n| lane(r, n)).collect(), devices: Vec::new() };
        t.lanes.sort_by_key(|l| (l.location, l.usb3));
        let is_device = |id: u64| r.all(DEVICE).any(|d| d.id == id);
        for n in r.all(DEVICE) {
            let above = r.above(n);
            let mut d = device(n);
            d.parent = above.iter().copied().find(|&id| is_device(id));
            d.lane = above.iter().copied().find(|id| t.lanes.iter().any(|l| l.id == *id));
            t.devices.push(d);
        }
        for n in r.all(INTERFACE) {
            if let Some(d) = r.owner(n, &is_device).and_then(|id| t.devices.iter_mut().find(|d| d.id == id)) {
                let byte = |k: &str| n.props.int(k).unwrap_or(0) as u8;
                d.interfaces.push(Interface {
                    number: n.props.int("bInterfaceNumber").unwrap_or(0),
                    class: byte("bInterfaceClass"),
                    sub: byte("bInterfaceSubClass"),
                    proto: byte("bInterfaceProtocol"),
                    label: n.props.first(&["kUSBString", "USB Interface Name"]),
                });
            }
        }
        // Clavier, souris, manette : macOS les décrit par leurs usages, une description par fonction de l'appareil
        let function = |n: &Node| r.owner(n, &|id| r.all(INTERFACE).any(|i| i.id == id)).and_then(|id| r.all(INTERFACE).find(|i| i.id == id)?.props.int("bInterfaceNumber"));
        let mut inputs: Vec<&Node> = r.all(HID).collect();
        inputs.sort_by_key(|n| function(n));
        for n in inputs {
            if let Some(d) = r.owner(n, &is_device).and_then(|id| t.devices.iter_mut().find(|d| d.id == id)) {
                d.inputs.extend(usages(n));
            }
        }
        t.devices.iter_mut().for_each(|d| d.interfaces.sort_by_key(|i| i.number));
        t.devices.sort_by_key(|d| d.location);
        t
    }

    pub fn device(&self, id: u64) -> Option<&Usb> {
        self.devices.iter().find(|d| d.id == id)
    }
    pub fn lane(&self, d: &Usb) -> Option<&Lane> {
        self.lanes.iter().find(|l| Some(l.id) == d.lane)
    }
    pub fn children(&self, id: u64) -> impl Iterator<Item = &Usb> {
        self.devices.iter().filter(move |d| d.parent == Some(id))
    }
    /// De l'appareil jusqu'à celui qui est branché sur le Mac, en passant par les hubs
    pub fn chain<'a>(&'a self, d: &'a Usb) -> Vec<&'a Usb> {
        let mut out = vec![d];
        while let Some(p) = out[out.len() - 1].parent.and_then(|id| self.device(id)) {
            out.push(p);
            if out.len() > 8 {
                break;
            }
        }
        out
    }
    /// Hub monté dans le Mac, qui dessert plusieurs de ses prises
    pub fn is_inner_hub(&self, d: &Usb) -> bool {
        d.is_hub() && !self.is_external(d)
    }
    /// Branché par l'utilisateur, et non monté dans le Mac
    pub fn is_external(&self, d: &Usb) -> bool {
        let Some(lane) = self.lane(d) else { return false };
        // Clavier, webcam et capteurs des Mac à puce T2 sont reliés par un contrôleur USB qui n'existe pas vraiment
        if lane.external || lane.controller_name.contains("VHCI") {
            return lane.external;
        }
        // Du Mac vers l'appareil : ce qui est branché sur un hub du dehors est dehors ; sur un hub du dedans, ce qui se débranche
        let chain = self.chain(d);
        chain.iter().rev().fold(None, |hub: Option<bool>, x| Some(!x.built_in && (hub == Some(true) || !x.fixed && (hub.is_some() || lane.connector != Connector::Inside)))).unwrap_or(false)
    }
    /// Appareil USB qui porte cet élément (disque, carte réseau…)
    pub fn owner(&self, r: &Registry, n: &Node) -> Option<&Usb> {
        self.device(r.owner(n, &|id| self.device(id).is_some())?)
    }
}

pub fn usages(n: &Node) -> Vec<(i64, i64)> {
    let first = n.props.int("PrimaryUsagePage").zip(n.props.int("PrimaryUsage"));
    let rest = n.props.list("DeviceUsagePairs").iter().filter_map(|p| p.dict()).filter_map(|p| p.int("DeviceUsagePage").zip(p.int("DeviceUsage")));
    first.into_iter().chain(rest).collect()
}

/// L'autre voie de la même prise : USB 3 pour une voie USB 2, et l'inverse
pub const COMPANION: [&str; 3] = ["UsbProtocolCompanion", "UsbProtocolCompanion (3.x)", "UsbProtocolCompanion (2.0)"];

/// Voie d'un contrôleur ; rien pour la prise d'un hub branché
fn lane(r: &Registry, n: &Node) -> Option<Lane> {
    let above = r.above(n);
    let class = |id: &u64| r.steps.get(id).map_or("", |s| s.class.as_str());
    if above.iter().any(|id| class(id) == DEVICE) {
        return None;
    }
    let controller = *above.first()?;
    let step = r.steps.get(&controller)?;
    // Une station Thunderbolt a son propre contrôleur, au bout du câble
    let external = n.props.yes("IOPCITunnelled") || above.iter().any(|id| class(id).starts_with("IOThunderboltPort"));
    let socket = n.props.text("UsbIOPort").and_then(|path| path.rsplit('/').next().map(String::from)).filter(|s| s.starts_with("Port-"));
    Some(Lane {
        id: n.id,
        name: n.name.clone(),
        controller,
        controller_name: format!("{} {}", step.class, step.name),
        location: n.props.int("locationID").unwrap_or(0) as u32,
        usb3: n.class.contains("USB30") || n.class.contains("USB31") || contains_any(&n.name, &["-ss", "ssp"]),
        connector: match n.props.int("UsbConnector").or_else(|| n.props.int("usb-port-type")) {
            Some(0 | 3) => Connector::A,
            Some(8..=10) => Connector::C,
            Some(255) => Connector::Inside,
            _ if n.class.contains("TypeC") => Connector::C,
            _ => Connector::Unknown,
        },
        number: n.props.int("port-number"),
        companion: n.props.first(&COMPANION),
        socket,
        external,
    })
}

fn device(n: &Node) -> Usb {
    let p = &n.props;
    let num = |k: &str| p.int(k).unwrap_or(0);
    // « UsbLinkSpeed » en bits par seconde ; à défaut, le code de vitesse de la norme
    let speed = match p.int("UsbLinkSpeed") {
        Some(bps) if bps > 0 => bps as f64 / 1e6,
        _ => match p.int("USBSpeed") {
            Some(1) => 12.0,
            Some(2) => 1.5,
            Some(3) => 480.0,
            Some(4) => 5000.0,
            Some(5) => 10_000.0,
            Some(6) => 20_000.0,
            _ => match p.int("Device Speed") {
                Some(0) => 1.5,
                Some(1) => 12.0,
                Some(2) => 480.0,
                Some(3) => 5000.0,
                Some(4) => 10_000.0,
                _ => 0.0,
            },
        },
    };
    Usb {
        id: n.id,
        location: num("locationID") as u32,
        vid: num("idVendor") as u16,
        pid: num("idProduct") as u16,
        class: num("bDeviceClass") as u8,
        version: num("bcdUSB") as u16,
        speed,
        max_ma: p.int("UsbPowerSinkAllocation").or_else(|| p.int("Requested Power").map(|n| n * 2)).filter(|ma| (0..=5000).contains(ma)),
        product: p.first(&["USB Product Name", "kUSBProductString"]),
        maker: p.first(&["USB Vendor Name", "kUSBVendorString"]),
        serial: p.first(&["USB Serial Number", "kUSBSerialNumberString"]),
        built_in: p.yes("Built-In"),
        fixed: p.yes("non-removable"),
        ..Default::default()
    }
}
