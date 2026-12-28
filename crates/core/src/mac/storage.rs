//! Clés USB, disques externes et cartes SD : contenu, espace libre, éjection.
use super::registry::{Node, Registry};
use std::path::PathBuf;

pub const MEDIA: &str = "IOMedia";

/// Volume ouvert
#[derive(Clone, Debug, Default)]
pub struct Mount {
    /// « disk4s1 »
    pub device: String,
    pub dir: PathBuf,
    pub fs: String,
    pub size: f64,
    pub free: f64,
}

/// Façon dont un disque est relié au Mac
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    Usb,
    SdCard,
    Thunderbolt,
}

#[derive(Clone, Debug)]
pub struct Disk {
    /// Numéro du disque dans le registre, propre à chaque branchement
    pub id: u64,
    /// « disk4 »
    pub name: String,
    pub wire: Wire,
    pub size: f64,
    pub removable: bool,
    pub model: String,
    pub volumes: Vec<Mount>,
}

/// Nom d'usage d'un système de fichiers
fn fs_name(kind: &str) -> String {
    match kind {
        "msdos" => "FAT32".into(),
        "exfat" => "exFAT".into(),
        "apfs" => "APFS".into(),
        "hfs" => "HFS+".into(),
        "ntfs" => "NTFS".into(),
        k => k.into(),
    }
}

/// Disques branchés par l'utilisateur, avec l'élément du registre qui les décrit : ni disque interne, ni image disque
pub fn disks<'a>(r: &'a Registry, mounts: &[Mount]) -> Vec<(&'a Node, Disk)> {
    let is_media = |id: u64| r.all(MEDIA).any(|m| m.id == id);
    r.all(MEDIA)
        .filter(|n| n.props.yes("Whole") && r.owner(n, &is_media).is_none()) // un disque contenu dans un autre (APFS) n'en est pas un
        .filter_map(|n| {
            let link = n.props.dict("Protocol Characteristics")?;
            let outside = link.text("Physical Interconnect Location").is_some_and(|l| l == "External");
            let wire = match link.text("Physical Interconnect")?.as_str() {
                "USB" => Wire::Usb,
                "Secure Digital" => Wire::SdCard,
                "PCI-Express" | "PCI" | "Apple Fabric" | "Thunderbolt" | "SATA" if outside => Wire::Thunderbolt,
                _ => return None,
            };
            let what = n.props.dict("Device Characteristics");
            let (maker, model) = what.map_or((String::new(), String::new()), |w| (w.text("Vendor Name").unwrap_or_default(), w.text("Product Name").unwrap_or_default()));
            // « SanDisk » + « Extreme » ; le modèle reprend parfois la marque
            let model = if maker.is_empty() || maker == "Generic" || model.to_lowercase().starts_with(&maker.to_lowercase()) { model } else { format!("{maker} {model}").trim().to_string() };
            // Les volumes APFS sont dans un disque que macOS fabrique : le registre dit de quel vrai disque il vient
            let own = |device: &str| r.all(MEDIA).find(|m| m.props.text("BSD Name").as_deref() == Some(device)).is_some_and(|m| m.id == n.id || r.above(m).contains(&n.id));
            Some((
                n,
                Disk {
                    id: n.id,
                    name: n.props.text("BSD Name")?,
                    wire,
                    size: n.props.int("Size").unwrap_or(0).max(0) as f64,
                    removable: n.props.yes("Removable"),
                    model,
                    volumes: mounts.iter().filter(|m| own(&m.device)).map(|m| Mount { fs: fs_name(&m.fs), ..m.clone() }).collect(),
                },
            ))
        })
        .collect()
}

/// Ce que l'éjection doit retrouver : le disque, et le numéro qui prouve que c'est toujours lui
pub fn target(d: &Disk) -> String {
    format!("{}|{}", d.name, d.id)
}

#[cfg(target_os = "macos")]
pub use real::{eject, mounts, on_change};

#[cfg(target_os = "macos")]
mod real {
    use super::super::sys::{self, Owned, Ref};
    use super::super::WANTS_DISKS;
    use super::{disks, target, Disk, Mount, MEDIA};
    use crate::live::EjectResult;
    use crate::names::clean;
    use std::cell::RefCell;
    use std::collections::HashSet;
    use std::ffi::{c_char, c_int, c_void, CStr, CString, OsStr};
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;
    use std::time::{Duration, Instant};

    type Done = unsafe extern "C" fn(disk: Ref, dissenter: Ref, context: *mut c_void);
    type Seen = unsafe extern "C" fn(disk: Ref, context: *mut c_void);
    type Edited = unsafe extern "C" fn(disk: Ref, keys: Ref, context: *mut c_void);
    #[link(name = "DiskArbitration", kind = "framework")]
    extern "C" {
        fn DASessionCreate(alloc: Ref) -> Ref;
        fn DASessionScheduleWithRunLoop(session: Ref, run_loop: Ref, mode: Ref);
        fn DASessionUnscheduleFromRunLoop(session: Ref, run_loop: Ref, mode: Ref);
        fn DADiskCreateFromBSDName(alloc: Ref, session: Ref, name: *const c_char) -> Ref;
        fn DADiskUnmount(disk: Ref, options: u32, callback: Done, context: *mut c_void);
        fn DADiskEject(disk: Ref, options: u32, callback: Done, context: *mut c_void);
        fn DADiskGetBSDName(disk: Ref) -> *const c_char;
        fn DADissenterGetStatus(dissenter: Ref) -> i32;
        fn DARegisterDiskAppearedCallback(session: Ref, matching: Ref, callback: Seen, context: *mut c_void);
        fn DARegisterDiskDisappearedCallback(session: Ref, matching: Ref, callback: Seen, context: *mut c_void);
        fn DARegisterDiskDescriptionChangedCallback(session: Ref, matching: Ref, watch: Ref, callback: Edited, context: *mut c_void);
        static kDADiskDescriptionWatchVolumePath: Ref;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRunLoopGetCurrent() -> Ref;
        fn CFRunLoopRunInMode(mode: Ref, seconds: f64, one: u8) -> i32;
        static kCFRunLoopDefaultMode: Ref;
    }
    extern "C" {
        fn proc_listpidspath(kind: u32, info: u32, path: *const c_char, flags: u32, buffer: *mut c_void, size: c_int) -> c_int;
    }

    /// Fermer un volume attend que tout y soit écrit : long pour une clé lente encore pleine de copies en attente
    const FLUSH: Duration = Duration::from_secs(20 * 60);
    /// Un programme s'en sert encore (kDAReturnBusy)
    const BUSY: i32 = 0xF8DA_0002u32 as i32;

    pub fn mounts() -> Vec<Mount> {
        unsafe {
            let n = libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT);
            if n <= 0 {
                return vec![];
            }
            let mut list: Vec<libc::statfs> = vec![std::mem::zeroed(); n as usize + 8];
            let size = (list.len() * std::mem::size_of::<libc::statfs>()) as c_int;
            let n = libc::getfsstat(list.as_mut_ptr(), size, libc::MNT_NOWAIT);
            list.truncate(n.max(0) as usize);
            list.iter()
                .filter_map(|m| {
                    let from = CStr::from_ptr(m.f_mntfromname.as_ptr()).to_string_lossy().into_owned();
                    let unit = m.f_bsize as f64;
                    Some(Mount {
                        device: from.strip_prefix("/dev/")?.to_string(),
                        dir: Path::new(OsStr::from_bytes(CStr::from_ptr(m.f_mntonname.as_ptr()).to_bytes())).into(),
                        fs: clean(&CStr::from_ptr(m.f_fstypename.as_ptr()).to_string_lossy()),
                        size: m.f_blocks as f64 * unit,
                        free: m.f_bavail as f64 * unit,
                    })
                })
                .collect()
        }
    }

    /// Réponse de macOS à une demande : rien tant qu'il ne l'a pas donnée
    unsafe extern "C" fn answered(_: Ref, dissenter: Ref, context: *mut c_void) {
        *(context as *mut Option<i32>) = Some(if dissenter.is_null() { 0 } else { DADissenterGetStatus(dissenter) });
    }

    /// Discussion avec le service des disques, limitée à ce fil et à la durée d'une éjection
    struct Session(Owned);
    impl Session {
        fn open() -> Option<Session> {
            let s = Owned::new(unsafe { DASessionCreate(std::ptr::null()) })?;
            unsafe { DASessionScheduleWithRunLoop(s.get(), CFRunLoopGetCurrent(), kCFRunLoopDefaultMode) };
            Some(Session(s))
        }
        /// Demande une action sur un disque et attend la réponse : 0 si elle est faite
        fn ask(&self, name: &str, action: unsafe extern "C" fn(Ref, u32, Done, *mut c_void), wait: Duration) -> i32 {
            let Some(disk) = CString::new(name).ok().and_then(|n| Owned::new(unsafe { DADiskCreateFromBSDName(std::ptr::null(), self.0.get(), n.as_ptr()) })) else { return 0 }; // déjà parti
            // Gardé par macOS jusqu'à sa réponse, même si nous n'attendons plus
            let answer: *mut Option<i32> = Box::into_raw(Box::new(None));
            let until = Instant::now() + wait;
            unsafe {
                action(disk.get(), 0, answered, answer as *mut c_void);
                while (*answer).is_none() && Instant::now() < until {
                    CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.5, 1);
                }
                match *answer {
                    Some(code) => {
                        drop(Box::from_raw(answer));
                        code
                    }
                    None => -1,
                }
            }
        }
    }
    impl Drop for Session {
        fn drop(&mut self) {
            unsafe { DASessionUnscheduleFromRunLoop(self.0.get(), CFRunLoopGetCurrent(), kCFRunLoopDefaultMode) };
        }
    }

    /// Ferme les volumes d'un disque puis l'éjecte, comme le Finder. Peut durer plusieurs minutes : tout ce qui attend d'être
    /// écrit sur la clé l'est d'abord.
    pub fn eject(id: &str) -> EjectResult {
        let registry = sys::photograph(WANTS_DISKS);
        let gone = EjectResult { code: EjectResult::GONE, ..Default::default() };
        let Some((_, disk)) = disks(&registry, &mounts()).into_iter().find(|(_, d)| target(d) == id) else { return gone };
        eject_disk(&disk)
    }
    fn eject_disk(disk: &Disk) -> EjectResult {
        let Some(session) = Session::open() else { return EjectResult { code: 1, ..Default::default() } };
        for v in &disk.volumes {
            let code = session.ask(&v.device, DADiskUnmount, FLUSH);
            if code != 0 {
                return refused(code, disk);
            }
        }
        match session.ask(&disk.name, DADiskEject, Duration::from_secs(60)) {
            0 => EjectResult { ok: true, ..Default::default() },
            code => refused(code, disk),
        }
    }

    /// Refus de macOS : le programme qui retient le disque, quand on peut le nommer
    fn refused(code: i32, disk: &Disk) -> EjectResult {
        // Erreur ordinaire du système, rangée dans la partie basse du code : 16 (EBUSY)
        let in_use = code == BUSY || code as u32 & 0xFFFF == 0xC010;
        match disk.volumes.iter().find_map(|v| blocker(&v.dir)) {
            Some(app) => EjectResult { code: 23, veto: EjectResult::BUSY_APP, veto_name: app, ..Default::default() },
            None if in_use => EjectResult { code: 23, veto: EjectResult::BUSY_FILE, ..Default::default() },
            None => EjectResult { code: 1, ..Default::default() },
        }
    }

    /// Premier programme qui a un fichier ouvert, ou son dossier de travail, sur ce volume
    fn blocker(dir: &Path) -> Option<String> {
        let path = CString::new(dir.as_os_str().as_bytes()).ok()?;
        let mut pids = [0i32; 256];
        const ALL: u32 = 1;
        const WHOLE_VOLUME: u32 = 1;
        let n = unsafe { proc_listpidspath(ALL, 0, path.as_ptr(), WHOLE_VOLUME, pids.as_mut_ptr() as *mut c_void, std::mem::size_of_val(&pids) as c_int) };
        pids[..(n.max(0) as usize / 4).min(pids.len())].iter().filter(|p| **p > 0 && **p != std::process::id() as i32).find_map(|&pid| {
            let mut name = [0u8; 128];
            let n = unsafe { libc::proc_name(pid, name.as_mut_ptr() as *mut c_void, name.len() as u32) };
            // Le Finder et l'indexation ferment d'eux-mêmes ce qu'ils ont ouvert
            Some(clean(&String::from_utf8_lossy(&name[..n.max(0) as usize]))).filter(|n| !n.is_empty() && !matches!(n.as_str(), "Finder" | "mds" | "mds_stores" | "fseventsd"))
        })
    }

    /// Qui prévenir, et les disques déjà là au démarrage : macOS les annonce tous une première fois
    struct Listener {
        tell: Box<dyn Fn()>,
        already: RefCell<HashSet<String>>,
    }
    unsafe extern "C" fn appeared(disk: Ref, context: *mut c_void) {
        let (listener, name) = (&*(context as *const Listener), DADiskGetBSDName(disk));
        // Sans nom : un volume du réseau
        if !name.is_null() && !listener.already.borrow_mut().remove(&*CStr::from_ptr(name).to_string_lossy()) {
            (listener.tell)();
        }
    }
    unsafe extern "C" fn left(_: Ref, context: *mut c_void) {
        ((*(context as *const Listener)).tell)();
    }
    unsafe extern "C" fn edited(_: Ref, _: Ref, context: *mut c_void) {
        ((*(context as *const Listener)).tell)();
    }
    /// Prévient quand un disque arrive ou part, et quand un volume est ouvert ou fermé. À appeler depuis le fil de surveillance, dont
    /// la boucle reçoit les annonces ; l'abonnement dure autant que lui.
    pub fn on_change(callback: impl Fn() + 'static) {
        let Some(session) = Owned::new(unsafe { DASessionCreate(std::ptr::null()) }) else { return };
        let already = sys::photograph(WANTS_DISKS).all(MEDIA).filter_map(|n| n.props.text("BSD Name")).collect();
        let context = Box::into_raw(Box::new(Listener { tell: Box::new(callback), already: RefCell::new(already) })) as *mut c_void;
        unsafe {
            DARegisterDiskAppearedCallback(session.get(), std::ptr::null(), appeared, context);
            DARegisterDiskDisappearedCallback(session.get(), std::ptr::null(), left, context);
            DARegisterDiskDescriptionChangedCallback(session.get(), std::ptr::null(), kDADiskDescriptionWatchVolumePath, edited, context);
            DASessionScheduleWithRunLoop(session.get(), CFRunLoopGetCurrent(), kCFRunLoopDefaultMode);
        }
        std::mem::forget(session);
    }

    /// Vraies images disque : macOS les traite comme des clés USB
    #[cfg(test)]
    mod tests {
        use super::super::{Disk, Wire};
        use super::*;
        use std::process::Command;

        fn run(program: &str, args: &[&str]) -> String {
            let out = Command::new(program).args(args).output().unwrap();
            assert!(out.status.success(), "{program} {args:?} : {}", String::from_utf8_lossy(&out.stderr));
            String::from_utf8_lossy(&out.stdout).into_owned()
        }
        /// Crée et ouvre une image disque ; renvoie le disque et le dossier de son volume
        fn plug(format: &str, name: &str) -> Disk {
            let file = std::env::temp_dir().join(format!("{name}.dmg"));
            let _ = std::fs::remove_file(&file);
            run("hdiutil", &["create", "-quiet", "-size", "30m", "-fs", format, "-volname", name, file.to_str().unwrap()]);
            let seen = run("hdiutil", &["attach", file.to_str().unwrap()]);
            let disk = seen.split_whitespace().next().unwrap().trim_start_matches("/dev/").to_string();
            let volumes: Vec<Mount> = mounts().into_iter().filter(|m| m.dir == Path::new("/Volumes").join(name)).collect();
            assert_eq!(volumes.len(), 1, "{seen}");
            assert!(volumes[0].size > 1e6 && volumes[0].free > 0.0, "{volumes:?}");
            Disk { id: 0, name: disk, wire: Wire::Usb, size: 0.0, removable: true, model: String::new(), volumes }
        }

        #[test]
        fn ejection() {
            for (format, name) in [("ExFAT", "RPCLE"), ("APFS", "RPPOMME")] {
                let disk = plug(format, name);
                let dir = disk.volumes[0].dir.clone();
                // Un programme lit un fichier de la clé : macOS refuse, et RustPorts dit lequel
                std::fs::write(dir.join("essai.txt"), "bonjour").unwrap();
                let mut reader = Command::new("tail").args(["-f", dir.join("essai.txt").to_str().unwrap()]).spawn().unwrap();
                std::thread::sleep(Duration::from_millis(700));
                let r = eject_disk(&disk);
                assert_eq!((r.ok, r.veto, r.veto_name.as_str()), (false, EjectResult::BUSY_APP, "tail"), "{format} : {r:?}");
                reader.kill().unwrap();
                reader.wait().unwrap();
                let r = eject_disk(&disk);
                assert!(r.ok, "{format} : {r:?}");
                assert!(!dir.exists() && !Path::new("/dev").join(&disk.name).exists(), "{format} : le disque est parti");
            }
        }
    }
}
