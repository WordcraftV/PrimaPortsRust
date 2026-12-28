//! Icône et menu : zone de notification de Windows, barre des menus du Mac.
use super::{chosen, Entry};
use crate::window;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Wry};

const ID: &str = "main";

/// Dans un menu, « & » souligne la lettre suivante (Windows) ou disparaît (Mac) : doublé, il s'affiche tel quel
fn plain(label: String) -> String {
    label.replace('&', "&&")
}

fn menu(app: &AppHandle, entries: Vec<Entry>) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    for e in entries {
        match e {
            Entry::Item { id, label } => menu.append(&MenuItem::with_id(app, id, plain(label), true, None::<&str>)?)?,
            Entry::Check { id, label, on } => menu.append(&CheckMenuItem::with_id(app, id, plain(label), true, on, None::<&str>)?)?,
            Entry::Separator => menu.append(&PredefinedMenuItem::separator(app)?)?,
        }
    }
    Ok(menu)
}

pub fn create(app: &AppHandle, entries: Vec<Entry>) -> tauri::Result<()> {
    let (icon, one_color) = crate::icon::tray_icon();
    let tray = TrayIconBuilder::with_id(ID);
    let tray = if one_color { tray.icon_templated(icon) } else { tray.icon(icon) };
    tray.tooltip(rustports_core::PRODUCT)
        .menu(&menu(app, entries)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                window::toggle(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| chosen(app, event.id.as_ref()))
        .build(app)?;
    Ok(())
}

pub fn set_menu(app: &AppHandle, entries: Vec<Entry>) {
    if let (Some(tray), Ok(m)) = (app.tray_by_id(ID), menu(app, entries)) {
        let _ = tray.set_menu(Some(m));
    }
}
pub fn set_icon(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(ID) {
        let (icon, one_color) = crate::icon::tray_icon();
        let _ = if one_color { tray.set_icon_templated(Some(icon)) } else { tray.set_icon(Some(icon)) };
    }
}
pub fn set_tooltip(app: &AppHandle, text: String) {
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn nom_d_appareil_affiche_tel_quel() {
        assert_eq!(super::plain("Éjecter Bang & Co (G:)".into()), "Éjecter Bang && Co (G:)");
    }
}
