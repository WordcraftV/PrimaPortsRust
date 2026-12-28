//! Connexions réseau d'un Mac, débit en direct et Wi‑Fi.
use crate::live::Wifi;
use crate::names::fingerprint;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NetKind {
    #[default]
    Wired,
    Wifi,
    Cellular,
    Bluetooth,
}

/// Connexion active
#[derive(Clone, Debug, Default)]
pub struct Link {
    /// Nom de l'interface (« en0 »)
    pub name: String,
    /// Nom que lui donnent les Réglages (« USB 10/100/1000 LAN »)
    pub label: String,
    pub kind: NetKind,
    pub mac: String,
    pub mbps: f64,
    pub wifi: Option<Wifi>,
}

/// Le nom du réseau est lu si l'utilisateur l'a demandé : macOS le réserve aux applications autorisées à utiliser la localisation
static WIFI_NAME: AtomicBool = AtomicBool::new(false);
static WIFI_WANTED: AtomicBool = AtomicBool::new(true);
pub fn allow_wifi_details(on: bool) {
    WIFI_NAME.store(on, Ordering::Relaxed);
}
pub fn want_wifi_details(on: bool) {
    WIFI_WANTED.store(on, Ordering::Relaxed);
}
/// L'utilisateur a demandé à voir le nom du réseau
pub fn name_wanted() -> bool {
    WIFI_NAME.load(Ordering::Relaxed)
}

pub fn id_of(name: &str) -> String {
    format!("NET:{}", fingerprint(name))
}

/// Type d'une connexion, tel que le nomme SystemConfiguration ; rien pour un pont, un VPN ou une machine virtuelle
fn kind(name: &str) -> Option<NetKind> {
    match name {
        "Ethernet" => Some(NetKind::Wired),
        "IEEE80211" => Some(NetKind::Wifi),
        "Bluetooth" => Some(NetKind::Bluetooth),
        "WWAN" | "Modem" => Some(NetKind::Cellular),
        _ => None,
    }
}
/// Norme Wi‑Fi (802.11n et suivantes), d'après le mode radio que donne CoreWLAN
fn generation(phy: i64) -> u32 {
    if (4..=8).contains(&phy) { phy as u32 } else { 0 }
}
/// Qualité du signal, à la même échelle que Windows et Linux : -50 dBm et mieux valent 100 %, -100 dBm rien
fn quality(dbm: i64) -> u32 {
    if dbm >= 0 { 0 } else { (2 * (dbm + 100)).clamp(0, 100) as u32 }
}
/// Fréquence qui situe la bande (2,4, 5 ou 6 GHz) d'après son code
fn band_mhz(band: i64) -> u32 {
    match band {
        1 => 2437,
        2 => 5500,
        3 => 6500,
        _ => 0,
    }
}

#[cfg(target_os = "macos")]
pub use real::{computer_name, links, net_samples};

#[cfg(target_os = "macos")]
mod real {
    use super::super::registry::Prop;
    use super::super::sys::{prop, Owned, Ref};
    use super::*;
    use crate::live::NetSample;
    use std::ffi::{c_char, c_int, CStr, CString};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    #[link(name = "SystemConfiguration", kind = "framework")]
    extern "C" {
        fn SCNetworkInterfaceCopyAll() -> Ref;
        fn SCNetworkInterfaceGetBSDName(i: Ref) -> Ref;
        fn SCNetworkInterfaceGetInterfaceType(i: Ref) -> Ref;
        fn SCNetworkInterfaceGetLocalizedDisplayName(i: Ref) -> Ref;
        fn SCNetworkInterfaceGetHardwareAddressString(i: Ref) -> Ref;
        fn SCDynamicStoreCopyComputerName(store: Ref, encoding: *mut u32) -> Ref;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFArrayGetCount(a: Ref) -> isize;
        fn CFArrayGetValueAtIndex(a: Ref, i: isize) -> Ref;
    }

    const SIGNAL_EVERY: Duration = Duration::from_secs(10);
    /// Connexions vues par la dernière collecte : le débit en direct n'a pas à les redemander chaque seconde
    static KNOWN: Mutex<Vec<(String, NetKind)>> = Mutex::new(Vec::new());
    type Signal = Option<(Instant, Vec<(String, u32)>)>;
    static SIGNAL: Mutex<Signal> = Mutex::new(None);

    pub fn computer_name() -> String {
        Owned::new(unsafe { SCDynamicStoreCopyComputerName(std::ptr::null(), std::ptr::null_mut()) }).and_then(|s| s.prop()).as_ref().and_then(Prop::text).unwrap_or_default()
    }

    /// Compteurs d'une interface : octets reçus, octets envoyés, vitesse de la liaison (bit/s)
    fn counters() -> Vec<(String, u64, u64, u64)> {
        let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
        let mut len = 0usize;
        unsafe {
            if libc::sysctl(mib.as_mut_ptr(), 6, std::ptr::null_mut(), &mut len, std::ptr::null_mut(), 0) != 0 {
                return vec![];
            }
            let mut buf = vec![0u8; len + 4096]; // une interface peut apparaître entre les deux appels
            len = buf.len();
            if libc::sysctl(mib.as_mut_ptr(), 6, buf.as_mut_ptr() as *mut _, &mut len, std::ptr::null_mut(), 0) != 0 {
                return vec![];
            }
            let (mut out, mut at) = (Vec::new(), 0usize);
            while at + 4 <= len {
                let size = u16::from_ne_bytes([buf[at], buf[at + 1]]) as usize;
                if size == 0 || at + size > len {
                    break;
                }
                if buf[at + 3] as c_int == libc::RTM_IFINFO2 && size >= std::mem::size_of::<libc::if_msghdr2>() {
                    let m: libc::if_msghdr2 = std::ptr::read_unaligned(buf.as_ptr().add(at) as *const _);
                    let mut name = [0 as c_char; libc::IF_NAMESIZE];
                    if !libc::if_indextoname(m.ifm_index as u32, name.as_mut_ptr()).is_null() {
                        let d = m.ifm_data;
                        out.push((CStr::from_ptr(name.as_ptr()).to_string_lossy().into_owned(), d.ifi_ibytes, d.ifi_obytes, d.ifi_baudrate));
                    }
                }
                at += size;
            }
            out
        }
    }

    /// Câble branché, ou Wi‑Fi connecté
    fn active(names: &[&str]) -> Vec<bool> {
        #[repr(C, packed(4))]
        struct Media {
            name: [c_char; 16],
            current: c_int,
            mask: c_int,
            status: c_int,
            active: c_int,
            count: c_int,
            list: *mut c_int,
        }
        const GET_MEDIA: libc::c_ulong = 0xC02C_6938;
        const ACTIVE: c_int = 2;
        let socket = unsafe { libc::socket(libc::AF_INET, libc::SOCK_DGRAM, 0) };
        if socket < 0 {
            return vec![false; names.len()];
        }
        let out = names
            .iter()
            .map(|n| {
                let mut m = Media { name: [0; 16], current: 0, mask: 0, status: 0, active: 0, count: 0, list: std::ptr::null_mut() };
                let Ok(c) = CString::new(*n) else { return false };
                let bytes = c.as_bytes();
                if bytes.len() > 15 {
                    return false;
                }
                let mut name = [0 as c_char; 16];
                bytes.iter().zip(name.iter_mut()).for_each(|(b, c)| *c = *b as c_char);
                m.name = name;
                let ok = unsafe { libc::ioctl(socket, GET_MEDIA, &mut m) } == 0;
                let status = m.status;
                ok && status & ACTIVE != 0
            })
            .collect();
        unsafe { libc::close(socket) };
        out
    }

    pub fn links() -> Vec<Link> {
        let text = |r: Ref| unsafe { prop(r, 0) }.as_ref().and_then(Prop::text).unwrap_or_default();
        let mut found: Vec<Link> = Vec::new();
        if let Some(all) = Owned::new(unsafe { SCNetworkInterfaceCopyAll() }) {
            for i in 0..unsafe { CFArrayGetCount(all.get()) } {
                let (name, what, label, mac) = unsafe {
                    let x = CFArrayGetValueAtIndex(all.get(), i);
                    (text(SCNetworkInterfaceGetBSDName(x)), text(SCNetworkInterfaceGetInterfaceType(x)), text(SCNetworkInterfaceGetLocalizedDisplayName(x)), text(SCNetworkInterfaceGetHardwareAddressString(x)))
                };
                if let Some(kind) = kind(&what).filter(|_| !name.is_empty() && !found.iter().any(|l| l.name == name)) {
                    found.push(Link { name, label, kind, mac: mac.to_uppercase(), ..Default::default() });
                }
            }
        }
        let names: Vec<&str> = found.iter().map(|l| l.name.as_str()).collect();
        let on = active(&names);
        let mut on = on.into_iter();
        found.retain(|_| on.next() == Some(true));
        let counted = counters();
        let radio = if found.iter().any(|l| l.kind == NetKind::Wifi) { wifi() } else { vec![] };
        for l in &mut found {
            l.wifi = radio.iter().find(|(n, _)| *n == l.name).map(|(_, w)| w.clone());
            l.mbps = match &l.wifi {
                Some(w) => w.tx_mbps.round(),
                None if l.kind == NetKind::Wifi => 0.0,
                None => counted.iter().find(|c| c.0 == l.name).map_or(0.0, |c| c.3 as f64 / 1e6),
            };
            if !WIFI_WANTED.load(Ordering::Relaxed) {
                l.wifi = None; // fenêtre fermée, personne ne regarde ces détails
            }
        }
        *KNOWN.lock().unwrap_or_else(|e| e.into_inner()) = found.iter().map(|l| (l.name.clone(), l.kind)).collect();
        found
    }

    /// Compteurs de toutes les connexions actives, plus le signal Wi‑Fi (relu toutes les 10 s : il varie lentement)
    pub fn net_samples() -> Vec<NetSample> {
        let known = KNOWN.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut signals = SIGNAL.lock().unwrap_or_else(|e| e.into_inner());
        if known.iter().any(|(_, k)| *k == NetKind::Wifi) && signals.as_ref().is_none_or(|(at, _)| at.elapsed() >= SIGNAL_EVERY) {
            *signals = Some((Instant::now(), wifi().into_iter().map(|(n, w)| (n, w.signal)).collect()));
        }
        let signal = |name: &str| signals.as_ref()?.1.iter().find(|(n, _)| n == name).map(|(_, s)| *s);
        counters()
            .into_iter()
            .filter_map(|(name, rx, tx, bps)| {
                let kind = known.iter().find(|(n, _)| *n == name)?.1;
                let link_mbps = if kind == NetKind::Wifi { 0.0 } else { bps as f64 / 1e6 };
                Some(NetSample { id: id_of(&name), rx, tx, link_mbps, signal: if kind == NetKind::Wifi { signal(&name) } else { None } })
            })
            .collect()
    }

    /// Connexions Wi‑Fi en cours. La bibliothèque n'est chargée qu'ici, quand il y a une carte Wi‑Fi à interroger.
    fn wifi() -> Vec<(String, Wifi)> {
        use objc2::rc::{autoreleasepool, Retained};
        use objc2::runtime::{AnyClass, AnyObject};
        use objc2::msg_send;
        use objc2_foundation::{NSArray, NSString};
        static LOADED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if !*LOADED.get_or_init(|| unsafe { !libc::dlopen(c"/System/Library/Frameworks/CoreWLAN.framework/CoreWLAN".as_ptr(), libc::RTLD_LAZY).is_null() }) {
            return vec![];
        }
        autoreleasepool(|_| unsafe {
            let Some(class) = AnyClass::get(c"CWWiFiClient") else { return vec![] };
            let client: Option<Retained<AnyObject>> = msg_send![class, sharedWiFiClient];
            let list: Option<Retained<NSArray<AnyObject>>> = client.and_then(|c| msg_send![&*c, interfaces]);
            let mut out = Vec::new();
            for i in list.iter().flat_map(|l| l.to_vec()) {
                let name: Option<Retained<NSString>> = msg_send![&*i, interfaceName];
                let ssid: Option<Retained<NSString>> = if name_wanted() { msg_send![&*i, ssid] } else { None };
                let (dbm, rate, phy): (isize, f64, isize) = (msg_send![&*i, rssiValue], msg_send![&*i, transmitRate], msg_send![&*i, activePHYMode]);
                let channel: Option<Retained<AnyObject>> = msg_send![&*i, wlanChannel];
                let (number, band): (isize, isize) = channel.as_ref().map_or((0, 0), |c| (msg_send![&**c, channelNumber], msg_send![&**c, channelBand]));
                out.push((
                    name.map(|n| n.to_string()).unwrap_or_default(),
                    Wifi { ssid: ssid.map(|s| crate::names::clean(&s.to_string())).unwrap_or_default(), signal: quality(dbm as i64), generation: generation(phy as i64), channel: number.max(0) as u32, mhz: band_mhz(band as i64), rx_mbps: 0.0, tx_mbps: rate },
                ));
            }
            out
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeurs_du_wifi() {
        assert_eq!([-50, -61, -100, 0].map(quality), [100, 78, 0, 0]);
        assert_eq!([0, 3, 4, 6, 7, 99].map(generation), [0, 0, 4, 6, 7, 0]);
        assert_eq!((kind("IEEE80211"), kind("Ethernet"), kind("Bridge"), kind("PPP")), (Some(NetKind::Wifi), Some(NetKind::Wired), None, None));
    }
}
