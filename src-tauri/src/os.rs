//! Réglages du système : lancement au démarrage de Windows, langue de l'utilisateur, fichiers système et données.
use rustports_core::text::{Lang, Text};
use rustports_core::{engine, PRODUCT};
use std::path::PathBuf;
use std::time::Duration;

#[cfg(windows)]
mod imp {
    use super::{FORMER, FORMER_ID, PRODUCT};
    use rustports_core::win::{wide, Key};
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS};
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    use windows_sys::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32, LOAD_LIBRARY_SEARCH_USER_DIRS};
    use windows_sys::Win32::System::Registry::*;
    use windows_sys::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDOK, MB_ICONINFORMATION, MB_OKCANCEL, MB_SETFOREGROUND};

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    /// Les bibliothèques demandées par leur seul nom viennent du dossier de Windows, jamais de celui du programme : la
    /// version portable est souvent lancée depuis Téléchargements, où un site peut avoir déposé une fausse « uxtheme.dll ».
    /// Celles dont le programme a besoin pour démarrer sont protégées par l'édition de liens (voir `build.rs`).
    pub fn system_libraries_only() {
        unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_USER_DIRS) };
    }

    fn command() -> String {
        let exe = std::env::current_exe().unwrap_or_default();
        format!("\"{}\" --hidden", exe.display())
    }

    /// Démarrage avec Windows : la valeur « RustPorts » de la clé Run vise ce programme
    pub fn open_at_login() -> bool {
        Key::open(HKEY_CURRENT_USER, RUN).and_then(|k| k.string(PRODUCT)).is_some_and(|v| v.eq_ignore_ascii_case(&command()))
    }

    pub fn set_open_at_login(on: bool) -> bool {
        edit_run(|key| unsafe {
            let name = wide(PRODUCT);
            if on {
                let data = wide(&command());
                RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, data.as_ptr() as *const u8, (data.len() * 2) as u32);
            } else {
                RegDeleteValueW(key, name.as_ptr());
            }
        });
        open_at_login()
    }
    fn edit_run(edit: impl FnOnce(HKEY)) {
        unsafe {
            let mut key: HKEY = std::ptr::null_mut();
            if RegCreateKeyExW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut key, std::ptr::null_mut()) == ERROR_SUCCESS {
                edit(key);
                RegCloseKey(key);
            }
        }
    }

    /// Démarrage avec Windows demandé sous l'ancien nom : il vise maintenant ce programme. La version Electron, elle,
    /// inscrit son identifiant dans la clé Run : elle n'est pas concernée.
    pub fn take_over_login() {
        if Key::open(HKEY_CURRENT_USER, RUN).and_then(|k| k.string(FORMER)).is_some() && set_open_at_login(true) {
            edit_run(|key| unsafe {
                RegDeleteValueW(key, wide(FORMER).as_ptr());
            });
        }
    }

    /// PrimaPorts 2.x tourne encore : son verrou d'instance unique existe (la version Electron en a un autre)
    pub fn former_running() -> bool {
        unsafe {
            let lock = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(&format!("{FORMER_ID}-sim")).as_ptr());
            !lock.is_null() && CloseHandle(lock) != 0
        }
    }

    /// Message avec OK et Annuler, avant que la fenêtre existe ; vrai pour OK
    pub fn confirm(text: &str) -> bool {
        unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide(PRODUCT).as_ptr(), MB_OKCANCEL | MB_ICONINFORMATION | MB_SETFOREGROUND) == IDOK }
    }

    /// Version portable : aucun raccourci du menu Démarrer ne déclare RustPorts, et Windows ignore alors ses
    /// notifications. Le nom de l'application est déclaré pour l'utilisateur, comme le prévoit Windows pour les
    /// programmes sans installation. Version installée (désinstalleur à côté du programme) : rien à faire.
    pub fn register_notifications(id: &str) {
        let installed = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("uninstall.exe").exists())).unwrap_or(true);
        let path = format!(r"Software\Classes\AppUserModelId\{id}");
        if installed || Key::open(HKEY_CURRENT_USER, &path).and_then(|k| k.string("DisplayName")).is_some() {
            return;
        }
        unsafe {
            let mut key: HKEY = std::ptr::null_mut();
            if RegCreateKeyExW(HKEY_CURRENT_USER, wide(&path).as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut key, std::ptr::null_mut()) != ERROR_SUCCESS {
                return;
            }
            let (name, data) = (wide("DisplayName"), wide(PRODUCT));
            RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, data.as_ptr() as *const u8, (data.len() * 2) as u32);
            RegCloseKey(key);
        }
    }

    pub fn windows_build() -> String {
        Key::open(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").and_then(|k| k.string("CurrentBuildNumber")).unwrap_or_default()
    }

    pub fn locale() -> String {
        let mut buf = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
        if n > 0 {
            rustports_core::win::from_wide(&buf)
        } else {
            String::new()
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn open_at_login() -> bool {
        false
    }
    pub fn set_open_at_login(_: bool) -> bool {
        false
    }
    pub fn take_over_login() {}
    pub fn former_running() -> bool {
        false
    }
    pub fn confirm(_: &str) -> bool {
        true
    }
    pub fn system_libraries_only() {}
    pub fn register_notifications(_: &str) {}
    pub fn windows_build() -> String {
        String::new()
    }
    pub fn locale() -> String {
        std::env::var("LANG").unwrap_or_default()
    }
}

use imp::{confirm, former_running, take_over_login};
pub use imp::{locale, open_at_login, register_notifications, set_open_at_login, system_libraries_only, windows_build};

/// Nom et identifiant de cette version jusqu'à la 2.5.1
const FORMER: &str = "PrimaPorts";
const FORMER_ID: &str = "fr.primatoria.primaports";

fn folder(var: &str, name: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join(name)
}
/// Dossiers des données : le nôtre, celui de cette version sous son ancien nom, et celui de la version Electron
fn data_dirs() -> (PathBuf, PathBuf, PathBuf) {
    (folder("APPDATA", PRODUCT), folder("APPDATA", "PrimaPorts 2"), folder("APPDATA", "PrimaPorts"))
}

/// Dossier des données, et ce qu'il faut en dire au journal ; rien si l'utilisateur renonce.
/// Au premier lancement, tout est repris :
/// - de PrimaPorts 2.x, cette même version sous son ancien nom : ses dossiers deviennent les nôtres ;
/// - sinon de PrimaPorts 1.x, la version Electron, qui garde les siens : les deux peuvent tourner sans se gêner.
pub fn data_dir(id: &str, hidden: bool) -> Option<(PathBuf, Option<&'static str>)> {
    let (ours, former, electron) = data_dirs();
    // Apparence et schéma du PC, rangés par WebView2
    let (look, former_look) = (folder("LOCALAPPDATA", id), folder("LOCALAPPDATA", FORMER_ID));
    let mut note = None;
    if !ours.exists() && (former.is_dir() || former_look.is_dir()) {
        // Ouverte, l'ancienne version continuerait d'écrire dans ses dossiers et de notifier en double
        while !hidden && former_running() {
            if !confirm(&Text::new(Lang::resolve("auto", &locale())).t("start.former", &[])) {
                return None;
            }
        }
        let _ = engine::rename_data(&former, &ours);
        take_over_login();
        let moved = engine::move_dir(&former_look, &look, Duration::from_secs(10));
        note = Some(if moved { "données de PrimaPorts 2.x reprises" } else { "données de PrimaPorts 2.x reprises, sauf l'apparence et le schéma (dossier occupé)" });
    }
    let _ = engine::adopt_data(&electron, &ours);
    Some((ours, note))
}

/// L'utilisateur efface son activité : la part reprise d'une autre version l'est aussi dans son dossier d'origine.
/// La reprise a créé le dossier d'arrivée : sa date de création est celle de la reprise.
pub fn forget_adopted_history() {
    let created = |dir: &PathBuf| {
        let t = std::fs::metadata(dir).and_then(|m| m.created()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
        t.map_or(i64::MAX, |d| d.as_millis() as i64)
    };
    let (ours, former, electron) = data_dirs();
    engine::forget_adopted(&former, created(&ours)); // encore là s'il n'a pu être que copié
    engine::forget_adopted(&electron, created(&former).min(created(&ours)));
}
