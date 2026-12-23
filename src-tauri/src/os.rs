//! Réglages du système : lancement au démarrage de Windows, langue de l'utilisateur, fichiers système et données.
use std::path::PathBuf;

#[cfg(windows)]
mod imp {
    use primaports_core::win::{wide, Key};
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    use windows_sys::Win32::System::LibraryLoader::{SetDefaultDllDirectories, LOAD_LIBRARY_SEARCH_SYSTEM32, LOAD_LIBRARY_SEARCH_USER_DIRS};
    use windows_sys::Win32::System::Registry::*;

    const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const VALUE: &str = "PrimaPorts";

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

    /// Démarrage avec Windows : la valeur « PrimaPorts » de la clé Run vise ce programme
    pub fn open_at_login() -> bool {
        Key::open(HKEY_CURRENT_USER, RUN).and_then(|k| k.string(VALUE)).is_some_and(|v| v.eq_ignore_ascii_case(&command()))
    }

    pub fn set_open_at_login(on: bool) -> bool {
        unsafe {
            let mut key: HKEY = std::ptr::null_mut();
            let path = wide(RUN);
            if RegCreateKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(), &mut key, std::ptr::null_mut()) != ERROR_SUCCESS {
                return open_at_login();
            }
            let name = wide(VALUE);
            if on {
                let data = wide(&command());
                RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, data.as_ptr() as *const u8, (data.len() * 2) as u32);
            } else {
                RegDeleteValueW(key, name.as_ptr());
            }
            RegCloseKey(key);
        }
        open_at_login()
    }

    /// Version portable : aucun raccourci du menu Démarrer ne déclare PrimaPorts, et Windows ignore alors ses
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
            let (name, data) = (wide("DisplayName"), wide(VALUE));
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
            primaports_core::win::from_wide(&buf)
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
    pub fn system_libraries_only() {}
    pub fn register_notifications(_: &str) {}
    pub fn windows_build() -> String {
        String::new()
    }
    pub fn locale() -> String {
        std::env::var("LANG").unwrap_or_default()
    }
}

pub use imp::{locale, open_at_login, register_notifications, set_open_at_login, system_libraries_only, windows_build};

/// Dossiers des données : celui de la version 1.x (`%APPDATA%\PrimaPorts`) et le nôtre (`%APPDATA%\PrimaPorts 2`)
fn data_dirs() -> (PathBuf, PathBuf) {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    (base.join("PrimaPorts"), base.join("PrimaPorts 2"))
}

/// Dossier des données. Au premier lancement, journal et réglages sont repris de la version 1.x : les deux versions
/// peuvent ensuite tourner sans s'écraser l'une l'autre.
pub fn data_dir() -> PathBuf {
    let (old, dir) = data_dirs();
    let _ = primaports_core::engine::adopt_data(&old, &dir);
    dir
}

/// L'utilisateur efface son activité : la part reprise de la version 1.x l'est aussi dans son dossier d'origine.
/// La reprise a créé notre dossier : sa date de création est celle de la reprise.
pub fn forget_adopted_history() {
    let (old, dir) = data_dirs();
    let created = std::fs::metadata(dir).and_then(|m| m.created()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    primaports_core::engine::forget_adopted(&old, created.map_or(i64::MAX, |d| d.as_millis() as i64));
}
