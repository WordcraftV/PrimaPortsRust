//! Appels à CoreFoundation et à IOKit, traduits en valeurs Rust ordinaires. Aucun programme lancé, aucun droit particulier.
use super::registry::{Node, Prop, Props, Registry, Step, Want};
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};

pub type Ref = *const c_void;
type Index = isize;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: Ref);
    fn CFRetain(cf: Ref) -> Ref;
    fn CFGetTypeID(cf: Ref) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFStringCreateWithBytes(alloc: Ref, bytes: *const u8, len: Index, encoding: u32, external: u8) -> Ref;
    fn CFStringGetLength(s: Ref) -> Index;
    fn CFStringGetMaximumSizeForEncoding(len: Index, encoding: u32) -> Index;
    fn CFStringGetCString(s: Ref, buf: *mut c_char, size: Index, encoding: u32) -> u8;
    fn CFNumberGetTypeID() -> usize;
    fn CFNumberIsFloatType(n: Ref) -> u8;
    fn CFNumberGetValue(n: Ref, kind: Index, out: *mut c_void) -> u8;
    fn CFBooleanGetTypeID() -> usize;
    fn CFBooleanGetValue(b: Ref) -> u8;
    fn CFDataGetTypeID() -> usize;
    fn CFDataGetLength(d: Ref) -> Index;
    fn CFDataGetBytePtr(d: Ref) -> *const u8;
    fn CFArrayGetTypeID() -> usize;
    fn CFArrayGetCount(a: Ref) -> Index;
    fn CFArrayGetValueAtIndex(a: Ref, i: Index) -> Ref;
    fn CFSetGetTypeID() -> usize;
    fn CFSetGetCount(s: Ref) -> Index;
    fn CFSetGetValues(s: Ref, values: *mut Ref);
    fn CFDictionaryGetTypeID() -> usize;
    fn CFDictionaryGetCount(d: Ref) -> Index;
    fn CFDictionaryGetKeysAndValues(d: Ref, keys: *mut Ref, values: *mut Ref);
}

const UTF8: u32 = 0x0800_0100;
const SINT64: Index = 4;
const FLOAT64: Index = 6;

/// Objet d'Apple dont nous sommes responsables : rendu au système quand il ne sert plus
pub struct Owned(Ref);
impl Owned {
    /// Prend la responsabilité d'un objet reçu (« Create » ou « Copy » dans le nom de la fonction) ; rien s'il est nul
    pub fn new(cf: Ref) -> Option<Owned> {
        (!cf.is_null()).then_some(Owned(cf))
    }
    pub fn text(s: &str) -> Owned {
        Owned(unsafe { CFStringCreateWithBytes(std::ptr::null(), s.as_ptr(), s.len() as Index, UTF8, 0) })
    }
    pub fn get(&self) -> Ref {
        self.0
    }
    pub fn prop(&self) -> Option<Prop> {
        unsafe { prop(self.0, 0) }
    }
}
impl Clone for Owned {
    fn clone(&self) -> Self {
        Owned(unsafe { CFRetain(self.0) })
    }
}
impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) }
        }
    }
}

/// Valeur d'un objet d'Apple encore vivant ; rien pour un type sans intérêt ici (date, adresse…)
pub unsafe fn prop(cf: Ref, depth: u32) -> Option<Prop> {
    if cf.is_null() || depth > 8 {
        return None;
    }
    let kind = CFGetTypeID(cf);
    Some(if kind == CFStringGetTypeID() {
        Prop::Text(string(cf)?)
    } else if kind == CFNumberGetTypeID() {
        if CFNumberIsFloatType(cf) != 0 {
            let mut f = 0f64;
            CFNumberGetValue(cf, FLOAT64, &mut f as *mut _ as *mut c_void);
            Prop::Real(f)
        } else {
            let mut n = 0i64;
            CFNumberGetValue(cf, SINT64, &mut n as *mut _ as *mut c_void);
            Prop::Int(n)
        }
    } else if kind == CFBooleanGetTypeID() {
        Prop::Bool(CFBooleanGetValue(cf) != 0)
    } else if kind == CFDataGetTypeID() {
        let (len, ptr) = (CFDataGetLength(cf), CFDataGetBytePtr(cf));
        Prop::Data(if ptr.is_null() || len <= 0 { vec![] } else { std::slice::from_raw_parts(ptr, (len as usize).min(4096)).to_vec() })
    } else if kind == CFArrayGetTypeID() {
        Prop::List((0..CFArrayGetCount(cf).min(256)).filter_map(|i| prop(CFArrayGetValueAtIndex(cf, i), depth + 1)).collect())
    } else if kind == CFSetGetTypeID() {
        let mut items: Vec<Ref> = vec![std::ptr::null(); CFSetGetCount(cf).max(0) as usize];
        CFSetGetValues(cf, items.as_mut_ptr());
        Prop::List(items.into_iter().filter_map(|v| prop(v, depth + 1)).collect())
    } else if kind == CFDictionaryGetTypeID() {
        let n = CFDictionaryGetCount(cf).max(0) as usize;
        let (mut keys, mut values): (Vec<Ref>, Vec<Ref>) = (vec![std::ptr::null(); n], vec![std::ptr::null(); n]);
        CFDictionaryGetKeysAndValues(cf, keys.as_mut_ptr(), values.as_mut_ptr());
        let pair = |(k, v): (Ref, Ref)| if !k.is_null() && CFGetTypeID(k) == CFStringGetTypeID() { Some((string(k)?, prop(v, depth + 1)?)) } else { None };
        Prop::Dict(Props(keys.into_iter().zip(values).filter_map(pair).collect()))
    } else {
        return None;
    })
}

unsafe fn string(s: Ref) -> Option<String> {
    let size = CFStringGetMaximumSizeForEncoding(CFStringGetLength(s), UTF8) + 1;
    let mut buf = vec![0u8; size.max(1) as usize];
    if CFStringGetCString(s, buf.as_mut_ptr() as *mut c_char, size, UTF8) == 0 {
        return None;
    }
    buf.truncate(buf.iter().position(|&c| c == 0).unwrap_or(buf.len()));
    String::from_utf8(buf).ok()
}

// ------------------------------------------------------------------ IOKit
type Object = u32;
type Name = [c_char; 128];

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    pub fn IOServiceMatching(name: *const c_char) -> Ref;
    fn IOServiceGetMatchingServices(port: u32, matching: Ref, existing: *mut Object) -> i32;
    pub fn IOIteratorNext(iterator: Object) -> Object;
    pub fn IOObjectRelease(object: Object) -> i32;
    fn IOObjectGetClass(object: Object, name: *mut c_char) -> i32;
    fn IORegistryEntryGetName(entry: Object, name: *mut c_char) -> i32;
    fn IORegistryEntryGetRegistryEntryID(entry: Object, id: *mut u64) -> i32;
    fn IORegistryEntryGetParentEntry(entry: Object, plane: *const c_char, parent: *mut Object) -> i32;
    fn IORegistryEntryCreateCFProperties(entry: Object, props: *mut Ref, alloc: Ref, options: u32) -> i32;
    fn IORegistryEntryCreateCFProperty(entry: Object, key: Ref, alloc: Ref, options: u32) -> Ref;
    fn IORegistryEntrySearchCFProperty(entry: Object, plane: *const c_char, key: Ref, alloc: Ref, options: u32) -> Ref;
    fn IORegistryEntryFromPath(port: u32, path: *const c_char) -> Object;
}

const SERVICE: *const c_char = c"IOService".as_ptr();
/// Chercher aussi chez les parents, jusqu'à la racine
const UPWARDS: u32 = 1 | 2;

/// Élément du registre, rendu au système quand il ne sert plus
pub struct Entry(Object);
impl Drop for Entry {
    fn drop(&mut self) {
        unsafe { IOObjectRelease(self.0) };
    }
}
impl Entry {
    /// Élément désigné par son chemin (« IODeviceTree:/product »)
    pub fn at(path: &str) -> Option<Entry> {
        let path = CString::new(path).ok()?;
        let e = unsafe { IORegistryEntryFromPath(0, path.as_ptr()) };
        (e != 0).then_some(Entry(e))
    }
    fn id(&self) -> u64 {
        let mut id = 0;
        unsafe { IORegistryEntryGetRegistryEntryID(self.0, &mut id) };
        id
    }
    fn label(&self, read: unsafe extern "C" fn(Object, *mut c_char) -> i32) -> String {
        let mut name: Name = [0; 128];
        if unsafe { read(self.0, name.as_mut_ptr()) } != 0 {
            return String::new();
        }
        name[127] = 0;
        unsafe { CStr::from_ptr(name.as_ptr()) }.to_string_lossy().into_owned()
    }
    fn parent(&self) -> Option<Entry> {
        let mut p = 0;
        (unsafe { IORegistryEntryGetParentEntry(self.0, SERVICE, &mut p) } == 0 && p != 0).then_some(Entry(p))
    }
    pub fn get(&self, key: &str) -> Option<Prop> {
        let key = Owned::text(key);
        Owned::new(unsafe { IORegistryEntryCreateCFProperty(self.0, key.get(), std::ptr::null(), 0) })?.prop()
    }
    fn search_up(&self, key: &str) -> Option<Prop> {
        let key = Owned::text(key);
        Owned::new(unsafe { IORegistryEntrySearchCFProperty(self.0, SERVICE, key.get(), std::ptr::null(), UPWARDS) })?.prop()
    }
    fn props(&self, keys: &[&str]) -> Props {
        if !keys.is_empty() {
            return Props(keys.iter().filter_map(|k| Some((k.to_string(), self.get(k)?))).collect());
        }
        let mut all: Ref = std::ptr::null();
        unsafe { IORegistryEntryCreateCFProperties(self.0, &mut all, std::ptr::null(), 0) };
        match Owned::new(all).and_then(|d| d.prop()) {
            Some(Prop::Dict(p)) => p,
            _ => Props::default(),
        }
    }
}

/// Éléments en service d'une classe, et de celles qui en dérivent
pub fn entries(class: &str) -> Vec<Entry> {
    let Ok(class) = CString::new(class) else { return vec![] };
    let mut iterator = 0;
    // Le dictionnaire de recherche est rendu au système par la fonction elle-même
    if unsafe { IOServiceGetMatchingServices(0, IOServiceMatching(class.as_ptr()), &mut iterator) } != 0 || iterator == 0 {
        return vec![];
    }
    let list = Entry(iterator);
    std::iter::from_fn(|| Some(unsafe { IOIteratorNext(list.0) }).filter(|e| *e != 0).map(Entry)).take(1024).collect()
}

/// Photo des éléments demandés, et du chemin de chacun jusqu'à la racine
pub fn photograph(wants: &'static [Want]) -> Registry {
    let mut r = Registry::default();
    for w in wants {
        for e in entries(w.class) {
            let mut props = e.props(w.own);
            for key in w.up {
                if props.get(key).is_none() {
                    props.0.extend(e.search_up(key).map(|v| (key.to_string(), v)));
                }
            }
            let parent = e.parent();
            r.nodes.push(Node { id: e.id(), of: w.class, class: e.label(IOObjectGetClass), name: e.label(IORegistryEntryGetName), props, parent: parent.as_ref().map(Entry::id) });
            climb(&mut r.steps, parent);
        }
    }
    r
}
/// Remonte vers la racine, en s'arrêtant dès qu'on rejoint un chemin déjà connu
fn climb(steps: &mut HashMap<u64, Step>, mut next: Option<Entry>) {
    while let Some(e) = next {
        let id = e.id();
        if steps.contains_key(&id) {
            return;
        }
        let parent = e.parent();
        steps.insert(id, Step { class: e.label(IOObjectGetClass), name: e.label(IORegistryEntryGetName), parent: parent.as_ref().map(Entry::id) });
        next = parent;
    }
}
