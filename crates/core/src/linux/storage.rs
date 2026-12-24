//! Clés USB et disques externes : contenu, espace libre, éjection.
use super::sysfs::{find, names, natural, num, read, udev, Root};
use super::usb::{Topology, Usb};
use crate::live::EjectResult;
use std::collections::HashMap;
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;
use zbus::blocking::{connection::Builder, Connection};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

#[derive(Clone, Debug, Default)]
pub struct Volume {
    /// Dossier où il est ouvert
    pub mount: PathBuf,
    pub label: String,
    pub fs: String,
    pub size: f64,
    pub free: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Disk {
    /// « sdb »
    pub name: String,
    /// Appareil USB qui le porte (« 1-4.2 »)
    pub usb: String,
    pub size: f64,
    pub removable: bool,
    pub model: String,
    pub volumes: Vec<Volume>,
}

/// Un volume ouvert : fichier spécial, dossier, système de fichiers
struct Mount {
    dev: String,
    source: String,
    dir: PathBuf,
    fs: String,
}

/// Caractères protégés par le noyau (« \040 » pour une espace)
fn unescape(s: &str) -> PathBuf {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let octal = b.get(i + 1..i + 4).filter(|_| b[i] == b'\\').and_then(|d| u8::from_str_radix(std::str::from_utf8(d).ok()?, 8).ok());
        out.push(octal.unwrap_or(b[i]));
        i += if octal.is_some() { 4 } else { 1 };
    }
    PathBuf::from(std::ffi::OsString::from(std::ffi::OsStr::from_bytes(&out)))
}

fn mounts(root: &Root) -> Vec<Mount> {
    let text = fs::read(root.path("proc/self/mountinfo")).unwrap_or_default();
    String::from_utf8_lossy(&text)
        .lines()
        .filter_map(|l| {
            let (left, right) = l.split_once(" - ")?;
            let left: Vec<&str> = left.split(' ').collect();
            let mut right = right.split(' ');
            Some(Mount { dev: left.get(2)?.to_string(), dir: unescape(left.get(4)?), fs: right.next()?.to_string(), source: unescape(right.next()?).to_string_lossy().into_owned() })
        })
        .collect()
}

/// Volumes ouverts dont le contenu vient d'un vrai disque : ce qui change quand on ouvre ou ferme une clé
pub fn mounted_disks(root: &Root) -> Vec<String> {
    mounts(root).into_iter().filter(|m| m.source.starts_with("/dev/")).map(|m| format!("{} {}", m.source, m.dir.display())).collect()
}

pub fn disks(root: &Root, usb: &Topology) -> Vec<Disk> {
    let mut open: Option<Vec<Mount>> = None;
    let mut out = Vec::new();
    for (name, dir) in root.list("sys/block") {
        let Some(owner) = usb.owner(&dir) else { continue }; // disque interne ou virtuel
        let mounts = open.get_or_insert_with(|| mounts(root));
        let scsi = |f: &str| read(&dir.join("device"), f).unwrap_or_default();
        let (maker, model) = (scsi("vendor"), scsi("model"));
        // « SanDisk » + « Extreme » ; le modèle reprend parfois la marque, et « ATA » n'en est pas une
        let model = if maker == "ATA" || model.to_lowercase().starts_with(&maker.to_lowercase()) { model } else { format!("{maker} {model}").trim().to_string() };
        out.push(Disk {
            usb: owner.name.clone(),
            size: num(&dir, "size").unwrap_or(0) as f64 * 512.0,
            removable: num(&dir, "removable") == Some(1),
            model,
            volumes: blocks(&name, &dir).iter().filter_map(|(n, d)| volume(root, n, d, mounts)).collect(),
            name,
        });
    }
    out
}

/// Partitions d'un disque (ou le disque lui-même) et, si elles sont chiffrées, ce qu'elles contiennent
fn blocks(name: &str, dir: &Path) -> Vec<(String, PathBuf)> {
    let mut parts: Vec<(String, PathBuf)> = names(dir).into_iter().filter(|n| n.starts_with(name)).map(|n| (n.clone(), dir.join(n))).collect();
    parts.sort_by_key(|(n, _)| natural(n));
    parts.insert(0, (name.into(), dir.into()));
    let opened: Vec<(String, PathBuf)> = parts.iter().flat_map(|(_, d)| names(&d.join("holders")).into_iter().filter_map(|h| Some((h.clone(), fs::canonicalize(d.join("holders").join(h)).ok()?)))).collect();
    parts.extend(opened);
    parts
}

fn volume(root: &Root, name: &str, dir: &Path, mounts: &[Mount]) -> Option<Volume> {
    let dev = read(dir, "dev")?;
    // Certains systèmes de fichiers (btrfs, NTFS par FUSE) ont un numéro à eux : la source les trahit
    let source = format!("/dev/{name}");
    let m = mounts.iter().filter(|m| m.dev == dev || m.source == source).min_by_key(|m| m.dir.as_os_str().len())?;
    let known = udev(root, &format!("b{dev}"));
    let (size, free) = space(&root.path(&m.dir.to_string_lossy()));
    Some(Volume { mount: m.dir.clone(), label: find(&known, "ID_FS_LABEL_ENC").map(decode).unwrap_or_default(), fs: fs_name(find(&known, "ID_FS_TYPE").unwrap_or(&m.fs), find(&known, "ID_FS_VERSION")), size, free })
}
/// Nom d'usage d'un système de fichiers
fn fs_name(kind: &str, version: Option<&str>) -> String {
    match kind {
        "vfat" | "msdos" => version.filter(|v| v.starts_with("FAT")).unwrap_or("FAT").into(),
        "exfat" => "exFAT".into(),
        "ntfs" | "ntfs3" => "NTFS".into(),
        k => k.into(),
    }
}
/// Texte protégé par udev (« Mes\x20photos »)
fn decode(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = b.get(i..i + 4).filter(|w| w.starts_with(b"\\x")).and_then(|w| u8::from_str_radix(std::str::from_utf8(&w[2..]).ok()?, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 4 } else { 1 };
    }
    super::sysfs::clean(&String::from_utf8_lossy(&out))
}
fn space(dir: &Path) -> (f64, f64) {
    let Ok(path) = CString::new(dir.as_os_str().as_bytes()) else { return (0.0, 0.0) };
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut s) } != 0 {
        return (0.0, 0.0);
    }
    let unit = s.f_frsize as f64;
    (s.f_blocks as f64 * unit, s.f_bavail as f64 * unit)
}

// ------------------------------------------------------------------ éjection
const UDISKS: &str = "org.freedesktop.UDisks2";
/// Fermer un volume attend que tout y soit écrit : long pour une clé lente encore pleine de copies en attente
const FLUSH: Duration = Duration::from_secs(20 * 60);

/// Ce que l'éjection doit retrouver : le nom de l'appareil dans /sys, et de quoi vérifier que c'est bien lui
pub fn target(d: &Usb) -> String {
    format!("USB\\{}\\VID_{:04X}&PID_{:04X}\\{}", d.name, d.vid, d.pid, d.serial.as_deref().unwrap_or("").replace('\\', "_"))
}

/// Ferme les volumes d'un appareil USB puis l'arrête, par UDisks : le service qu'utilisent les bureaux, qui l'autorise à la
/// personne assise devant le PC sans mot de passe.
pub fn eject(root: &Root, id: &str) -> EjectResult {
    let gone = || EjectResult { code: EjectResult::GONE, ..Default::default() };
    let usb = Topology::read(root);
    let Some(device) = usb.devices.iter().find(|d| target(d) == id) else { return gone() };
    let disks: Vec<Disk> = disks(root, &usb).into_iter().filter(|d| d.usb == device.name).collect();
    if disks.is_empty() {
        return gone();
    }
    let refused = |code: u32| EjectResult { code, ..Default::default() };
    let Some(bus) = Builder::system().ok().and_then(|b| b.method_timeout(FLUSH).build().ok()) else { return refused(1) };
    for disk in &disks {
        let dir = root.path("sys/block").join(&disk.name);
        // Le contenu d'une partition chiffrée d'abord, puis la partition
        for (name, part) in blocks(&disk.name, &dir).into_iter().rev() {
            let crypt = name.starts_with("dm-");
            let open = mounts(root).into_iter().any(|m| read(&part, "dev").as_deref() == Some(&m.dev) || m.source == format!("/dev/{name}"));
            if open {
                if let Err(e) = call(&bus, &block_path(&name), "Filesystem", "Unmount") {
                    return busy(&e, &disk.volumes);
                }
            }
            if !crypt && !names(&part.join("holders")).is_empty() {
                let _ = call(&bus, &block_path(&name), "Encrypted", "Lock");
            }
        }
    }
    // Un seul arrêt suffit pour tout l'appareil, même s'il montre plusieurs disques (lecteur de cartes)
    let Some(drive) = property(&bus, &block_path(&disks[0].name), "Block", "Drive").and_then(|v| OwnedObjectPath::try_from(v).ok()).filter(|p| p.as_str() != "/") else { return EjectResult { ok: true, ..Default::default() } };
    let can = |p: &str| property(&bus, drive.as_str(), "Drive", p).and_then(|v| bool::try_from(v).ok()).unwrap_or(false);
    let method = if can("CanPowerOff") { "PowerOff" } else if can("Ejectable") { "Eject" } else { return EjectResult { ok: true, ..Default::default() } };
    match call(&bus, drive.as_str(), "Drive", method) {
        Ok(()) => EjectResult { ok: true, ..Default::default() },
        Err(e) => busy(&e, &disks.iter().flat_map(|d| d.volumes.clone()).collect::<Vec<_>>()),
    }
}

/// Nom d'un disque pour UDisks : « dm-0 » → « dm_2d0 »
fn block_path(name: &str) -> String {
    let mut p = String::from("/org/freedesktop/UDisks2/block_devices/");
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() { p.push(b as char) } else { p.push_str(&format!("_{b:02x}")) }
    }
    p
}
fn call(bus: &Connection, path: &str, interface: &str, method: &str) -> zbus::Result<()> {
    let options: HashMap<&str, Value> = HashMap::new();
    bus.call_method(Some(UDISKS), path, Some(format!("{UDISKS}.{interface}").as_str()), method, &(options,)).map(|_| ())
}
fn property(bus: &Connection, path: &str, interface: &str, name: &str) -> Option<OwnedValue> {
    let m = bus.call_method(Some(UDISKS), path, Some("org.freedesktop.DBus.Properties"), "Get", &(format!("{UDISKS}.{interface}"), name)).ok()?;
    m.body().deserialize::<OwnedValue>().ok()
}

/// Refus d'UDisks : le programme qui retient le disque, quand on peut le nommer
fn busy(e: &zbus::Error, volumes: &[Volume]) -> EjectResult {
    let in_use = matches!(e, zbus::Error::MethodError(name, _, _) if name.as_str().ends_with("DeviceBusy"));
    match (in_use, blocker(volumes)) {
        (_, Some(app)) => EjectResult { code: 23, veto: EjectResult::BUSY_APP, veto_name: app, ..Default::default() },
        (true, None) => EjectResult { code: 23, veto: EjectResult::BUSY_FILE, ..Default::default() },
        (false, None) => EjectResult { code: 1, ..Default::default() },
    }
}

/// Premier programme de l'utilisateur qui a un fichier ouvert, ou son dossier de travail, sur l'un de ces volumes
fn blocker(volumes: &[Volume]) -> Option<String> {
    let inside = |link: PathBuf| fs::read_link(link).is_ok_and(|t| volumes.iter().any(|v| !v.mount.as_os_str().is_empty() && t.starts_with(&v.mount)));
    names(Path::new("/proc")).into_iter().filter(|p| p.bytes().all(|b| b.is_ascii_digit())).find_map(|pid| {
        let p = Path::new("/proc").join(&pid);
        let holds = inside(p.join("cwd")) || inside(p.join("exe")) || names(&p.join("fd")).into_iter().any(|f| inside(p.join("fd").join(f)));
        if holds { read(&p, "comm") } else { None }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textes_proteges() {
        assert_eq!(unescape(r"/media/jean/Mes\040photos"), Path::new("/media/jean/Mes photos"));
        assert_eq!(unescape(r"/mnt/\999\04"), Path::new(r"/mnt/\999\04"), "séquence invalide laissée telle quelle");
        assert_eq!(decode(r"Cl\xc3\xa9\x20USB"), "Clé USB");
        assert_eq!(decode(r"\xZZ\x"), r"\xZZ\x");
        assert_eq!((block_path("sdb1"), block_path("dm-0")), ("/org/freedesktop/UDisks2/block_devices/sdb1".into(), "/org/freedesktop/UDisks2/block_devices/dm_2d0".into()));
        assert_eq!((fs_name("vfat", Some("FAT32")), fs_name("exfat", None), fs_name("ext4", Some("1.0"))), ("FAT32".into(), "exFAT".into(), "ext4".into()));
    }

    #[test]
    fn disque_deja_parti() {
        let r = eject(&Root::at("/nulle-part"), r"USB\1-1\VID_0781&PID_5581\X");
        assert_eq!((r.ok, r.code), (false, EjectResult::GONE));
    }
}
