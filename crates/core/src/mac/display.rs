//! Écrans d'un Mac : affichage en cours (CoreGraphics), et ce que le registre sait de chacun (nom, année, liaison).
use super::registry::{Prop, Registry};
use crate::decode::Mode;
use crate::edid::{parse_edid, Edid};

/// Sorties vidéo des Mac à puce Apple, puis écrans des Mac Intel
pub const FRAMEBUFFER: &str = "IOMobileFramebuffer";
pub const INTEL: &str = "IODisplay";

/// Écran en service, vu par CoreGraphics
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub vendor: u32,
    pub product: u32,
    pub serial: u32,
    pub built_in: bool,
    pub width_mm: f64,
    pub height_mm: f64,
    pub mode: Option<Mode>,
}

/// Ce que le registre dit d'un écran externe
#[derive(Clone, Debug, Default)]
pub struct Known {
    pub vendor: u32,
    pub product: u32,
    pub edid: Edid,
    /// « hdmi », « dp »… ; rien s'il ne le dit pas
    pub connection: Option<&'static str>,
    /// Sortie vidéo qui le porte
    pub output: String,
}

/// Fabricant d'un écran (« DEL »), à partir du nombre qui le code
pub fn maker(code: u32) -> String {
    let letter = |v: u32| char::from_u32((v & 0x1F) + 64).filter(char::is_ascii_uppercase);
    [letter(code >> 10), letter(code >> 5), letter(code)].into_iter().collect::<Option<String>>().unwrap_or_default()
}

fn wire(name: &str) -> Option<&'static str> {
    let l = name.to_lowercase();
    match () {
        _ if l.contains("hdmi") => Some("hdmi"),
        _ if l.contains("dvi") => Some("dvi"),
        _ if l.contains("vga") => Some("vga"),
        _ if l.contains("dp") || l.contains("displayport") || l.contains("usb") => Some("dp"),
        _ => None,
    }
}

pub fn known(r: &Registry) -> Vec<Known> {
    let apple = r.all(FRAMEBUFFER).filter_map(|n| {
        let p = n.props.dict("DisplayAttributes")?.dict("ProductAttributes")?;
        let transport = n.props.dict("Transport");
        // Au bout du câble d'abord : la sortie est toujours du DisplayPort, converti en HDMI pour une prise HDMI
        let connection = transport.and_then(|t| t.first(&["Downstream", "Upstream"])).as_deref().and_then(wire);
        let vendor = p.int("LegacyManufacturerID").unwrap_or(0) as u32;
        Some(Known {
            vendor,
            product: p.int("ProductID").unwrap_or(0) as u32,
            edid: Edid {
                vendor: p.text("ManufacturerID").filter(|m| m.len() == 3).unwrap_or_else(|| maker(vendor)),
                name: p.text("ProductName").unwrap_or_default(),
                serial: p.text("AlphanumericSerialNumber").unwrap_or_default(),
                year: p.int("YearOfManufacture").unwrap_or(0),
                week: p.int("WeekOfManufacture").unwrap_or(0),
                diagonal: None,
            },
            connection,
            output: n.name.clone(),
        })
    });
    let intel = r.all(INTEL).filter_map(|n| {
        let Some(Prop::Data(raw)) = n.props.get("IODisplayEDID") else { return None };
        // Connecteur déclaré par la carte graphique
        let connection = match n.props.int("connector-type") {
            Some(0x400) => Some("dp"),
            Some(0x800) => Some("hdmi"),
            Some(0x4 | 0x200) => Some("dvi"),
            Some(0x10) => Some("vga"),
            _ => None,
        };
        let id = |k: &str, at: usize| n.props.int(k).unwrap_or_else(|| raw.get(at..at + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as i64)) as u32;
        Some(Known { vendor: n.props.int("DisplayVendorID").map_or_else(|| raw.get(8..10).map_or(0, |b| u16::from_be_bytes([b[0], b[1]]) as u32), |v| v as u32), product: id("DisplayProductID", 10), edid: parse_edid(raw).unwrap_or_default(), connection, output: n.props.text("IODisplayPrefsKey").unwrap_or_else(|| n.name.clone()) })
    });
    apple.chain(intel).collect()
}

/// Diagonale en pouces ; un vidéoprojecteur ou un téléviseur annonce parfois une taille nulle ou celle d'un format (16 × 9 cm)
pub fn diagonal(s: &Shown) -> Option<f64> {
    let inches = (s.width_mm.powi(2) + s.height_mm.powi(2)).sqrt() / 25.4;
    (8.0..200.0).contains(&inches).then(|| (inches * 10.0).round() / 10.0)
}

/// Taille en millimètres ; rien quand macOS l'invente : un écran qui ne donne pas la sienne a droit à 72 points par pouce
fn true_size(mm: (f64, f64), widths: [usize; 2]) -> (f64, f64) {
    let invented = widths.iter().any(|&w| w > 0 && (mm.0 - w as f64 * 25.4 / 72.0).abs() < 1.0);
    if invented { (0.0, 0.0) } else { mm }
}

#[cfg(target_os = "macos")]
pub use real::{on_change, shown};

#[cfg(target_os = "macos")]
mod real {
    use super::super::sys::{Owned, Ref};
    use super::{Mode, Shown};
    use std::ffi::c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Size {
        w: f64,
        h: f64,
    }
    type OnChange = unsafe extern "C" fn(u32, u32, *mut c_void);

    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGGetOnlineDisplayList(max: u32, displays: *mut u32, count: *mut u32) -> i32;
        fn CGDisplayIsBuiltin(display: u32) -> u32;
        fn CGDisplayVendorNumber(display: u32) -> u32;
        fn CGDisplayModelNumber(display: u32) -> u32;
        fn CGDisplaySerialNumber(display: u32) -> u32;
        fn CGDisplayScreenSize(display: u32) -> Size;
        fn CGDisplayCopyDisplayMode(display: u32) -> Ref;
        fn CGDisplayCopyAllDisplayModes(display: u32, options: Ref) -> Ref;
        fn CGDisplayModeGetWidth(mode: Ref) -> usize;
        fn CGDisplayModeGetPixelWidth(mode: Ref) -> usize;
        fn CGDisplayModeGetPixelHeight(mode: Ref) -> usize;
        fn CGDisplayModeGetRefreshRate(mode: Ref) -> f64;
        fn CGDisplayModeGetIOFlags(mode: Ref) -> u32;
        fn CGDisplayRegisterReconfigurationCallback(callback: OnChange, info: *mut c_void) -> i32;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFArrayGetCount(a: Ref) -> isize;
        fn CFArrayGetValueAtIndex(a: Ref, i: isize) -> Ref;
    }
    /// Définition d'origine de l'écran
    const NATIVE: u32 = 0x0200_0000;

    pub fn shown() -> Vec<Shown> {
        let (mut ids, mut n) = ([0u32; 32], 0u32);
        if unsafe { CGGetOnlineDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut n) } != 0 {
            return vec![];
        }
        ids[..(n as usize).min(ids.len())]
            .iter()
            .map(|&d| unsafe {
                let (size, now) = (CGDisplayScreenSize(d), Owned::new(CGDisplayCopyDisplayMode(d)));
                let widths = now.as_ref().map_or([0; 2], |m| [CGDisplayModeGetWidth(m.get()), CGDisplayModeGetPixelWidth(m.get())]);
                let (width_mm, height_mm) = super::true_size((size.w, size.h), widths);
                // Un nombre inconnu vaut 0xFFFFFFFF, ou « unkn »
                let known = |v: u32| if v == u32::MAX || v == 0x756E_6B6E { 0 } else { v };
                Shown { vendor: known(CGDisplayVendorNumber(d)), product: known(CGDisplayModelNumber(d)), serial: known(CGDisplaySerialNumber(d)), built_in: CGDisplayIsBuiltin(d) != 0, width_mm, height_mm, mode: now.map(|m| mode(d, m.get())) }
            })
            .collect()
    }

    unsafe fn mode(display: u32, now: Ref) -> Mode {
        let read = |m: Ref| (CGDisplayModeGetPixelWidth(m) as u32, CGDisplayModeGetPixelHeight(m) as u32, CGDisplayModeGetRefreshRate(m).round() as u32);
        let all = Owned::new(CGDisplayCopyAllDisplayModes(display, std::ptr::null()));
        let list: Vec<(Ref, u32)> = all.as_ref().map_or(vec![], |a| (0..CFArrayGetCount(a.get())).map(|i| CFArrayGetValueAtIndex(a.get(), i)).filter(|m| !m.is_null()).map(|m| (m, CGDisplayModeGetIOFlags(m))).collect());
        let native = list.iter().filter(|(_, f)| f & NATIVE != 0).map(|(m, _)| read(*m)).max_by_key(|(w, h, _)| *w as u64 * *h as u64);
        super::summary(read(now), native, &list.iter().map(|(m, _)| read(*m)).collect::<Vec<_>>())
    }

    /// Demande à être prévenu quand un écran est branché, débranché ou réglé autrement
    pub fn on_change(callback: OnChange, info: *mut c_void) {
        unsafe { CGDisplayRegisterReconfigurationCallback(callback, info) };
    }
}

/// Affichage en cours et ce que l'écran sait faire. Un Mac dessine souvent plus grand que l'écran, puis réduit : ce que l'écran
/// reçoit reste sa définition d'origine.
pub fn summary(now: (u32, u32, u32), native: Option<(u32, u32, u32)>, all: &[(u32, u32, u32)]) -> Mode {
    let area = |(w, h, _): (u32, u32, u32)| w as u64 * h as u64;
    let (w, h) = match native {
        Some(n) if area(now) > area(n) => (n.0, n.1),
        _ => (now.0, now.1),
    };
    let max = all.iter().filter(|m| (m.0, m.1) == (now.0, now.1)).map(|m| m.2).max().unwrap_or(0).max(now.2);
    Mode { w, h, hz: now.2, max_hz: max, native_w: native.map_or(0, |n| n.0), native_h: native.map_or(0, |n| n.1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affichage_en_cours() {
        let all = [(3840, 2160, 60), (5120, 2880, 60), (1920, 1080, 60), (1920, 1080, 120)];
        let native = Some((3840, 2160, 60));
        let m = summary((5120, 2880, 60), native, &all);
        assert_eq!((m.w, m.h, m.below()), (3840, 2160, None), "image réduite par le Mac : l'écran reçoit bien sa définition d'origine");
        assert_eq!(summary((1920, 1080, 60), native, &all).below().map(|x| x.0), Some("size"));
        assert_eq!(summary((1920, 1080, 60), None, &all).below(), Some(("hz", "60 Hz".into(), "120 Hz".into())));
    }

    #[test]
    fn fabricant_et_taille() {
        assert_eq!((maker(0x10AC), maker(0x610), maker(0)), ("DEL".into(), "APP".into(), String::new()));
        let s = |w, h| Shown { width_mm: w, height_mm: h, ..Default::default() };
        assert_eq!((diagonal(&s(597.0, 336.0)), diagonal(&s(0.0, 0.0)), diagonal(&s(160.0, 90.0))), (Some(27.0), None, None));
        // Écran virtuel de 2560 × 1440 : macOS répond 903 × 508 mm, soit « 40,8 pouces »
        assert_eq!((true_size((903.1, 508.0), [2560, 2560]), true_size((597.0, 336.0), [2560, 2560]), true_size((597.0, 336.0), [1920, 3840])), ((0.0, 0.0), (597.0, 336.0), (597.0, 336.0)));
    }
}
