//! Écrans branchés (/sys/class/drm), leur affichage en cours (demandé à la carte graphique) et la prise USB‑C qui les porte.
use super::sysfs::{link_name, names, read, Root};
use crate::decode::Mode;
use crate::edid::{parse_edid, Edid};
use crate::names::fingerprint;
use std::collections::HashMap;
use std::fs;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct Screen {
    /// Sortie de la carte graphique (« DP-1 »)
    pub connector: String,
    /// Carte graphique (« 0000:00:02.0 »)
    pub gpu: String,
    /// Liaison : « hdmi », « dp »…, ou rien pour un écran intégré ou virtuel
    pub connection: Option<&'static str>,
    pub edid: Edid,
    /// Modèle : fabricant et code produit (« DELA1B2 »)
    pub model: String,
    pub mode: Option<Mode>,
    /// Prise USB‑C qui porte l'image (« port0 »), quand le fabricant du PC l'a décrite
    pub typec: Option<String>,
}
impl Screen {
    /// Empreinte de la sortie : la même prise d'un démarrage à l'autre, sans rien d'identifiant
    pub fn output(&self) -> String {
        fingerprint(&format!("{}|{}", self.gpu, self.connector))
    }
}

/// Type de liaison d'après le nom de la sortie ; `usb` : carte graphique reliée en USB (DisplayLink)
fn connection(connector: &str, usb: bool) -> Option<&'static str> {
    let kind = connector.rsplit_once('-').map_or(connector, |(k, _)| k);
    match kind {
        "eDP" | "LVDS" | "DSI" | "DPI" | "SPI" | "Virtual" | "Writeback" => None,
        _ if usb => Some("usb-display"),
        "USB" => Some("usb-display"),
        "HDMI-A" | "HDMI-B" => Some("hdmi"),
        "DP" => Some("dp"),
        "DVI-I" | "DVI-D" | "DVI-A" => Some("dvi"),
        "VGA" => Some("vga"),
        _ => Some("video"),
    }
}

pub fn screens(root: &Root) -> Vec<Screen> {
    let mut out = Vec::new();
    let mut modes: HashMap<String, HashMap<String, Mode>> = HashMap::new();
    for (name, dir) in root.list("sys/class/drm") {
        let Some((card, connector)) = name.split_once('-').filter(|(c, _)| c.starts_with("card")) else { continue };
        if read(&dir, "status").as_deref() != Some("connected") {
            continue;
        }
        let device = dir.parent().and_then(|c| fs::canonicalize(c.join("device")).ok()).unwrap_or_default();
        let driver = link_name(&device, "driver").unwrap_or_default();
        let usb = matches!(driver.as_str(), "evdi" | "udl" | "gud") || device.components().any(|c| c.as_os_str().as_bytes().starts_with(b"usb"));
        let raw = fs::read(dir.join("edid")).unwrap_or_default();
        let edid = parse_edid(&raw).unwrap_or_default();
        let model = if raw.len() >= 12 && !edid.vendor.is_empty() { format!("{}{:04X}", edid.vendor, u16::from_le_bytes([raw[10], raw[11]])) } else { String::new() };
        // Une seule question par carte graphique, et seulement si un écran y est branché : une carte en veille le reste
        let mode = if root.is_real() { modes.entry(card.into()).or_insert_with(|| card_modes(&root.path("dev/dri").join(card)).unwrap_or_default()).get(connector).copied() } else { None };
        out.push(Screen {
            connection: connection(connector, usb),
            gpu: device.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            typec: link_name(&dir, "typec_connector").filter(|p| p.starts_with("port")),
            mode: mode.or_else(|| preferred(&dir)),
            connector: connector.into(),
            edid,
            model,
        });
    }
    out
}

/// Sans réponse de la carte graphique : la définition d'origine, seule connue
fn preferred(dir: &Path) -> Option<Mode> {
    let first = fs::read_to_string(dir.join("modes")).ok()?;
    let (w, h) = first.lines().next()?.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.trim_end_matches('i').parse().ok()?);
    // Fréquence inconnue (0) : ni affichée, ni comparée
    (read(dir, "enabled").as_deref() == Some("enabled")).then_some(Mode { w, h, native_w: w, native_h: h, ..Default::default() })
}

// ------------------------------------------------------------------ affichage en cours (DRM)
const DROP_MASTER: libc::c_ulong = 0x641F;
const GET_RESOURCES: libc::c_ulong = 0xC040_64A0;
const GET_CRTC: libc::c_ulong = 0xC068_64A1;
const GET_ENCODER: libc::c_ulong = 0xC014_64A6;
const GET_CONNECTOR: libc::c_ulong = 0xC050_64A7;
const PREFERRED: u32 = 1 << 3;
/// Entrelacé ou doublé : ce n'est pas la fréquence d'un bureau
const ODD: u32 = 1 << 4 | 1 << 5;
const MAX_MODES: u32 = 1024;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ModeInfo {
    clock: u32,
    hdisplay: u16,
    hsync_start: u16,
    hsync_end: u16,
    htotal: u16,
    hskew: u16,
    vdisplay: u16,
    vsync_start: u16,
    vsync_end: u16,
    vtotal: u16,
    vscan: u16,
    vrefresh: u32,
    flags: u32,
    kind: u32,
    name: [u8; 32],
}
#[repr(C)]
#[derive(Default)]
struct Resources {
    fbs: u64,
    crtcs: u64,
    connectors: u64,
    encoders: u64,
    count_fbs: u32,
    count_crtcs: u32,
    count_connectors: u32,
    count_encoders: u32,
    limits: [u32; 4],
}
#[repr(C)]
#[derive(Default)]
struct Connector {
    encoders: u64,
    modes: u64,
    props: u64,
    prop_values: u64,
    count_modes: u32,
    count_props: u32,
    count_encoders: u32,
    encoder_id: u32,
    connector_id: u32,
    kind: u32,
    kind_id: u32,
    connection: u32,
    size_mm: [u32; 2],
    subpixel: u32,
    pad: u32,
}
#[repr(C)]
#[derive(Default)]
struct Encoder {
    encoder_id: u32,
    kind: u32,
    crtc_id: u32,
    possible: [u32; 2],
}
#[repr(C)]
#[derive(Default)]
struct Crtc {
    connectors: u64,
    count_connectors: u32,
    crtc_id: u32,
    fb_id: u32,
    x: u32,
    y: u32,
    gamma_size: u32,
    mode_valid: u32,
    mode: ModeInfo,
}

/// Nom d'une sortie, comme dans /sys (« DP-1 »)
fn connector_name(kind: u32, id: u32) -> String {
    const KINDS: [&str; 21] = [
        "Unknown", "VGA", "DVI-I", "DVI-D", "DVI-A", "Composite", "SVIDEO", "LVDS", "Component", "DIN", "DP", "HDMI-A", "HDMI-B", "TV", "eDP", "Virtual", "DSI", "DPI", "Writeback", "SPI", "USB",
    ];
    format!("{}-{id}", KINDS.get(kind as usize).unwrap_or(&"Unknown"))
}

/// Affichage de chaque sortie d'une carte graphique. Simple lecture : elle ne change rien, et n'interroge pas l'écran.
fn card_modes(card: &Path) -> Option<HashMap<String, Mode>> {
    let path = std::ffi::CString::new(card.as_os_str().as_bytes()).ok()?;
    let fd = unsafe { libc::open(path.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC | libc::O_NONBLOCK) };
    if fd < 0 {
        return None;
    }
    let fd = unsafe { OwnedFd::from_raw_fd(fd) };
    let call = |request: libc::c_ulong, arg: *mut libc::c_void| unsafe { libc::ioctl(fd.as_raw_fd(), request as _, arg) == 0 };
    // Le premier programme à ouvrir une carte en devient le maître : RustPorts ne doit jamais l'être à la place du bureau
    call(DROP_MASTER, std::ptr::null_mut());

    let mut res = Resources::default();
    if !call(GET_RESOURCES, &mut res as *mut _ as *mut _) {
        return None;
    }
    let mut ids = vec![0u32; res.count_connectors.min(64) as usize];
    res = Resources { connectors: ids.as_mut_ptr() as u64, count_connectors: ids.len() as u32, ..Default::default() };
    if !call(GET_RESOURCES, &mut res as *mut _ as *mut _) {
        return None;
    }
    let mut out = HashMap::new();
    for id in ids.into_iter().filter(|&id| id != 0) {
        // Un tableau d'une case : sans aucune place, le noyau irait interroger l'écran, ce qui est lent
        let mut modes = vec![ModeInfo::default(); 1];
        let mut c = Connector::default();
        for _ in 0..4 {
            c = Connector { connector_id: id, modes: modes.as_mut_ptr() as u64, count_modes: modes.len() as u32, ..Default::default() };
            if !call(GET_CONNECTOR, &mut c as *mut _ as *mut _) || c.count_modes as usize <= modes.len() {
                break;
            }
            modes = vec![ModeInfo::default(); c.count_modes.min(MAX_MODES) as usize];
        }
        if c.connection != 1 || c.encoder_id == 0 {
            continue; // rien de branché, ou écran éteint
        }
        modes.truncate(c.count_modes as usize);
        let mut e = Encoder { encoder_id: c.encoder_id, ..Default::default() };
        if !call(GET_ENCODER, &mut e as *mut _ as *mut _) || e.crtc_id == 0 {
            continue;
        }
        let mut crtc = Crtc { crtc_id: e.crtc_id, ..Default::default() };
        if call(GET_CRTC, &mut crtc as *mut _ as *mut _) && crtc.mode_valid != 0 {
            out.insert(connector_name(c.kind, c.kind_id), summary(&crtc.mode, &modes));
        }
    }
    Some(out)
}

/// Affichage en cours et ce que l'écran sait faire
fn summary(now: &ModeInfo, all: &[ModeInfo]) -> Mode {
    let native = all.iter().find(|m| m.kind & PREFERRED != 0);
    let max = all.iter().filter(|m| (m.hdisplay, m.vdisplay) == (now.hdisplay, now.vdisplay) && m.flags & ODD == 0).map(|m| m.vrefresh).max();
    Mode {
        w: now.hdisplay as u32,
        h: now.vdisplay as u32,
        hz: now.vrefresh,
        max_hz: max.unwrap_or(0).max(now.vrefresh),
        native_w: native.map_or(0, |m| m.hdisplay as u32),
        native_h: native.map_or(0, |m| m.vdisplay as u32),
    }
}

/// Station Thunderbolt ou USB4 : (« 0-1 », fabricant, modèle), telle qu'elle se présente
pub fn thunderbolt(root: &Root) -> Vec<(String, String, String)> {
    let router = |n: &str| n.split_once('-').is_some_and(|(d, r)| d.parse::<u32>().is_ok() && u64::from_str_radix(r, 16).is_ok_and(|r| r != 0));
    root.list("sys/bus/thunderbolt/devices")
        .into_iter()
        .filter(|(n, _)| router(n)) // ni le PC lui-même (« 0-0 »), ni ses services (« 0-1.0 »)
        .map(|(n, d)| (n, read(&d, "vendor_name").unwrap_or_default(), read(&d, "device_name").unwrap_or_default()))
        .collect()
}

/// Sorties de toutes les cartes, branchées ou non : (nom, état), pour le fichier de diagnostic
pub fn outputs(root: &Root) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = names(&root.path("sys/class/drm")).into_iter().filter(|n| n.starts_with("card") && n.contains('-')).map(|n| (n.clone(), read(&root.path("sys/class/drm").join(&n), "status").unwrap_or_default())).collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    /// Tailles et positions des structures du noyau (drm_mode.h)
    #[test]
    fn structures_du_noyau() {
        assert_eq!((size_of::<ModeInfo>(), size_of::<Resources>(), size_of::<Connector>(), size_of::<Encoder>(), size_of::<Crtc>()), (68, 64, 80, 20, 104));
        assert_eq!((offset_of!(ModeInfo, vdisplay), offset_of!(ModeInfo, vrefresh), offset_of!(ModeInfo, kind)), (14, 24, 32));
        assert_eq!((offset_of!(Crtc, mode_valid), offset_of!(Crtc, mode)), (32, 36));
        assert_eq!((connector_name(10, 1), connector_name(11, 2), connector_name(99, 1)), ("DP-1".into(), "HDMI-A-2".into(), "Unknown-1".into()));
    }

    #[test]
    fn liaisons_et_affichage() {
        assert_eq!(["DP-1", "HDMI-A-2", "eDP-1", "DVI-I-1", "Virtual-1", "TV-1"].map(|c| connection(c, false)), [Some("dp"), Some("hdmi"), None, Some("dvi"), None, Some("video")]);
        assert_eq!(connection("DVI-I-1", true), Some("usb-display"), "DisplayLink");
        let m = |w, h, hz, kind, flags| ModeInfo { hdisplay: w, vdisplay: h, vrefresh: hz, kind, flags, ..Default::default() };
        let all = [m(2560, 1440, 60, PREFERRED, 0), m(2560, 1440, 144, 0, 0), m(1920, 1080, 240, 0, 0), m(2560, 1440, 200, 0, 1 << 4)];
        assert_eq!(summary(&all[0], &all), Mode { w: 2560, h: 1440, hz: 60, max_hz: 144, native_w: 2560, native_h: 1440 });
    }
}
