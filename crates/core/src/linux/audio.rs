//! Prises jack du PC : la carte son dit elle-même si quelque chose y est branché.
use super::sysfs::{names, Root};
use std::ffi::CString;
use std::fs;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;

const LIST: libc::c_ulong = 0xC050_5510;
const READ: libc::c_ulong = 0xC4C8_5512;
const SUBSCRIBE: libc::c_ulong = 0xC004_5516;
const ID: usize = 64;
const VALUE: usize = 1224;

/// Prise où quelque chose est branché
#[derive(Clone, Debug, PartialEq)]
pub struct Jack {
    /// Nom que lui donne le pilote (« Headphone », « Headset Mic »…)
    pub name: String,
    pub input: bool,
}

/// Ouvre la commande d'une carte son, en lecture
pub fn open(card: u32) -> Option<OwnedFd> {
    let path = CString::new(format!("/dev/snd/controlC{card}")).ok()?;
    let fd = unsafe { libc::open(path.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC) };
    (fd >= 0).then(|| unsafe { OwnedFd::from_raw_fd(fd) })
}
/// Demande à être prévenu quand un réglage de la carte change, prises jack comprises
pub fn subscribe(fd: RawFd) -> bool {
    let mut on: libc::c_int = 1;
    unsafe { libc::ioctl(fd, SUBSCRIBE as _, &mut on) == 0 }
}

/// Cartes son du PC. Celle d'un appareil branché (`plugged`, d'après son dossier) n'en est pas une : elle est listée avec lui.
pub fn cards(root: &Root, plugged: impl Fn(&Path) -> bool) -> Vec<u32> {
    let mut out: Vec<u32> = names(&root.path("sys/class/sound")).iter().filter_map(|n| n.strip_prefix("card")?.parse().ok()).collect();
    out.sort_unstable();
    out.retain(|n| !fs::canonicalize(root.path("sys/class/sound").join(format!("card{n}"))).is_ok_and(|d| plugged(&d)));
    out
}

/// Sens d'une prise, d'après le nom que lui donne le pilote ; rien pour les sorties HDMI et ce qui est soudé
fn role(control: &str) -> Option<bool> {
    let name = control.strip_suffix(" Jack")?;
    let has = |w: &str| name.contains(w);
    if has("Phantom") || has("HDMI") || has("DP") || has("Internal") {
        None
    } else if has("Headphone") || has("Line Out") || has("Speaker") {
        Some(false)
    } else if has("Mic") || has("Line") {
        Some(true)
    } else {
        has("Headset").then_some(false)
    }
}

/// Tout ce que les cartes son appellent « Jack », et son état
pub fn jacks(cards: &[u32]) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for fd in cards.iter().filter_map(|&c| open(c)) {
        let list = controls(fd.as_raw_fd()).into_iter().filter(|(_, n)| n.ends_with(" Jack"));
        out.extend(list.map(|(id, name)| (name, is_on(fd.as_raw_fd(), &id))));
    }
    out
}
/// Vraies prises, où quelque chose est branché
pub fn plugged(jacks: &[(String, bool)]) -> Vec<Jack> {
    let mut out: Vec<Jack> = Vec::new();
    for (name, _) in jacks.iter().filter(|(_, on)| *on) {
        let Some(input) = role(name) else { continue };
        let jack = Jack { name: name.trim_end_matches(" Jack").into(), input };
        if !out.contains(&jack) {
            out.push(jack);
        }
    }
    out
}

/// Réglages d'une carte son : identifiant (tel que le noyau l'attend) et nom
fn controls(fd: RawFd) -> Vec<([u8; ID], String)> {
    #[repr(C)]
    struct List {
        offset: u32,
        space: u32,
        used: u32,
        count: u32,
        pids: u64,
        reserved: [u8; 56],
    }
    let mut list = List { offset: 0, space: 0, used: 0, count: 0, pids: 0, reserved: [0; 56] };
    if unsafe { libc::ioctl(fd, LIST as _, &mut list) } != 0 {
        return vec![];
    }
    let mut ids = vec![[0u8; ID]; list.count.min(4096) as usize];
    list = List { space: ids.len() as u32, pids: ids.as_mut_ptr() as u64, ..list };
    if unsafe { libc::ioctl(fd, LIST as _, &mut list) } != 0 {
        return vec![];
    }
    ids.truncate(list.used as usize);
    ids.into_iter().map(|id| (id, control_name(&id))).filter(|(id, _)| id[4..8] == [0; 4]).collect() // interface « carte »
}
/// Nom d'un réglage dans son identifiant (`snd_ctl_elem_id`)
pub fn control_name(id: &[u8]) -> String {
    let name = id.get(16..60).unwrap_or(&[]);
    String::from_utf8_lossy(&name[..name.iter().position(|&c| c == 0).unwrap_or(name.len())]).into_owned()
}
fn is_on(fd: RawFd, id: &[u8; ID]) -> bool {
    let mut value = [0u64; VALUE / 8]; // aligné comme la structure du noyau
    unsafe { std::ptr::copy_nonoverlapping(id.as_ptr(), value.as_mut_ptr() as *mut u8, ID) };
    unsafe { libc::ioctl(fd, READ as _, value.as_mut_ptr()) == 0 && value[72 / 8] != 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prises_occupees() {
        let list = [("Headphone Jack", true), ("Headset Mic Jack", true), ("Mic Jack", false), ("HDMI/DP,pcm=3 Jack", true), ("Speaker Phantom Jack", true)].map(|(n, on)| (n.to_string(), on));
        assert_eq!(plugged(&list), [Jack { name: "Headphone".into(), input: false }, Jack { name: "Headset Mic".into(), input: true }]);
    }

    #[test]
    fn sens_des_prises() {
        let r = |n: &str| role(n);
        assert_eq!((r("Headphone Jack"), r("Front Headphone Jack"), r("Line Out Front Jack")), (Some(false), Some(false), Some(false)));
        assert_eq!((r("Headset Mic Jack"), r("Rear Mic Jack"), r("Line Jack")), (Some(true), Some(true), Some(true)));
        assert_eq!((r("HDMI/DP,pcm=3 Jack"), r("Speaker Phantom Jack"), r("Internal Mic Jack"), r("Master Playback Volume")), (None, None, None, None));
    }
}
