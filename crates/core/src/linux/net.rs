//! Connexions réseau (/sys/class/net), débit en direct et Wi‑Fi (demandé au noyau, sans service ni autorisation).
use super::netlink::{ask, attr, find, request, u16_at, u32_at, Netlink};
use super::sysfs::{self, link_name, num, read, udev, Root};
use crate::live::{NetSample, Wifi};
use crate::names::fingerprint;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NetKind {
    Wired,
    Wifi,
    Cellular,
    Bluetooth,
}

#[derive(Clone, Debug)]
pub struct Adapter {
    pub id: String,
    /// Nom de l'interface (« enp0s31f6 »)
    pub name: String,
    pub description: String,
    pub mac: String,
    pub mbps: f64,
    pub kind: NetKind,
    /// Carte ou appareil USB qui la porte
    pub device: PathBuf,
    pub driver: String,
    pub wifi: Option<Wifi>,
}

const SIGNAL_EVERY: Duration = Duration::from_secs(10);
static WIFI_WANTED: AtomicBool = AtomicBool::new(true);
static SIGNALS: Mutex<Vec<(String, Instant, Option<u32>)>> = Mutex::new(Vec::new());

/// Sous Linux, le nom et le signal du Wi‑Fi ne dépendent d'aucune autorisation
pub fn allow_wifi_details(_: bool) {}
/// Fenêtre fermée, personne ne regarde ces détails : ils ne sont pas lus
pub fn want_wifi_details(on: bool) {
    WIFI_WANTED.store(on, Ordering::Relaxed);
}

/// Connexions actives portées par une vraie carte : ni pont, ni VPN, ni machine virtuelle
fn active(root: &Root) -> Vec<(String, PathBuf, NetKind)> {
    root.list("sys/class/net")
        .into_iter()
        .filter_map(|(name, dir)| {
            if !dir.join("device").exists() || num(&dir, "carrier") != Some(1) || read(&dir, "operstate").as_deref() == Some("dormant") {
                return None;
            }
            let uevent = std::fs::read_to_string(dir.join("uevent")).unwrap_or_default();
            let kind = match sysfs::pairs(&uevent).find(|(k, _)| *k == "DEVTYPE").map(|(_, v)| v) {
                Some("wlan") => NetKind::Wifi,
                Some("wwan") => NetKind::Cellular,
                Some("bluetooth") => NetKind::Bluetooth,
                _ if dir.join("wireless").exists() || dir.join("phy80211").exists() => NetKind::Wifi,
                _ => NetKind::Wired,
            };
            Some((name, dir, kind))
        })
        .collect()
}

/// Identifiant d'une connexion : une empreinte, car le nom de l'interface contient parfois l'adresse MAC (« enx0c37… »)
fn id_of(name: &str) -> String {
    format!("NET:{}", fingerprint(name))
}

pub fn adapters(root: &Root) -> Vec<Adapter> {
    let wlan = OnceWlan::default();
    active(root)
        .into_iter()
        .map(|(name, dir, kind)| {
            let index = num(&dir, "ifindex").unwrap_or(0) as u32;
            let known = udev(root, &format!("n{index}"));
            let device = std::fs::canonicalize(dir.join("device")).unwrap_or_default();
            // « Intel Corporation » + « Wi-Fi 6 AX201 », d'après la base de matériel d'udev
            let model = sysfs::find(&known, "ID_MODEL_FROM_DATABASE").map(bracketed);
            let maker = sysfs::find(&known, "ID_VENDOR_FROM_DATABASE").map(short_maker);
            let description = match (maker, model) {
                (Some(v), Some(m)) if !m.to_lowercase().starts_with(&v.to_lowercase()) => format!("{v} {m}"),
                (_, Some(m)) => m,
                (Some(v), None) => v,
                _ => String::new(),
            };
            let wifi = (kind == NetKind::Wifi && root.is_real() && WIFI_WANTED.load(Ordering::Relaxed)).then(|| wlan.connection(index)).flatten();
            Adapter {
                id: id_of(&name),
                description,
                mac: read(&dir, "address").unwrap_or_default().to_uppercase(),
                // Le Wi‑Fi et la 4G n'annoncent pas de vitesse ici : le Wi‑Fi la donne par sa liaison
                mbps: num(&dir, "speed").filter(|s| *s > 0).map(|s| s as f64).or(wifi.as_ref().map(|w| w.rx_mbps.max(w.tx_mbps).round())).unwrap_or(0.0),
                kind,
                driver: link_name(&device, "driver").unwrap_or_default(),
                device,
                name,
                wifi,
            }
        })
        .collect()
}

/// « RTL8111/8168/8411 PCI Express Gigabit Ethernet Controller » se passe de commentaire ; « Alder Lake-P PCH CNVi WiFi
/// [Wi-Fi 6E AX211] » gagne à n'en garder que le nom commercial
fn bracketed(model: &str) -> String {
    model.rsplit_once('[').and_then(|(_, r)| r.strip_suffix(']')).filter(|s| s.len() > 3).unwrap_or(model).to_string()
}
fn short_maker(maker: &str) -> String {
    let words: Vec<&str> = maker.split([' ', ',']).filter(|w| !w.is_empty()).take_while(|w| !["Corporation", "Corp.", "Co.", "Inc.", "Inc", "Ltd.", "Limited", "Semiconductor", "Technology", "Technologies"].contains(w)).collect();
    if words.is_empty() { maker.to_string() } else { words.join(" ") }
}

/// Compteurs de toutes les connexions actives, plus le signal Wi‑Fi (relu toutes les 10 s : il varie lentement)
pub fn net_samples() -> Vec<NetSample> {
    let root = Root::default();
    let wlan = OnceWlan::default();
    active(&root)
        .into_iter()
        .map(|(name, dir, kind)| {
            let id = id_of(&name);
            let count = |f: &str| num(&dir.join("statistics"), f).unwrap_or(0).max(0) as u64;
            let signal = (kind == NetKind::Wifi).then(|| {
                let mut cache = SIGNALS.lock().unwrap_or_else(|e| e.into_inner());
                if let Some((_, _, s)) = cache.iter().find(|(g, at, _)| *g == id && at.elapsed() < SIGNAL_EVERY) {
                    return *s;
                }
                let s = wlan.connection(num(&dir, "ifindex").unwrap_or(0) as u32).map(|w| w.signal);
                cache.retain(|(g, _, _)| *g != id);
                cache.push((id.clone(), Instant::now(), s));
                s
            });
            NetSample { id, rx: count("rx_bytes"), tx: count("tx_bytes"), link_mbps: num(&dir, "speed").filter(|s| *s > 0).unwrap_or(0) as f64, signal: signal.flatten() }
        })
        .collect()
}

// ------------------------------------------------------------------ Wi‑Fi (nl80211)
const FAMILY: u16 = libc::GENL_ID_CTRL as u16;
const GET_FAMILY: u8 = 3;
const GET_INTERFACE: u8 = 5;
const GET_STATION: u8 = 17;
const GET_SCAN: u8 = 32;

/// Discussion avec le Wi‑Fi du noyau, ouverte seulement s'il y a une carte à interroger
#[derive(Default)]
struct OnceWlan(std::cell::OnceCell<Option<Wlan>>);
struct Wlan {
    socket: Netlink,
    /// Numéro que le noyau a donné à ce protocole
    family: u16,
    /// Description de chaque interface Wi‑Fi, par numéro
    interfaces: HashMap<u32, Vec<u8>>,
}

impl OnceWlan {
    fn connection(&self, index: u32) -> Option<Wifi> {
        self.0.get_or_init(Wlan::open).as_ref()?.connection(index)
    }
}
impl Wlan {
    fn open() -> Option<Wlan> {
        let socket = Netlink::open(libc::NETLINK_GENERIC, 0, true)?;
        socket.set_timeout(Duration::from_millis(500));
        let answer = ask(&socket, &request(FAMILY, 0, GET_FAMILY, &attr(2, b"nl80211\0")), false);
        let family = u16_at(find(answer.first()?, 1)?, 0);
        let list = ask(&socket, &request(family, libc::NLM_F_DUMP as u16, GET_INTERFACE, &[]), true);
        let interfaces = list.into_iter().filter_map(|i| Some((u32_at(find(&i, 3)?, 0), i))).collect();
        Some(Wlan { socket, family, interfaces })
    }
    fn connection(&self, index: u32) -> Option<Wifi> {
        let interface = self.interfaces.get(&index)?;
        let list = |command| ask(&self.socket, &request(self.family, libc::NLM_F_DUMP as u16, command, &attr(3, &index.to_ne_bytes())), true);
        let mut w = wifi(interface, list(GET_STATION).first().and_then(|st| find(st, 21)).unwrap_or(&[]));
        // Beaucoup de noyaux récents ne donnent pas le nom du réseau avec l'interface quand un autre programme a mené la
        // connexion (wpa_supplicant, sur la plupart des bureaux) : il est alors dans la liste des réseaux captés
        if w.ssid.is_empty() {
            w.ssid = joined(&list(GET_SCAN)).unwrap_or_default();
        }
        Some(w)
    }
}

/// Nom du réseau auquel on est connecté, parmi ceux que la carte a captés
fn joined(networks: &[Vec<u8>]) -> Option<String> {
    let status = |b: &[u8]| find(b, 9).map(|v| u32_at(v, 0));
    let network = networks.iter().filter_map(|n| find(n, 47)).find(|b| status(b) == Some(1))?;
    // Annonce du réseau : suite d'éléments (numéro, longueur, valeur) ; le nom porte le numéro 0
    let mut elements = find(network, 6)?;
    while let [kind, len, rest @ ..] = elements {
        let value = rest.get(..*len as usize)?;
        if *kind == 0 {
            return Some(ssid(value));
        }
        elements = &rest[value.len()..];
    }
    None
}
/// Un réseau masqué annonce un nom vide, ou fait de zéros
fn ssid(raw: &[u8]) -> String {
    sysfs::clean(String::from_utf8_lossy(raw).trim_matches('\0'))
}

/// Réponse du noyau : l'interface (nom du réseau, fréquence) et le point d'accès (signal, vitesses)
fn wifi(interface: &[u8], station: &[u8]) -> Wifi {
    let mhz = find(interface, 38).map_or(0, |v| u32_at(v, 0));
    let dbm = find(station, 13).or(find(station, 7)).and_then(|v| v.first()).map(|&b| b as i8 as i32);
    let rate = |kind: u16| find(station, kind).unwrap_or(&[]);
    let (tx, rx) = (rate(8), rate(14));
    let mbps = |r: &[u8]| find(r, 5).map(|v| u32_at(v, 0)).or(find(r, 1).map(|v| u16_at(v, 0) as u32)).unwrap_or(0) as f64 / 10.0;
    let generation = |r: &[u8]| [(19u16, 7u32), (13, 6), (6, 5), (2, 4)].iter().find(|(a, _)| find(r, *a).is_some()).map_or(0, |(_, g)| *g);
    Wifi {
        ssid: find(interface, 52).map(ssid).unwrap_or_default(),
        // Même échelle que Windows : -50 dBm et mieux valent 100 %, -100 dBm rien
        signal: dbm.map_or(0, |d| (2 * (d + 100)).clamp(0, 100) as u32),
        generation: generation(tx).max(generation(rx)),
        channel: channel(mhz),
        mhz,
        rx_mbps: mbps(rx),
        tx_mbps: mbps(tx),
    }
}
fn channel(mhz: u32) -> u32 {
    match mhz {
        2484 => 14,
        2412..=2472 => (mhz - 2407) / 5,
        5955..=7115 => (mhz - 5950) / 5,
        5160..=5885 => (mhz - 5000) / 5,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wifi_lu_dans_la_reponse_du_noyau() {
        let interface = [attr(3, &3u32.to_ne_bytes()), attr(38, &6135u32.to_ne_bytes()), attr(52, "Maison é".as_bytes())].concat();
        let rate = |r: u32, extra: Vec<u8>| [attr(5, &r.to_ne_bytes()), extra].concat();
        let station = [attr(7, &[(-61i8) as u8]), attr(8, &rate(24_019, attr(13, &[11]))), attr(14, &rate(12_010, attr(13, &[9])))].concat();
        let w = wifi(&interface, &station);
        assert_eq!((w.ssid.as_str(), w.signal, w.generation, w.channel), ("Maison é", 78, 6, 37));
        assert_eq!((w.tx_mbps, w.rx_mbps), (2401.9, 1201.0));
        assert_eq!(wifi(&[], &[]), Wifi::default(), "réponse vide");
    }

    #[test]
    fn nom_du_reseau_lu_parmi_les_reseaux_captes() {
        let network = |name: &[u8], status: Option<u32>| {
            let elements = [&[1, 2, 0x82, 0x84, 0, name.len() as u8][..], name, &[3, 1, 6]].concat();
            [attr(3, &7u32.to_ne_bytes()), attr(47, &[attr(6, &elements), status.map_or(vec![], |s| attr(9, &s.to_ne_bytes()))].concat())].concat()
        };
        let list = [network(b"Voisin", None), network("Maison é".as_bytes(), Some(1)), network(b"Autre", Some(0))];
        assert_eq!(joined(&list).as_deref(), Some("Maison é"));
        assert_eq!(joined(&list[..1]), None, "connecté à aucun");
        assert_eq!(joined(&[network(&[0; 6], Some(1))]).as_deref(), Some(""), "réseau masqué");
        let cut = attr(47, &[attr(6, &[0, 200, b'x']), attr(9, &1u32.to_ne_bytes())].concat());
        assert_eq!(joined(&[cut, vec![], vec![9; 5]]), None, "réponse abîmée");
    }

    #[test]
    fn canaux_et_noms() {
        assert_eq!([2412, 2437, 2484, 5180, 5745, 5955, 6415, 900].map(channel), [1, 6, 14, 36, 149, 1, 93, 0]);
        assert_eq!(bracketed("Alder Lake-P PCH CNVi WiFi [Wi-Fi 6E AX211]"), "Wi-Fi 6E AX211");
        assert_eq!(bracketed("Ethernet Connection (16) I219-LM"), "Ethernet Connection (16) I219-LM");
        assert_eq!((short_maker("Intel Corporation"), short_maker("Realtek Semiconductor Co., Ltd.")), ("Intel".into(), "Realtek".into()));
    }
}
