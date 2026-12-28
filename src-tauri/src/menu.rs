//! Menu de l'application, en haut de l'écran du Mac. Sans lui, ni ⌘C, ni ⌘V, ni ⌘Q ne marcheraient.
use crate::{window, SharedState};
use rustports_core::PRODUCT;
use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem as Item, Submenu, WINDOW_SUBMENU_ID};
use tauri::{AppHandle, Emitter, Manager, Wry};

const SETTINGS: &str = "app:settings";

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let s = app.state::<SharedState>();
    let text = s.text.lock().unwrap();
    let t = |key: &str| text.t(key, &[]);
    let sep = || Item::separator(app);
    let about = AboutMetadata { name: Some(PRODUCT.into()), version: Some(app.package_info().version.to_string()), ..Default::default() };
    let own = Submenu::with_items(
        app,
        PRODUCT,
        true,
        &[
            &Item::about(app, Some(&t("mac.about")), Some(about))?,
            &sep()?,
            &MenuItem::with_id(app, SETTINGS, t("mac.settings"), true, Some("Cmd+,"))?,
            &sep()?,
            &Item::hide(app, Some(&t("mac.hide")))?,
            &Item::hide_others(app, Some(&t("mac.hideOthers")))?,
            &Item::show_all(app, Some(&t("mac.showAll")))?,
            &sep()?,
            &Item::quit(app, Some(&t("mac.quit")))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        t("mac.edit"),
        true,
        &[
            &Item::undo(app, Some(&t("mac.undo")))?,
            &Item::redo(app, Some(&t("mac.redo")))?,
            &sep()?,
            &Item::cut(app, Some(&t("mac.cut")))?,
            &Item::copy(app, Some(&t("mac.copy")))?,
            &Item::paste(app, Some(&t("mac.paste")))?,
            &Item::select_all(app, Some(&t("mac.selectAll")))?,
        ],
    )?;
    let view = Submenu::with_id_and_items(
        app,
        WINDOW_SUBMENU_ID,
        t("mac.window"),
        true,
        &[&Item::minimize(app, Some(&t("mac.minimize")))?, &Item::maximize(app, Some(&t("mac.zoom")))?, &Item::fullscreen(app, Some(&t("mac.fullscreen")))?, &sep()?, &Item::close_window(app, Some(&t("mac.close")))?],
    )?;
    Menu::with_items(app, &[&own, &edit, &view])
}

/// Posé au démarrage, puis à chaque changement de langue. À appeler sur le fil principal
pub fn refresh(app: &AppHandle) {
    if let Ok(m) = menu(app) {
        let _ = app.set_menu(m);
    }
}

pub fn create(app: &AppHandle) {
    refresh(app);
    app.on_menu_event(|app, event| {
        if event.id.as_ref() == SETTINGS {
            window::show(app);
            let _ = app.emit("settings", ());
        }
    });
}
