//! Réglages propres à Linux, selon les conventions des bureaux (freedesktop.org) : données dans `~/.config`, démarrage par
//! `~/.config/autostart`, icône près de l'horloge si le bureau en affiche.
use rustports_core::{log, PRODUCT};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}
/// `~/.config`, ou le dossier que l'utilisateur a choisi
fn config() -> PathBuf {
    var("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(var("HOME").unwrap_or_else(|| "/tmp".into())).join(".config"))
}
fn wayland() -> bool {
    var("WAYLAND_DISPLAY").is_some() || var("XDG_SESSION_TYPE").is_some_and(|t| t == "wayland")
}

/// Avant tout le reste : le moteur web dessine sans la carte graphique. Pour une interface aussi simple, c'est aussi rapide,
/// il prend quatre fois moins de mémoire, et la fenêtre ne reste pas vide avec certains pilotes (NVIDIA surtout).
pub fn prepare() {
    for v in ["WEBKIT_DISABLE_DMABUF_RENDERER", "WEBKIT_DISABLE_COMPOSITING_MODE"] {
        if var(v).is_none() {
            std::env::set_var(v, "1");
        }
    }
}

/// Dossier des données, réservé à l'utilisateur : il contient l'historique de ses appareils
pub fn data_dir(_: &str, _: bool) -> Option<(PathBuf, Option<&'static str>)> {
    let dir = config().join(PRODUCT);
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir);
    Some((dir, None))
}
/// Aucune version précédente sous Linux : rien n'a été repris
pub fn forget_adopted_history() {}
pub fn register_notifications(_: &AppHandle, _: &str) {}
pub fn notify(app: &AppHandle, title: &str, body: &str) {
    let body = rustports_core::desktop::notification_body(body);
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::write(&format!("notification refusée : {e}"));
    }
}

// ------------------------------------------------------------------ démarrage avec la session
fn autostart() -> PathBuf {
    config().join("autostart").join(format!("{}.desktop", PRODUCT.to_lowercase()))
}
/// Programme à lancer : celui-ci, ou l'AppImage qui le contient
fn program() -> PathBuf {
    var("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok().map(|p| installed(&p))).unwrap_or_default()
}
/// Paquet mis à jour pendant que RustPorts tourne : Linux marque l'ancien programme « (deleted) ». Le nouveau est au même endroit
fn installed(running: &Path) -> PathBuf {
    running.to_str().and_then(|p| p.strip_suffix(" (deleted)")).map_or(running.into(), PathBuf::from)
}
/// Ligne « Exec » d'un fichier .desktop : les caractères que le bureau interpréterait sont protégés
fn exec_line(program: &Path) -> String {
    let mut s = String::from("Exec=\"");
    for c in program.to_string_lossy().chars() {
        match c {
            // Protégés deux fois : entre guillemets, puis dans le fichier, où « \ » s'écrit « \\ »
            '"' | '`' | '$' => s.extend(['\\', '\\', c]),
            '\\' => s.push_str(r"\\\\"),
            '%' => s.push_str("%%"),
            c => s.push(c),
        }
    }
    s + "\" --hidden"
}
fn autostart_entry(program: &Path) -> String {
    format!("[Desktop Entry]\nType=Application\nName={PRODUCT}\n{}\nIcon={PRODUCT}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n", exec_line(program))
}

pub fn open_at_login() -> bool {
    let text = std::fs::read_to_string(autostart()).unwrap_or_default();
    let has = |wanted: &str| text.lines().any(|l| l.trim() == wanted);
    // Les réglages du bureau désactivent une entrée en la modifiant, sans l'effacer
    has(&exec_line(&program())) && !has("Hidden=true") && !has("X-GNOME-Autostart-enabled=false")
}
pub fn set_open_at_login(on: bool) -> bool {
    let file = autostart();
    if on {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&file, autostart_entry(&program()));
    } else {
        let _ = std::fs::remove_file(&file);
    }
    open_at_login()
}

// ------------------------------------------------------------------ bureau
/// Version du système, pour le journal de diagnostic
pub fn version() -> String {
    let os = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = os.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map_or("Linux".to_string(), |n| n.trim_matches('"').to_string());
    let kernel = std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default();
    let desktop = var("XDG_CURRENT_DESKTOP").unwrap_or_else(|| "bureau inconnu".into());
    format!("{name} · noyau {} · {desktop} ({})", kernel.trim(), if wayland() { "Wayland" } else { "X11" })
}

/// Langue des messages choisie par l'utilisateur (« fr_FR.UTF-8 »)
pub fn locale() -> String {
    let main = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| var(v)).unwrap_or_default();
    // LANGUAGE donne un ordre de préférence, sauf si aucune langue n'est choisie
    if main.is_empty() || main == "C" || main.starts_with("C.") || main == "POSIX" {
        return main;
    }
    var("LANGUAGE").and_then(|l| l.split(':').next().map(String::from)).filter(|l| !l.is_empty()).unwrap_or(main)
}

/// Le bureau affiche-t-il des icônes près de l'horloge ? GNOME, par exemple, ne le fait qu'avec une extension
pub fn tray_available() -> bool {
    rustports_core::desktop::tray_available()
}

/// Commande à associer à un raccourci dans les réglages du bureau, quand une application ne peut pas en réserver un elle-même
/// (Wayland)
pub fn shortcut_command() -> Option<String> {
    wayland().then(|| {
        let p = program();
        let short = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if p.parent() == Some(Path::new("/usr/bin")) { short } else { p.display().to_string() }
    })
}
/// Wayland ne dit pas à une fenêtre où elle se trouve : la position n'est pas à retenir
pub fn knows_window_position() -> bool {
    !wayland()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demarrage_avec_la_session() {
        assert_eq!(exec_line(Path::new("/usr/bin/RustPorts")), "Exec=\"/usr/bin/RustPorts\" --hidden");
        assert_eq!(exec_line(Path::new(r#"/home/a b/100%/$x`"\"#)), r#"Exec="/home/a b/100%%/\\$x\\`\\"\\\\" --hidden"#);
        assert!(autostart_entry(Path::new("/x")).starts_with("[Desktop Entry]\nType=Application\nName=RustPorts\nExec="));
        assert_eq!(installed(Path::new("/usr/bin/RustPorts (deleted)")), Path::new("/usr/bin/RustPorts"), "paquet mis à jour entre-temps");
        assert_eq!(installed(Path::new("/opt/RustPorts")), Path::new("/opt/RustPorts"));
    }
}
