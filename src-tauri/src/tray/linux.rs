//! Icône et menu près de l'horloge, par le protocole des bureaux Linux (StatusNotifierItem) : KDE, XFCE, Cinnamon, Ubuntu…
//! C'est le bureau qui les dessine. S'il ne le fait pas (GNOME sans extension), l'icône apparaîtra d'elle-même le jour où il
//! le fera.
use super::{chosen, Entry};
use crate::window;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, MenuItem, StandardItem};
use rustports_core::{log, PRODUCT};
use std::sync::Mutex;
use tauri::AppHandle;

static TRAY: Mutex<Option<Handle<Tray>>> = Mutex::new(None);

struct Tray {
    app: AppHandle,
    image: ksni::Icon,
    tooltip: String,
    entries: Vec<Entry>,
}

/// Dans le menu d'un bureau Linux, « _ » souligne la lettre suivante : doublé, il s'affiche tel quel
fn plain(label: &str) -> String {
    label.replace('_', "__")
}

impl Tray {
    /// Les demandes du bureau arrivent sur un autre fil : la fenêtre ne se commande que depuis le principal
    fn on_main(&self, act: impl FnOnce(&AppHandle) + Send + 'static) {
        let app = self.app.clone();
        let _ = self.app.run_on_main_thread(move || act(&app));
    }
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        PRODUCT.to_lowercase()
    }
    fn title(&self) -> String {
        PRODUCT.into()
    }
    fn category(&self) -> ksni::Category {
        ksni::Category::Hardware
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.image.clone()]
    }
    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: self.tooltip.clone(), ..Default::default() }
    }
    fn activate(&mut self, _: i32, _: i32) {
        self.on_main(window::toggle);
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let act = |id: &String| -> Box<dyn Fn(&mut Tray) + Send> {
            let id = id.clone();
            Box::new(move |t| {
                let id = id.clone();
                t.on_main(move |app| chosen(app, &id));
            })
        };
        self.entries
            .iter()
            .map(|e| match e {
                Entry::Item { id, label } => StandardItem { label: plain(label), activate: act(id), ..Default::default() }.into(),
                Entry::Check { id, label, on } => CheckmarkItem { label: plain(label), checked: *on, activate: act(id), ..Default::default() }.into(),
                Entry::Separator => MenuItem::Separator,
            })
            .collect()
    }
}

/// Image dans l'ordre attendu par le bureau : transparence, rouge, vert, bleu
fn image(app: &AppHandle) -> ksni::Icon {
    let i = crate::icon::tray_icon(app);
    let data = i.rgba().chunks_exact(4).flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
    ksni::Icon { width: i.width() as i32, height: i.height() as i32, data }
}

pub fn create(app: &AppHandle, entries: Vec<Entry>) -> tauri::Result<()> {
    let tray = Tray { app: app.clone(), image: image(app), tooltip: PRODUCT.into(), entries };
    // Bureau qui n'affiche pas (encore) d'icônes : on s'annonce quand même. Sans session de bureau, RustPorts s'en passe.
    match tray.assume_sni_available(true).spawn() {
        Ok(h) => *TRAY.lock().unwrap() = Some(h),
        Err(e) => log::write(&format!("icône près de l'horloge indisponible : {e}")),
    }
    Ok(())
}

fn update(f: impl FnOnce(&mut Tray)) {
    let tray = TRAY.lock().unwrap().clone();
    if let Some(t) = tray {
        t.update(f);
    }
}
pub fn set_menu(_: &AppHandle, entries: Vec<Entry>) {
    update(|t| t.entries = entries);
}
pub fn set_icon(app: &AppHandle) {
    let i = image(app);
    update(|t| t.image = i);
}
pub fn set_tooltip(_: &AppHandle, text: String) {
    update(|t| t.tooltip = text);
}

#[cfg(test)]
mod tests {
    #[test]
    fn nom_d_appareil_affiche_tel_quel() {
        assert_eq!(super::plain("Éjecter MA_CLE & Co"), "Éjecter MA__CLE & Co");
    }
}
