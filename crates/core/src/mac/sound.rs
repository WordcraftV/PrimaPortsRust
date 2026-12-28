//! Son : prise casque du Mac, et casques Bluetooth connectés (CoreAudio). Aucune écoute, donc aucune autorisation à demander.

/// Entrée ou sortie audio
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sound {
    pub name: String,
    /// Identifiant donné par le pilote (« BuiltInHeadphoneOutputDevice », « AA-BB-CC-DD-EE-FF:output »)
    pub uid: String,
    /// Liaison, code de quatre lettres (« bltn », « usb  », « blue », « hdmi »)
    pub wire: [u8; 4],
    pub input: bool,
    pub output: bool,
    /// Ce qui est au bout, pour les prises du Mac (« hdpn » casque, « ispk » haut-parleur interne)
    pub source: Option<[u8; 4]>,
}

/// Prise casque ou micro du Mac, occupée
#[derive(Clone, Debug, PartialEq)]
pub struct Jack {
    pub name: String,
    pub input: bool,
}

/// Les Mac à puce Apple ajoutent une sortie quand un casque est branché ; les Mac Intel changent la source de la leur
pub fn jacks(all: &[Sound]) -> Vec<Jack> {
    let mut out: Vec<Jack> = Vec::new();
    for s in all.iter().filter(|s| &s.wire == b"bltn") {
        let plugged = match s.source {
            Some(src) => [*b"hdpn", *b"espk", *b"emic", *b"line", *b"spdf"].contains(&src),
            None => s.uid.contains("Headphone") || s.uid.contains("External"),
        };
        let jack = Jack { name: s.name.clone(), input: s.input && !s.output };
        if plugged && !out.contains(&jack) {
            out.push(jack);
        }
    }
    out
}

/// Appareils audio Bluetooth connectés : (adresse, nom)
pub fn bluetooth(all: &[Sound]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for s in all.iter().filter(|s| &s.wire == b"blue" || &s.wire == b"blea") {
        let address = address(&s.uid);
        if !out.iter().any(|(a, n)| if address.is_empty() { *n == s.name } else { *a == address }) {
            out.push((address, s.name.clone()));
        }
    }
    out
}
/// « AA-BB-CC-DD-EE-FF:output » → « AA:BB:CC:DD:EE:FF »
pub fn address(text: &str) -> String {
    let hex: String = text.split([' ', '/']).next().unwrap_or("").chars().take(17).collect();
    let parts: Vec<&str> = hex.split(['-', ':']).collect();
    if parts.len() == 6 && parts.iter().all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit())) { parts.join(":").to_uppercase() } else { String::new() }
}

#[cfg(target_os = "macos")]
pub use real::{all, on_change};

#[cfg(target_os = "macos")]
mod real {
    use super::super::registry::Prop;
    use super::super::sys::{Owned, Ref};
    use super::Sound;
    use std::ffi::c_void;

    #[repr(C)]
    struct Address {
        selector: u32,
        scope: u32,
        element: u32,
    }
    type Listener = unsafe extern "C" fn(u32, u32, *const Address, *mut c_void) -> i32;

    #[link(name = "CoreAudio", kind = "framework")]
    extern "C" {
        fn AudioObjectGetPropertyDataSize(object: u32, address: *const Address, q: u32, qualifier: *const c_void, size: *mut u32) -> i32;
        fn AudioObjectGetPropertyData(object: u32, address: *const Address, q: u32, qualifier: *const c_void, size: *mut u32, data: *mut c_void) -> i32;
        fn AudioObjectAddPropertyListener(object: u32, address: *const Address, listener: Listener, client: *mut c_void) -> i32;
    }
    const SYSTEM: u32 = 1;
    const fn code(c: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*c)
    }
    const GLOBAL: u32 = code(b"glob");
    const OUTPUT: u32 = code(b"outp");
    const INPUT: u32 = code(b"inpt");

    fn size(object: u32, a: &Address) -> usize {
        let mut n = 0;
        if unsafe { AudioObjectGetPropertyDataSize(object, a, 0, std::ptr::null(), &mut n) } == 0 { n as usize } else { 0 }
    }
    fn number(object: u32, selector: &[u8; 4], scope: u32) -> Option<[u8; 4]> {
        let (a, mut v, mut n) = (Address { selector: code(selector), scope, element: 0 }, 0u32, 4u32);
        (unsafe { AudioObjectGetPropertyData(object, &a, 0, std::ptr::null(), &mut n, &mut v as *mut _ as *mut c_void) } == 0).then_some(v.to_be_bytes())
    }
    fn text(object: u32, selector: &[u8; 4]) -> String {
        let (a, mut v, mut n) = (Address { selector: code(selector), scope: GLOBAL, element: 0 }, std::ptr::null() as Ref, std::mem::size_of::<Ref>() as u32);
        if unsafe { AudioObjectGetPropertyData(object, &a, 0, std::ptr::null(), &mut n, &mut v as *mut _ as *mut c_void) } != 0 {
            return String::new();
        }
        Owned::new(v).and_then(|s| s.prop()).as_ref().and_then(Prop::text).unwrap_or_default()
    }
    fn devices() -> Vec<u32> {
        let a = Address { selector: code(b"dev#"), scope: GLOBAL, element: 0 };
        let mut ids = vec![0u32; (size(SYSTEM, &a) / 4).min(256)];
        let mut n = (ids.len() * 4) as u32;
        if ids.is_empty() || unsafe { AudioObjectGetPropertyData(SYSTEM, &a, 0, std::ptr::null(), &mut n, ids.as_mut_ptr() as *mut c_void) } != 0 {
            return vec![];
        }
        ids.truncate(n as usize / 4);
        ids
    }

    pub fn all() -> Vec<Sound> {
        devices()
            .into_iter()
            .map(|d| {
                let has = |scope| size(d, &Address { selector: code(b"stm#"), scope, element: 0 }) > 0;
                let (input, output) = (has(INPUT), has(OUTPUT));
                let wire = number(d, b"tran", GLOBAL).unwrap_or_default();
                let source = if &wire == b"bltn" { number(d, b"ssrc", if output { OUTPUT } else { INPUT }) } else { None };
                Sound { name: text(d, b"lnam"), uid: text(d, b"uid "), wire, input, output, source }
            })
            .collect()
    }

    unsafe extern "C" fn changed(_: u32, _: u32, _: *const Address, client: *mut c_void) -> i32 {
        (*(client as *const Box<dyn Fn() + Send + Sync>))();
        0
    }
    /// Prévient quand un casque ou une carte son arrive ou part, et quand la prise casque d'un Mac Intel sert ou ne sert plus.
    /// L'abonnement dure autant que le programme.
    pub fn on_change(callback: impl Fn() + Send + Sync + 'static) {
        let client = Box::into_raw(Box::new(Box::new(callback) as Box<dyn Fn() + Send + Sync>)) as *mut c_void;
        unsafe {
            AudioObjectAddPropertyListener(SYSTEM, &Address { selector: code(b"dev#"), scope: GLOBAL, element: 0 }, changed, client);
            for d in devices().into_iter().filter(|&d| number(d, b"tran", GLOBAL) == Some(*b"bltn")) {
                for scope in [OUTPUT, INPUT] {
                    AudioObjectAddPropertyListener(d, &Address { selector: code(b"ssrc"), scope, element: 0 }, changed, client);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(name: &str, uid: &str, wire: &[u8; 4], output: bool, source: Option<&[u8; 4]>) -> Sound {
        Sound { name: name.into(), uid: uid.into(), wire: *wire, input: !output, output, source: source.copied() }
    }

    #[test]
    fn prise_casque() {
        let apple = [
            sound("Haut-parleurs MacBook Air", "BuiltInSpeakerDevice", b"bltn", true, Some(b"ispk")),
            sound("Écouteurs externes", "BuiltInHeadphoneOutputDevice", b"bltn", true, Some(b"hdpn")),
            sound("Microphone externe", "BuiltInHeadphoneInputDevice", b"bltn", false, None),
            sound("Micro MacBook Air", "BuiltInMicrophoneDevice", b"bltn", false, Some(b"imic")),
        ];
        assert_eq!(jacks(&apple), [Jack { name: "Écouteurs externes".into(), input: false }, Jack { name: "Microphone externe".into(), input: true }]);
        assert_eq!(jacks(&apple[..1]), [], "rien de branché");
        assert_eq!(jacks(&[sound("Sortie intégrée", "AppleHDAEngineOutput:1B,0,1,1:0", b"bltn", true, Some(b"hdpn"))]).len(), 1, "Mac Intel");
    }

    #[test]
    fn casques_bluetooth() {
        let all = [
            sound("AirPods Pro", "aa-bb-cc-dd-ee-ff:output", b"blue", true, None),
            sound("AirPods Pro", "aa-bb-cc-dd-ee-ff:input", b"blue", false, None),
            sound("Enceinte USB", "AppleUSBAudioEngine:X", b"usb ", true, None),
        ];
        assert_eq!(bluetooth(&all), [("AA:BB:CC:DD:EE:FF".to_string(), "AirPods Pro".to_string())]);
        assert_eq!((address("12-34"), address("zz-bb-cc-dd-ee-ff"), address("aa-bb-cc-dd-ee-ff")), (String::new(), String::new(), "AA:BB:CC:DD:EE:FF".into()));
    }
}
