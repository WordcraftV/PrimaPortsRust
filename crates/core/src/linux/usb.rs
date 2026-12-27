//! Appareils et prises USB, tels que le noyau les décrit dans /sys/bus/usb.
//!
//! Un appareil s'appelle « 1-4.2 » : bus 1, prise 4 du PC, prise 2 du hub qui s'y trouve. Les prises du PC sont celles des
//! hubs racine (« usb1 ») ; une prise USB 3 en a deux, une par bus, que le noyau relie quand le fabricant du PC les décrit.
use super::sysfs::{self, clean, find, hex, link_name, natural, names, num, read, udev, Root};
use crate::names::{contains_any, is_gamepad_name, is_internal_part, vendor_name, Functions};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Ce que le fabricant du PC dit d'une prise (tables ACPI)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    /// Accessible à l'utilisateur
    Outside,
    /// Appareil soudé ou enfermé : webcam, Bluetooth, lecteur d'empreintes…
    Inside,
    #[default]
    Unknown,
}

/// Une voie USB du PC : une prise d'un hub racine
#[derive(Clone, Debug, Default)]
pub struct Lane {
    /// « usb1 »
    pub hub: String,
    /// Contrôleur qui la porte (« 0000:00:14.0 »)
    pub controller: String,
    pub port: u32,
    pub usb3: bool,
    pub access: Access,
    /// Jumelle USB 2 ou USB 3 de la même prise (« usb2-port1 »)
    pub peer: Option<String>,
    /// Prise USB‑C qui la porte (« port0 »)
    pub typec: Option<String>,
    /// Emplacement donné par le fabricant : deux voies au même endroit sont la même prise (0 : inconnu)
    pub location: u32,
    /// Contrôleur d'une station Thunderbolt : ses prises ne sont pas celles du PC
    pub external: bool,
    /// Appareil branché (« 1-4 »)
    pub device: Option<String>,
}
impl Lane {
    /// Nom que le noyau lui donne
    pub fn name(&self) -> String {
        format!("{}-port{}", self.hub, self.port)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Interface {
    pub class: u8,
    pub sub: u8,
    pub proto: u8,
    pub driver: Option<String>,
    pub label: Option<String>,
    pub dir: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub struct Usb {
    /// « 1-4.2 »
    pub name: String,
    pub dir: PathBuf,
    /// « 1-4 », ou « usb1 » pour ce qui est branché directement sur le PC
    pub parent: String,
    /// Numéro donné à chaque branchement
    pub number: i64,
    pub vid: u16,
    pub pid: u16,
    pub class: u8,
    pub speed: f64,
    /// Vitesse dont l'appareil est capable, quand il l'annonce
    pub capable: Option<f64>,
    /// Courant maximal demandé (mA), -1 s'il est inconnu
    pub max_ma: i64,
    pub self_powered: bool,
    pub authorized: bool,
    pub product: Option<String>,
    pub maker: Option<String>,
    pub serial: Option<String>,
    /// Soudé (faux) ou débranchable (vrai), selon son hub
    pub removable: Option<bool>,
    pub interfaces: Vec<Interface>,
}

impl Usb {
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
        self.interfaces.iter().any(|i| i.class == 0x08 || matches!(i.driver.as_deref(), Some("usb-storage" | "uas")))
    }
    /// Adaptateur Bluetooth
    pub fn is_bluetooth(&self) -> bool {
        self.interfaces.iter().any(|i| (i.class, i.sub, i.proto) == (0xE0, 1, 1))
    }
    /// Ce qu'il sait faire, d'après les fonctions qu'il déclare (0xFE : mise à jour de son micrologiciel)
    fn functions(&self) -> Functions {
        let only = |allowed: fn(&Interface) -> bool| !self.interfaces.is_empty() && self.interfaces.iter().all(allowed);
        // Même classe pour une carte réseau RNDIS (0xE0, 1, 3) : le protocole compte
        if self.is_bluetooth() && only(|i| matches!((i.class, i.sub, i.proto), (0xE0, 1, 1 | 4) | (0xFE, _, _))) {
            Functions::Bluetooth
        } else if self.interfaces.iter().any(|i| (i.class, i.proto) == (3, 1)) {
            Functions::Other // clavier
        } else if self.has(0x01) && only(|i| matches!(i.class, 0x01 | 0x03 | 0xFE)) {
            Functions::Sound
        } else if only(|i| matches!(i.class, 0x03 | 0xFE | 0xFF)) {
            Functions::Settings
        } else {
            Functions::Other
        }
    }
    pub fn vid4(&self) -> String {
        format!("{:04X}", self.vid)
    }
    pub fn vendor(&self) -> Option<String> {
        vendor_name(&self.vid4()).map(String::from).or_else(|| self.maker.clone().filter(|m| useful_maker(m)))
    }
    /// Pilotes en service, sans doublon
    pub fn drivers(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for d in self.interfaces.iter().filter_map(|i| i.driver.clone()) {
            if !out.contains(&d) {
                out.push(d);
            }
        }
        out
    }
}

/// Un fabricant qui ne se nomme pas (« Generic », « USB »…) n'apprend rien
fn useful_maker(m: &str) -> bool {
    let l = m.to_lowercase();
    l.chars().any(char::is_alphabetic) && !["generic", "usb", "unknown", "manufacturer", "vendor", "linux"].iter().any(|g| l == *g || l.starts_with(&format!("{g} ")))
}

/// « 1-4.2 » → (« 1 », [4, 2])
fn parse_name(name: &str) -> Option<(u32, Vec<u32>)> {
    let (bus, path) = name.split_once('-')?;
    let path: Option<Vec<u32>> = path.split('.').map(|p| p.parse().ok()).collect();
    Some((bus.parse().ok()?, path.filter(|p| p[0] > 0)?))
}

/// Tout ce qui est relié en USB, prises du PC comprises
#[derive(Clone, Debug, Default)]
pub struct Topology {
    pub lanes: Vec<Lane>,
    pub devices: Vec<Usb>,
    index: HashMap<String, usize>,
}

impl Topology {
    pub fn read(root: &Root) -> Topology {
        let mut t = Topology::default();
        for (name, dir) in root.list("sys/bus/usb/devices") {
            if name.starts_with("usb") {
                read_lanes(&name, &dir, &mut t.lanes);
            } else if parse_name(&name).is_some() {
                t.devices.push(read_device(root, name, dir));
            }
        }
        t.lanes.sort_by_key(|l| (natural(&l.controller), l.usb3, l.port));
        t.index = t.devices.iter().enumerate().map(|(i, d)| (d.name.clone(), i)).collect();
        t
    }

    pub fn device(&self, name: &str) -> Option<&Usb> {
        self.index.get(name).map(|&i| &self.devices[i])
    }
    /// Appareil USB qui porte ce périphérique (disque, carte réseau, clavier…), d'après son dossier
    pub fn owner(&self, dir: &Path) -> Option<&Usb> {
        dir.ancestors().find_map(|d| self.device(d.file_name()?.to_str()?).filter(|u| u.dir == d))
    }
    /// De l'appareil jusqu'à celui qui est branché sur le PC, en passant par les hubs
    pub fn chain<'a>(&'a self, d: &'a Usb) -> Vec<&'a Usb> {
        let mut out = vec![d];
        while let Some(p) = self.device(&out[out.len() - 1].parent) {
            out.push(p);
            if out.len() > 8 {
                break;
            }
        }
        out
    }
    /// Voie du PC sur laquelle l'appareil est branché, directement ou non
    pub fn lane(&self, d: &Usb) -> Option<usize> {
        let (bus, path) = parse_name(&d.name)?;
        let hub = format!("usb{bus}");
        self.lanes.iter().position(|l| l.hub == hub && l.port == path[0])
    }
    pub fn children<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Usb> {
        self.devices.iter().filter(move |d| d.parent == name)
    }

    /// Branché par l'utilisateur, et non monté dans le PC : un composant connu ne l'est jamais. Sinon, ce que dit le fabricant
    /// du PC ; à défaut, on devine. `one_piece` : portable ou PC tout-en-un, avec sa webcam et son Bluetooth
    pub fn is_external(&self, d: &Usb, one_piece: bool) -> bool {
        let Some(lane) = self.lane(d).map(|i| &self.lanes[i]) else { return false };
        let top = *self.chain(d).last().unwrap();
        match lane.access {
            _ if lane.external => true,
            _ if self.is_part(d) => false,
            Access::Outside => true,
            Access::Inside => false,
            Access::Unknown => top.removable != Some(false) && !looks_built_in(top, one_piece),
        }
    }
    /// Composant du PC relié en USB à l'intérieur du boîtier. Son : seulement sur la carte mère elle-même, car une station
    /// d'accueil a aussi une carte son sans nom. Un clavier caché derrière un autre rôle se trahit par ses touches.
    pub fn is_part(&self, d: &Usb) -> bool {
        let what = d.functions();
        is_internal_part(d.vid, d.pid, d.product.as_deref().unwrap_or(""), what) && (what != Functions::Sound || self.device(&d.parent).is_none()) && !inputs(d).iter().any(Input::can_type)
    }
}

/// Sans information du fabricant : ce qui est presque toujours monté dans le PC
fn looks_built_in(d: &Usb, one_piece: bool) -> bool {
    // Synaptics, Validity, Goodix, Elan, LighTuning, FPC, Focaltech : lecteurs d'empreintes
    const FINGERPRINT: [u16; 7] = [0x06CB, 0x138A, 0x27C6, 0x04F3, 0x1C7A, 0x10A5, 0x2808];
    if d.is_bluetooth() {
        return one_piece;
    }
    let name = d.product.as_deref().unwrap_or("");
    one_piece && (d.has(0x0E) || d.has(0x0B) || (d.has(0xFF) && FINGERPRINT.contains(&d.vid)) || contains_any(name, &["fingerprint", "touchscreen", "touch screen"]))
}

fn read_lanes(hub: &str, dir: &Path, out: &mut Vec<Lane>) {
    let (Some(bus), Some(controller)) = (hub.strip_prefix("usb"), dir.parent()) else { return };
    let usb3 = read(dir, "speed").and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0) >= 5000.0;
    let external = read(controller, "removable").as_deref() == Some("removable");
    let ports = dir.join(format!("{bus}-0:1.0"));
    let prefix = format!("{hub}-port");
    for name in names(&ports) {
        let Some(port) = name.strip_prefix(&prefix).and_then(|n| n.parse::<u32>().ok()) else { continue };
        let p = ports.join(&name);
        let attached = format!("{bus}-{port}");
        out.push(Lane {
            hub: hub.into(),
            controller: controller.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            port,
            usb3,
            access: match read(&p, "connect_type").as_deref() {
                Some("hotplug") => Access::Outside,
                Some("hardwired") => Access::Inside,
                // « not used », alors que quelque chose y est branché : le fabricant s'est trompé
                Some("not used") if !dir.join(&attached).exists() => Access::Inside,
                _ => Access::Unknown,
            },
            peer: link_name(&p, "peer"),
            typec: link_name(&p, "connector").filter(|c| c.starts_with("port")),
            location: hex(&p, "location").unwrap_or(0),
            external,
            device: dir.join(&attached).exists().then_some(attached),
        });
    }
}

fn read_device(root: &Root, name: String, dir: PathBuf) -> Usb {
    let parent = match (name.rsplit_once('.'), name.split_once('-')) {
        (Some((hub, _)), _) => hub.to_string(),
        (None, Some((bus, _))) => format!("usb{bus}"),
        _ => String::new(),
    };
    let byte = |file: &str| hex(&dir, file).unwrap_or(0) as u8;
    let mut interfaces: Vec<(u32, Interface)> = names(&dir)
        .into_iter()
        .filter(|n| n.strip_prefix(name.as_str()).is_some_and(|r| r.starts_with(':')))
        .map(|n| {
            let d = dir.join(&n);
            let b = |file: &str| hex(&d, file).unwrap_or(0) as u8;
            let i = Interface { class: b("bInterfaceClass"), sub: b("bInterfaceSubClass"), proto: b("bInterfaceProtocol"), driver: link_name(&d, "driver"), label: read(&d, "interface"), dir: d.clone() };
            (hex(&d, "bInterfaceNumber").unwrap_or(0), i)
        })
        .collect();
    interfaces.sort_by_key(|(n, _)| *n);
    let mut d = Usb {
        parent,
        number: num(&dir, "devnum").unwrap_or(0),
        vid: hex(&dir, "idVendor").unwrap_or(0) as u16,
        pid: hex(&dir, "idProduct").unwrap_or(0) as u16,
        class: byte("bDeviceClass"),
        speed: read(&dir, "speed").and_then(|s| s.parse().ok()).unwrap_or(0.0),
        capable: std::fs::read(dir.join("bos_descriptors")).ok().and_then(|b| capable_mbps(&b)),
        max_ma: read(&dir, "bMaxPower").and_then(|p| p.trim_end_matches("mA").parse().ok()).unwrap_or(-1),
        self_powered: byte("bmAttributes") & 0x40 != 0,
        authorized: num(&dir, "authorized") != Some(0),
        product: read(&dir, "product"),
        maker: read(&dir, "manufacturer"),
        serial: read(&dir, "serial"),
        removable: match read(&dir, "removable").as_deref() {
            Some("removable") => Some(true),
            Some("fixed") => Some(false),
            _ => None,
        },
        interfaces: interfaces.into_iter().map(|(_, i)| i).collect(),
        name,
        dir,
    };
    // Appareil qui ne dit pas son nom : celui que connaît la base de matériel d'udev
    if d.product.is_none() || d.maker.is_none() {
        let known = read(&d.dir, "dev").map(|dev| udev(root, &format!("c{dev}"))).unwrap_or_default();
        d.product = d.product.or_else(|| find(&known, "ID_MODEL_FROM_DATABASE").map(String::from));
        d.maker = d.maker.or_else(|| find(&known, "ID_VENDOR_FROM_DATABASE").map(String::from));
    }
    d
}

/// Vitesse maximale annoncée par un appareil USB 3 (descripteurs « BOS »), même branché sur une prise USB 2
fn capable_mbps(bos: &[u8]) -> Option<f64> {
    let (mut best, mut i) = (None, *bos.first()? as usize);
    while let Some(&[len, kind, cap, ..]) = bos.get(i..) {
        if len < 3 {
            break;
        }
        let speeds = bos.get(i + 4..i + 6).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
        match (kind, cap) {
            (0x10, 0x0A) => return Some(10_000.0),                        // SuperSpeedPlus
            (0x10, 0x03) if speeds & 0x08 != 0 => best = Some(5000.0), // SuperSpeed : bit « 5 Gbit/s »
            _ => {}
        }
        i += len as usize;
    }
    best
}

// ------------------------------------------------------------------ ce que l'appareil sait faire
/// Ce qu'un appareil d'entrée peut envoyer (touches, mouvements)
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub name: String,
    keys: Vec<u64>,
    rel: u64,
    abs: u64,
}
impl Input {
    fn key(&self, code: usize) -> bool {
        self.keys.get(code / 64).is_some_and(|w| w >> (code % 64) & 1 == 1)
    }
    /// Peut taper du texte : presque toutes les lettres et la touche Entrée. Une télécommande ou les touches de volume d'un
    /// casque ne comptent pas.
    pub fn can_type(&self) -> bool {
        let letters = (16..=25).chain(30..=38).chain(44..=50).filter(|&k| self.key(k)).count();
        letters >= 20 && self.key(28)
    }
    /// Déplace le pointeur : souris, pavé tactile, tablette graphique
    pub fn points(&self) -> bool {
        (self.key(272) && self.rel & 3 == 3) || ((self.key(325) || self.key(320)) && self.abs & 3 == 3)
    }
    pub fn plays(&self) -> bool {
        (self.key(304) || self.key(288)) && self.abs & 3 == 3
    }
}

/// Masque de bits écrit par le noyau : mots de 64 bits, le plus significatif d'abord
fn bits(text: &str) -> Vec<u64> {
    text.split_whitespace().rev().map(|w| u64::from_str_radix(w, 16).unwrap_or(0)).collect()
}

/// Entrées (clavier, souris…) d'un appareil, dans l'ordre de ses interfaces
pub fn inputs(d: &Usb) -> Vec<Input> {
    let mut out = Vec::new();
    for i in &d.interfaces {
        collect_inputs(&i.dir, 3, &mut out);
    }
    out
}
fn collect_inputs(dir: &Path, depth: u32, out: &mut Vec<Input>) {
    let mut entries = names(dir);
    entries.sort_by_key(|n| natural(n));
    for n in entries {
        let sub = dir.join(&n);
        if n == "input" {
            let mut nodes: Vec<String> = names(&sub).into_iter().filter(|n| n.starts_with("input")).collect();
            nodes.sort_by_key(|n| natural(n));
            for node in nodes {
                let d = sub.join(node);
                let mask = |file: &str| sysfs::read(&d.join("capabilities"), file).map(|t| bits(&t)).unwrap_or_default();
                out.push(Input { name: read(&d, "name").unwrap_or_default(), keys: mask("key"), rel: mask("rel").first().copied().unwrap_or(0), abs: mask("abs").first().copied().unwrap_or(0) });
            }
        } else if depth > 0 && n.len() >= 19 && n.as_bytes().get(4) == Some(&b':') && n.contains('.') {
            // Appareil HID (« 0003:046D:C52B.0004 ») ; un récepteur sans fil en porte d'autres, un par souris ou clavier
            collect_inputs(&sub, depth - 1, out);
        }
    }
}

/// Famille de l'appareil, dans le même ordre que sous Windows
pub fn category(d: &Usb, inputs: &[Input]) -> &'static str {
    let name = d.product.as_deref().unwrap_or("");
    if is_phone(d) {
        return "phone";
    }
    if d.has(0x0E) || d.has(0x06) {
        return "camera";
    }
    let types = inputs.iter().any(Input::can_type);
    // Une manette a souvent un pavé tactile et une prise casque : elle reste une manette
    if !types && (inputs.iter().any(Input::plays) || is_gamepad_name(name) || d.drivers().iter().any(|x| x == "xpad")) {
        return "gamepad";
    }
    if let Some(first) = inputs.iter().find(|i| i.can_type() || i.points()) {
        return if first.can_type() { "keyboard" } else { "mouse" };
    }
    if d.has(0x01) {
        "audio"
    } else if d.is_bluetooth() {
        "network"
    } else if d.has(0x07) {
        "printer"
    } else {
        "usb"
    }
}

pub fn is_phone(d: &Usb) -> bool {
    const MAKERS: [u16; 17] =
        [0x04E8, 0x18D1, 0x2717, 0x22D9, 0x2A70, 0x12D1, 0x339B, 0x0FCE, 0x22B8, 0x1004, 0x0BB4, 0x2A45, 0x2D95, 0x0421, 0x2E04, 0x2AE5, 0x0E8D];
    let shares_files = d.interfaces.iter().any(|i| i.label.as_deref().is_some_and(|l| clean(l).eq_ignore_ascii_case("mtp")) || (i.class, i.sub, i.proto) == (0xFF, 0x42, 1));
    let apple = d.vid == 0x05AC && (0x1290..=0x12AF).contains(&d.pid);
    apple || shares_files || (MAKERS.contains(&d.vid) && d.has(0x06))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_du_noyau() {
        assert_eq!(parse_name("1-4.2"), Some((1, vec![4, 2])));
        assert_eq!(parse_name("12-1"), Some((12, vec![1])));
        for bad in ["usb1", "1-0:1.0", "1-4:1.0", "1-0", "", "-", "1-"] {
            assert_eq!(parse_name(bad), None, "{bad}");
        }
    }

    #[test]
    fn vitesse_annoncee_par_l_appareil() {
        let header = |n: u8| vec![5, 0x0F, 0, 0, n];
        let usb2 = [7u8, 0x10, 2, 6, 0, 0, 0];
        let ss = [10u8, 0x10, 3, 0, 0x0E, 0, 1, 10, 0, 0];
        let ssp = [20u8, 0x10, 0x0A, 0, 1, 0, 0, 0, 0, 0x11, 0, 0, 0x30, 0, 0x0A, 0, 0xB0, 0, 0x0A, 0];
        assert_eq!(capable_mbps(&[header(1), usb2.to_vec()].concat()), None, "USB 2 seulement");
        assert_eq!(capable_mbps(&[header(2), usb2.to_vec(), ss.to_vec()].concat()), Some(5000.0));
        assert_eq!(capable_mbps(&[header(3), usb2.to_vec(), ss.to_vec(), ssp.to_vec()].concat()), Some(10_000.0));
        // Descripteurs abîmés ou piégés : rien, et surtout pas de boucle sans fin
        for bad in [vec![], vec![0], vec![5, 15], [header(1), vec![0, 0, 0, 0]].concat(), [header(1), vec![255, 0x10, 3]].concat()] {
            assert_eq!(capable_mbps(&bad), None);
        }
    }

    #[test]
    fn qui_peut_taper() {
        let i = |key: &str, rel: &str, abs: &str| Input { name: String::new(), keys: bits(key), rel: bits(rel).first().copied().unwrap_or(0), abs: bits(abs).first().copied().unwrap_or(0) };
        let keyboard = i("1000000000007 ff9f207ac14057ff febeffdfffefffff fffffffffffffffe", "", "");
        let mouse = i("ffff0000 0 0 0 0", "1943", "");
        let volume = i("3f000003ff 0 0 483ffff17aff32d bfd4444600000000 1 130ff38b17d000 677bfad9415fed 19ed68000004400 10000002", "", "");
        assert!(keyboard.can_type() && !keyboard.points());
        assert!(mouse.points() && !mouse.can_type());
        assert!(!volume.can_type(), "touches multimédia seulement");
        assert!(i("7fdb000000000000 0 0 0 0", "", "3003f").plays(), "manette Xbox");
    }
}
