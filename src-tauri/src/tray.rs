//! Icône près de l'horloge : clic = afficher / cacher ; clic droit = menu (ouvrir, réanalyser, éjecter un disque,
//! démarrage, quitter).
use crate::{os, window, worker, SharedState};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const ID: &str = "main";
/// Début de l'identifiant des entrées « Éjecter… » ; la suite est l'appareil
const EJECT: &str = "eject:";
static LAST_COUNT: AtomicUsize = AtomicUsize::new(usize::MAX);
/// Disques proposés dans le menu actuel
static DRIVES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

fn drives(s: &SharedState) -> Vec<(String, String)> {
    let e = s.engine.lock().unwrap();
    s.text.lock().unwrap().eject_items(&e)
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let s = app.state::<SharedState>();
    let list = drives(&s);
    let t = s.text.lock().unwrap();
    let open = MenuItem::with_id(app, "open", t.t("tray.open", &[]), true, None::<&str>)?;
    let refresh = MenuItem::with_id(app, "refresh", t.t("tray.refresh", &[]), true, None::<&str>)?;
    let login = CheckMenuItem::with_id(app, "login", t.t("tray.login", &[]), true, os::open_at_login(), None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", t.t("tray.quit", &[]), true, None::<&str>)?;
    let separator = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(app, &[&open, &refresh, &separator()?])?;
    for (id, label) in &list {
        menu.append(&MenuItem::with_id(app, format!("{EJECT}{id}"), label, true, None::<&str>)?)?;
    }
    if !list.is_empty() {
        menu.append(&separator()?)?;
    }
    menu.append_items(&[&login, &separator()?, &quit])?;
    *DRIVES.lock().unwrap() = list;
    Ok(menu)
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    crate::icon::load(app);
    TrayIconBuilder::with_id(ID)
        .icon(crate::icon::tray_icon(app))
        .tooltip(rustports_core::PRODUCT)
        .menu(&menu(app)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                window::toggle(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => window::show(app),
            "refresh" => app.state::<SharedState>().worker.refresh(),
            "login" => {
                os::set_open_at_login(!os::open_at_login());
                refresh_menu(app);
            }
            "quit" => {
                app.state::<SharedState>().quitting.store(true, Ordering::SeqCst);
                app.exit(0);
            }
            id => {
                if let Some(device) = id.strip_prefix(EJECT) {
                    eject(app, device.to_string());
                }
            }
        })
        .build(app)?;
    Ok(())
}

/// Éjecte un disque sans ouvrir la fenêtre ; le résultat est dit par une notification, même si les autres sont coupées :
/// l'utilisateur attend de savoir s'il peut débrancher.
fn eject(app: &AppHandle, id: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let s = app.state::<SharedState>();
        let (name, target) = {
            let e = s.engine.lock().unwrap();
            let name = e.snapshot.as_ref().and_then(|s2| s2.device(&id)).map(|d| s.text.lock().unwrap().device_name(d)).unwrap_or_default();
            (name, e.eject_target(&id))
        };
        // Code 13 : disque déjà parti ; sans réponse de Windows, refus sans raison connue
        let (ok, code, veto, veto_name) = match target.map(|t| s.worker.eject(t)) {
            Ok(Ok(r)) => (r.ok, r.code, r.veto, r.veto_name),
            Ok(Err(_)) => (false, 0, 0, String::new()),
            Err(_) => (false, 13, 0, String::new()),
        };
        let (title, body) = s.text.lock().unwrap().ejected(&name, ok, code, veto, &veto_name);
        worker::notify(&app, &title, &body);
    });
}

/// Menu reconstruit (changement de langue, démarrage avec Windows modifié depuis la fenêtre, disque branché ou retiré)
pub fn refresh_menu(app: &AppHandle) {
    if let (Some(tray), Ok(m)) = (app.tray_by_id(ID), menu(app)) {
        let _ = tray.set_menu(Some(m));
    }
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
    let Some(tray) = app.tray_by_id(ID) else { return };
    let s = app.state::<SharedState>();
    let text = s.text.lock().unwrap().t(if n > 1 { "tray.tooltipMany" } else { "tray.tooltip" }, &[("n", n.to_string())]);
    let _ = tray.set_tooltip(Some(text));
}
