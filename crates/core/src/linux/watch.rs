//! Surveillance sans attente active : le noyau prévient lui-même à chaque changement.
//! - branchement ou débranchement de n'importe quel appareil, secteur, écran, connexion Bluetooth (« uevents ») ;
//! - câble réseau branché ou débranché, Wi‑Fi connecté (rtnetlink) ;
//! - prise jack (carte son) ;
//! - clé USB ouverte ou fermée par le bureau (liste des volumes).
//!
//! Un seul fil, endormi entre deux annonces.
use super::netlink::{attrs, messages, u32_at, Netlink, Received};
use super::sysfs::Root;
use super::{audio, power, storage};
pub use crate::live::Change;
use std::collections::HashMap;
use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};

/// Lance la surveillance. Le rappel doit rendre la main vite (le moteur se contente de programmer une collecte).
pub fn start(callback: impl Fn(Change) + Send + Sync + 'static) {
    let _ = std::thread::Builder::new().name("rustports-watch".into()).stack_size(256 * 1024).spawn(move || Watcher::new().run(callback));
}

struct Watcher {
    root: Root,
    uevents: Option<Netlink>,
    routes: Option<Netlink>,
    mounts: Option<File>,
    sound: Vec<(u32, OwnedFd)>,
    /// Derniers états connus : une annonce qui ne change rien n'intéresse personne
    power: Vec<(String, String)>,
    links: HashMap<u32, bool>,
    disks: Vec<String>,
}

/// Ce qu'une annonce du noyau demande de relire
#[derive(Debug, PartialEq)]
enum Notice {
    Device,
    Power,
    Network,
    Sound,
}

/// Annonce : « add@/devices/… », puis des lignes CLÉ=valeur, séparées par des zéros
fn notice(message: &[u8]) -> Option<Notice> {
    let text = String::from_utf8_lossy(message);
    let get = |key: &str| text.split('\0').find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    let (path, action) = (get("DEVPATH")?, get("ACTION")?);
    let comes_or_goes = matches!(action, "add" | "remove");
    match get("SUBSYSTEM")? {
        "usb" | "typec" | "thunderbolt" | "drm" | "bluetooth" => Some(Notice::Device),
        "block" if !path.contains("/virtual/") => Some(Notice::Device),
        // Souris ou clavier apparu derrière un récepteur sans fil déjà branché
        "input" if comes_or_goes && (path.contains("/usb") || path.contains("/uhid/")) => Some(Notice::Device),
        "power_supply" => Some(Notice::Power),
        "net" if comes_or_goes && !path.contains("/virtual/") => Some(Notice::Network),
        "sound" if comes_or_goes => Some(Notice::Sound),
        _ => None,
    }
}

/// Nom du réglage dont parle une annonce de la carte son (`snd_ctl_event`)
fn sound_control(event: &[u8]) -> String {
    audio::control_name(event.get(8..72).unwrap_or(&[]))
}
const SOUND_EVENT: usize = 72;

impl Watcher {
    fn new() -> Self {
        let root = Root::default();
        let mut w = Watcher {
            uevents: Netlink::open(libc::NETLINK_KOBJECT_UEVENT, 1, false),
            routes: Netlink::open(libc::NETLINK_ROUTE, libc::RTMGRP_LINK as u32, false),
            mounts: File::open("/proc/self/mountinfo").ok(),
            sound: vec![],
            power: power::state(&root),
            links: HashMap::new(),
            disks: disks(&root),
            root,
        };
        w.open_sound();
        w
    }

    /// S'abonne aux cartes son présentes, sans fermer celles déjà suivies
    fn open_sound(&mut self) {
        let cards = audio::cards(&self.root, |_| false);
        self.sound.retain(|(n, _)| cards.contains(n));
        for n in cards {
            if !self.sound.iter().any(|(m, _)| *m == n) {
                if let Some(fd) = audio::open(n).filter(|fd| audio::subscribe(fd.as_raw_fd())) {
                    self.sound.push((n, fd));
                }
            }
        }
    }

    fn run(mut self, callback: impl Fn(Change)) {
        loop {
            let mut fds: Vec<libc::pollfd> = Vec::new();
            let mut wait = |fd: RawFd, events: i16| fds.push(libc::pollfd { fd, events, revents: 0 });
            // Un descripteur négatif est ignoré : les positions restent fixes
            wait(self.uevents.as_ref().map_or(-1, Netlink::fd), libc::POLLIN);
            wait(self.routes.as_ref().map_or(-1, Netlink::fd), libc::POLLIN);
            wait(self.mounts.as_ref().map_or(-1, |f| f.as_raw_fd()), libc::POLLPRI);
            for (_, fd) in &self.sound {
                wait(fd.as_raw_fd(), libc::POLLIN);
            }
            if fds.iter().all(|f| f.fd < 0) {
                return; // rien à écouter (programme enfermé) : il reste la relecture périodique
            }
            if unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, -1) } < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return;
            }
            let mut changes: Vec<Change> = Vec::new();
            if fds[0].revents != 0 {
                self.read_uevents(&mut changes);
            }
            if fds[1].revents != 0 {
                self.read_routes(&mut changes);
            }
            if fds[2].revents & (libc::POLLPRI | libc::POLLERR) != 0 {
                let now = disks(&self.root);
                if now != self.disks {
                    self.disks = now;
                    changes.push(Change::Device);
                }
            }
            let ready: Vec<(usize, i16)> = fds[3..].iter().enumerate().filter(|(_, f)| f.revents != 0).map(|(i, f)| (i, f.revents)).collect();
            self.read_sound(&ready, &mut changes);
            changes.dedup();
            for c in changes {
                callback(c);
            }
        }
    }

    fn read_uevents(&mut self, changes: &mut Vec<Change>) {
        let mut buf = [0u8; 8192];
        let (mut power, mut sound) = (false, false);
        while let Some(s) = &self.uevents {
            match s.recv(&mut buf) {
                Received::Message(m) => match notice(m) {
                    Some(Notice::Device) => changes.push(Change::Device),
                    Some(Notice::Network) => changes.push(Change::Network),
                    Some(Notice::Power) => power = true,
                    Some(Notice::Sound) => sound = true,
                    None => {}
                },
                Received::Other => {}
                Received::Lost => {
                    changes.push(Change::Device);
                    (power, sound) = (true, true);
                }
                Received::Nothing => break,
            }
        }
        if sound {
            self.open_sound();
        }
        if power {
            let now = power::state(&self.root);
            if now != self.power {
                self.power = now;
                changes.push(Change::Power);
            }
        }
    }

    fn read_routes(&mut self, changes: &mut Vec<Change>) {
        let mut buf = [0u8; 16 * 1024];
        while let Some(s) = &self.routes {
            match s.recv(&mut buf) {
                Received::Message(m) => {
                    for (kind, body) in messages(m) {
                        let index = u32_at(body, 4);
                        if kind == libc::RTM_DELLINK {
                            if self.links.remove(&index).is_some() {
                                changes.push(Change::Network);
                            }
                        } else if kind == libc::RTM_NEWLINK {
                            // Vraies cartes seulement : les réseaux virtuels (conteneurs, VPN) vont et viennent sans cesse
                            let name = attrs(body.get(16..).unwrap_or(&[])).find(|(k, _)| *k == libc::IFLA_IFNAME).map(|(_, v)| String::from_utf8_lossy(v).trim_end_matches('\0').to_string()).unwrap_or_default();
                            if name.is_empty() || name.contains('/') || !self.root.path("sys/class/net").join(&name).join("device").exists() {
                                continue;
                            }
                            let up = u32_at(body, 8) & (libc::IFF_LOWER_UP as u32) != 0;
                            if self.links.insert(index, up) != Some(up) {
                                changes.push(Change::Network);
                            }
                        }
                    }
                }
                Received::Other => {}
                Received::Lost => changes.push(Change::Network),
                Received::Nothing => break,
            }
        }
    }

    fn read_sound(&mut self, ready: &[(usize, i16)], changes: &mut Vec<Change>) {
        let mut closed = Vec::new();
        for &(i, events) in ready {
            let mut buf = [0u8; SOUND_EVENT * 16];
            let mut plug = false;
            loop {
                let n = unsafe { libc::read(self.sound[i].1.as_raw_fd(), buf.as_mut_ptr() as *mut libc::c_void, buf.len()) };
                if n <= 0 {
                    break;
                }
                plug |= buf[..n as usize].chunks_exact(SOUND_EVENT).any(|e| sound_control(e).ends_with(" Jack"));
            }
            if plug {
                changes.push(Change::Audio);
            }
            if events & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                closed.push(self.sound[i].0); // carte retirée
            }
        }
        self.sound.retain(|(n, _)| !closed.contains(n));
    }
}

fn disks(root: &Root) -> Vec<String> {
    storage::mounted_disks(root).into_iter().filter(|m| !m.starts_with("/dev/loop")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uevent(action: &str, path: &str, subsystem: &str) -> Vec<u8> {
        format!("{action}@{path}\0ACTION={action}\0DEVPATH={path}\0SUBSYSTEM={subsystem}\0SEQNUM=1\0").into_bytes()
    }

    #[test]
    fn annonces_du_noyau() {
        let usb = "/devices/pci0000:00/0000:00:14.0/usb1/1-4";
        assert_eq!(notice(&uevent("add", usb, "usb")), Some(Notice::Device));
        assert_eq!(notice(&uevent("change", "/devices/pci0000:00/0000:00:02.0/drm/card1", "drm")), Some(Notice::Device));
        assert_eq!(notice(&uevent("change", "/devices/LNXSYSTM:00/PNP0C0A:00/power_supply/BAT0", "power_supply")), Some(Notice::Power));
        assert_eq!(notice(&uevent("add", &format!("{usb}/1-4:1.0/0003:046D:C52B.0004/input/input20"), "input")), Some(Notice::Device));
        assert_eq!(notice(&uevent("add", "/devices/virtual/input/input55", "input")), None, "clavier virtuel d'un logiciel");
        assert_eq!(notice(&uevent("add", "/devices/virtual/net/veth12", "net")), None, "réseau d'un conteneur");
        assert_eq!(notice(&uevent("change", "/devices/virtual/block/loop3", "block")), None);
        assert_eq!(notice(&uevent("add", "/module/usbhid", "module")), None);
        for bad in [&b""[..], b"add@/x", b"\0\0\0", b"SUBSYSTEM=usb\0", &[0xFF; 40]] {
            assert_eq!(notice(bad), None);
        }
    }

    #[test]
    fn annonce_de_la_carte_son() {
        let mut e = [0u8; SOUND_EVENT];
        e[24..38].copy_from_slice(b"Headphone Jack");
        assert_eq!(sound_control(&e), "Headphone Jack");
        assert_eq!(sound_control(&e[..10]), "");
    }

    #[test]
    fn demarre_sans_erreur() {
        start(|_| {});
    }
}
