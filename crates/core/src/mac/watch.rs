//! Surveillance sans attente active : macOS prévient lui-même à chaque changement.
//! - appareil USB, prise, chargeur ou image qui arrive ou part (registre) ;
//! - écran branché ou réglé autrement (CoreGraphics), casque (CoreAudio) ;
//! - secteur et batterie, câble réseau et Wi‑Fi, volume ouvert ou fermé.
//!
//! Un seul fil, endormi dans sa boucle entre deux annonces.
use super::sys::{self, Owned, Ref};
use super::{display, power, sockets, sound, storage, thunderbolt, usb, WANTS_POWER};
pub use crate::live::Change;
use std::ffi::{c_char, c_void, CString};
use std::sync::Mutex;

type Callback = Box<dyn Fn(Change) + Send + Sync>;
type OnMatch = unsafe extern "C" fn(context: *mut c_void, iterator: u32);
type OnPower = unsafe extern "C" fn(context: *mut c_void);
type OnStore = unsafe extern "C" fn(store: Ref, keys: Ref, info: *mut c_void);

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IONotificationPortCreate(main: u32) -> *mut c_void;
    fn IONotificationPortGetRunLoopSource(port: *mut c_void) -> Ref;
    fn IOServiceAddMatchingNotification(port: *mut c_void, kind: *const c_char, matching: Ref, callback: OnMatch, context: *mut c_void, iterator: *mut u32) -> i32;
    fn IOPSNotificationCreateRunLoopSource(callback: OnPower, context: *mut c_void) -> Ref;
}
#[repr(C)]
struct StoreContext {
    version: isize,
    info: *mut c_void,
    retain: Ref,
    release: Ref,
    describe: Ref,
}
#[link(name = "SystemConfiguration", kind = "framework")]
extern "C" {
    fn SCDynamicStoreCreate(alloc: Ref, name: Ref, callback: OnStore, context: *const StoreContext) -> Ref;
    fn SCDynamicStoreSetNotificationKeys(store: Ref, keys: Ref, patterns: Ref) -> u8;
    fn SCDynamicStoreCreateRunLoopSource(alloc: Ref, store: Ref, order: isize) -> Ref;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRunLoopGetCurrent() -> Ref;
    fn CFRunLoopAddSource(run_loop: Ref, source: Ref, mode: Ref);
    fn CFRunLoopRun();
    fn CFArrayCreate(alloc: Ref, values: *const Ref, count: isize, callbacks: *const c_void) -> Ref;
    static kCFRunLoopDefaultMode: Ref;
    static kCFTypeArrayCallBacks: c_void;
}

/// Lance la surveillance. Le rappel doit rendre la main vite (le moteur se contente de programmer une collecte). Les abonnements
/// durent autant que le programme : ce qu'ils désignent n'est donc jamais rendu.
pub fn start(callback: impl Fn(Change) + Send + Sync + 'static) {
    let shared: &'static Callback = Box::leak(Box::new(Box::new(callback) as Callback));
    let _ = std::thread::Builder::new().name("rustports-watch".into()).stack_size(512 * 1024).spawn(move || run(shared));
}

fn run(callback: &'static Callback) {
    let context = callback as *const Callback as *mut c_void;
    unsafe {
        let here = CFRunLoopGetCurrent();
        let add = |source: Ref| {
            if !source.is_null() {
                CFRunLoopAddSource(here, source, kCFRunLoopDefaultMode);
            }
        };
        // Ce qui arrive et ce qui part. Les annonces commencent une fois lu ce qui est déjà là
        let port = IONotificationPortCreate(0);
        if !port.is_null() {
            add(IONotificationPortGetRunLoopSource(port));
            for class in [usb::DEVICE, sockets::TRANSPORT, sockets::SOURCE, thunderbolt::SWITCH, usb::HID] {
                for kind in [c"IOServiceMatched", c"IOServiceTerminate"] {
                    let Ok(name) = CString::new(class) else { continue };
                    let mut iterator = 0;
                    if IOServiceAddMatchingNotification(port, kind.as_ptr(), sys::IOServiceMatching(name.as_ptr()), on_match, context, &mut iterator) == 0 {
                        drain(iterator);
                    }
                }
            }
        }
        add(IOPSNotificationCreateRunLoopSource(on_power, context));
        // Câble réseau branché ou débranché, Wi‑Fi connecté
        let store = SCDynamicStoreCreate(std::ptr::null(), Owned::text("RustPorts").get(), on_network, &StoreContext { version: 0, info: context, retain: std::ptr::null(), release: std::ptr::null(), describe: std::ptr::null() });
        if !store.is_null() {
            let pattern = Owned::text("State:/Network/Interface/[^/]+/(Link|AirPort)");
            let list = CFArrayCreate(std::ptr::null(), &pattern.get(), 1, &kCFTypeArrayCallBacks as *const _ as *const c_void);
            SCDynamicStoreSetNotificationKeys(store, std::ptr::null(), list);
            add(SCDynamicStoreCreateRunLoopSource(std::ptr::null(), store, 0));
        }
        storage::on_change(move || callback(Change::Device));
        display::on_change(on_display, context);
        sound::on_change(move || callback(Change::Audio));
        CFRunLoopRun();
    }
}

/// Une annonce ne revient qu'une fois sa liste lue jusqu'au bout
unsafe fn drain(iterator: u32) {
    loop {
        let e = sys::IOIteratorNext(iterator);
        if e == 0 {
            return;
        }
        sys::IOObjectRelease(e);
    }
}
unsafe fn tell(context: *mut c_void, change: Change) {
    (*(context as *const Callback))(change);
}
unsafe extern "C" fn on_match(context: *mut c_void, iterator: u32) {
    drain(iterator);
    tell(context, Change::Device);
}
unsafe extern "C" fn on_display(_: u32, flags: u32, context: *mut c_void) {
    const BEGIN: u32 = 1; // annoncé deux fois : avant, puis après le changement
    if flags & BEGIN == 0 {
        tell(context, Change::Device);
    }
}
unsafe extern "C" fn on_network(_: Ref, _: Ref, info: *mut c_void) {
    tell(info, Change::Network);
}
/// macOS signale aussi chaque pour cent de batterie : seul le chargeur intéresse
unsafe extern "C" fn on_power(context: *mut c_void) {
    static LAST: Mutex<Option<(bool, bool, i64)>> = Mutex::new(None);
    let now = power::state(&power::read(&sys::photograph(WANTS_POWER)));
    let before = LAST.lock().unwrap_or_else(|e| e.into_inner()).replace(now);
    if before.is_some_and(|b| b != now) || before.is_none() {
        tell(context, Change::Power);
    }
}
