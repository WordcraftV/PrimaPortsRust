//! Icône près de l'horloge : clic = afficher / cacher ; clic droit = menu (ouvrir, réanalyser, éjecter un disque,
//! démarrage, quitter). Le dessin de l'icône et du menu dépend du système ; ce qu'ils contiennent, non.
use crate::{os, window, worker, SharedState};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

#[cfg(any(windows, target_os = "macos"))]
#[path = "native.rs"]
mod imp;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;

/// Début de l'identifiant des entrées « Éjecter… » ; la suite est l'appareil
const EJECT: &str = "eject:";
static LAST_COUNT: AtomicUsize = AtomicUsize::new(usize::MAX);
/// Disques proposés dans le menu actuel
static DRIVES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// Ligne du menu
#[derive(Clone)]
enum Entry {
    Item { id: String, label: String },
    Check { id: String, label: String, on: bool },
    Separator,
}

fn drives(s: &SharedState) -> Vec<(String, String)> {
    let e = s.engine.lock().unwrap();
    s.text.lock().unwrap().eject_items(&e)
}

fn entries(app: &AppHandle) -> Vec<Entry> {
    let s = app.state::<SharedState>();
    let list = drives(&s);
    let t = s.text.lock().unwrap();
    let item = |id: &str, key: &str| Entry::Item { id: id.into(), label: t.t(key, &[]) };
    let mut out = vec![item("open", "tray.open"), item("refresh", "tray.refresh"), Entry::Separator];
    out.extend(list.iter().map(|(id, label)| Entry::Item { id: format!("{EJECT}{id}"), label: label.clone() }));
    if !list.is_empty() {
        out.push(Entry::Separator);
    }
    out.extend([Entry::Check { id: "login".into(), label: t.t("tray.login", &[]), on: os::open_at_login() }, Entry::Separator, item("quit", "tray.quit")]);
    *DRIVES.lock().unwrap() = list;
    out
}

/// Entrée choisie dans le menu (sur le fil principal)
fn chosen(app: &AppHandle, id: &str) {
    match id {
        "open" => window::show(app),
        "refresh" => app.state::<SharedState>().worker.refresh(),
        "login" => {
            os::set_open_at_login(!os::open_at_login());
            refresh_menu(app);
        }
        "quit" => window::quit(app),
        id => {
            if let Some(device) = id.strip_prefix(EJECT) {
                eject(app, device.to_string());
            }
        }
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    crate::icon::load(app);
    imp::create(app, entries(app))
}
/// Logo choisi par l'utilisateur
pub fn refresh_icon(app: &AppHandle) {
    imp::set_icon(app);
}

/// Éjecte un disque sans ouvrir la fenêtre ; le résultat est dit par une notification, même si les autres sont coupées :
/// l'utilisateur attend de savoir s'il peut débrancher.
fn eject(app: &AppHandle, id: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let s = app.state::<SharedState>();
        let (name, target) = {
            let mut e = s.engine.lock().unwrap();
            let name = e.snapshot.as_ref().and_then(|s2| s2.device(&id)).map(|d| s.text.lock().unwrap().device_name(d)).unwrap_or_default();
            (name, e.start_ejecting(&id))
        };
        // Code 13 : disque déjà parti ; sans réponse du système, refus sans raison connue
        let (ok, code, veto, veto_name) = match target.map(|t| s.worker.eject(t)) {
            Ok(Ok(r)) => (r.ok, r.code, r.veto, r.veto_name),
            Ok(Err(_)) => (false, 0, 0, String::new()),
            Err(_) => (false, 13, 0, String::new()),
        };
        let (title, body) = s.text.lock().unwrap().ejected(&name, ok, code, veto, &veto_name);
        worker::notify(&app, &title, &body);
    });
}

/// Menu reconstruit (changement de langue, démarrage automatique modifié depuis la fenêtre, disque branché ou retiré)
pub fn refresh_menu(app: &AppHandle) {
    imp::set_menu(app, entries(app));
    LAST_COUNT.store(usize::MAX, Ordering::SeqCst);
}

/// Après une collecte : infobulle, et menu quand la liste des disques à éjecter a changé. Le menu se construit sur le fil
/// principal : ici, attendre ce fil pendant qu'il attend nos verrous bloquerait tout.
pub fn update(app: &AppHandle, count: usize) {
    if drives(&app.state::<SharedState>()) != *DRIVES.lock().unwrap() {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || refresh_menu(&handle));
    }
    update_tooltip(app, count);
}

/// Infobulle « RustPorts — 3 ports actifs », mise à jour seulement quand le nombre change
fn update_tooltip(app: &AppHandle, n: usize) {
    if LAST_COUNT.swap(n, Ordering::SeqCst) == n {
        return;
    }
    let s = app.state::<SharedState>();
    let text = s.text.lock().unwrap().t(if n > 1 { "tray.tooltipMany" } else { "tray.tooltip" }, &[("n", n.to_string())]);
    imp::set_tooltip(app, text);
}
