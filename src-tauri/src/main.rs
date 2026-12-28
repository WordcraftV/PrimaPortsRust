//! RustPorts — application de bureau (Tauri 2 + cœur Rust).
//!
//! Pour consommer le moins possible :
//! - aucun programme lancé : la collecte interroge directement Windows, le noyau Linux ou macOS (quelques dizaines de ms) ;
//! - aucune analyse à intervalle court : le système signale lui-même chaque branchement ;
//! - fenêtre cachée = fenêtre détruite au bout de 30 s : il ne reste que ce petit programme près de l'horloge,
//!   le moteur web (WebView2, WebKit) n'est relancé qu'à la réouverture.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod icon;
#[cfg(target_os = "macos")]
mod menu;
mod os;
mod tray;
mod window;
mod worker;

use rustports_core::engine::Engine;
use rustports_core::log;
use rustports_core::text::{Lang, Text};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{Manager, RunEvent};

/// État partagé par les commandes, le menu de l'icône et le fil de collecte
pub struct Shared {
    pub engine: Mutex<Engine>,
    pub text: Mutex<Text>,
    pub worker: worker::Worker,
    pub window: window::State,
    pub quitting: AtomicBool,
}

impl Shared {
    pub fn lang(&self) -> Lang {
        self.text.lock().unwrap().lang
    }
    /// Langue effective : réglage explicite, sinon celle du système
    pub fn apply_lang(&self) {
        let pref = self.engine.lock().unwrap().settings.lang.clone();
        *self.text.lock().unwrap() = Text::new(Lang::resolve(&pref, &os::locale()));
    }
}

pub type SharedState = Arc<Shared>;

fn main() {
    os::prepare(); // avant tout le reste
    let start_hidden = std::env::args().any(|a| a == "--hidden");
    let context = tauri::generate_context!();
    let Some((dir, note)) = os::data_dir(&context.config().identifier, start_hidden) else { return };
    let clean = log::start(&dir);

    // Une seule instance : relancer RustPorts affiche la fenêtre existante
    let builder = tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| window::show(app)));
    #[cfg(not(target_os = "linux"))] // sous Linux, au premier besoin seulement (voir `commands::apply_shortcut`)
    let builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    #[cfg(not(target_os = "macos"))]
    let builder = builder.plugin(tauri_plugin_notification::init());
    #[cfg(target_os = "macos")] // notre menu, traduit, à la place de celui de Tauri
    let builder = builder.enable_macos_default_menu(false);
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut app = builder
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            log::write(&format!("démarrage {} · {}{}", app.package_info().version, os::version(), if start_hidden { " · caché" } else { "" }));
            if !clean {
                log::write("la session précédente ne s'est pas terminée normalement (plantage, processus arrêté ou extinction du PC)");
            }
            if let Some(n) = note {
                log::write(n);
            }
            os::register_notifications(app.handle(), &app.config().identifier);
            let engine = Engine::open(&dir);
            rustports_core::collect::system::allow_wifi_details(engine.settings.wifi_details);
            let shared = Arc::new(Shared {
                engine: Mutex::new(engine),
                text: Mutex::new(Text::new(Lang::En)),
                worker: worker::Worker::start(app.handle().clone()),
                window: window::State::load(&dir),
                quitting: AtomicBool::new(false),
            });
            shared.apply_lang();
            app.manage(shared.clone());
            #[cfg(target_os = "macos")]
            menu::create(app.handle());
            tray::create(app.handle())?;
            commands::restore_shortcut(app.handle());
            shared.worker.refresh();
            if !start_hidden {
                window::show(app.handle());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::refresh,
            commands::net_stats,
            commands::power_now,
            commands::set_output,
            commands::set_measured,
            commands::set_charger,
            commands::clear_history,
            commands::set_open_at_login,
            commands::set_theme,
            commands::set_app_icon,
            commands::set_lang,
            commands::set_pref,
            commands::set_name,
            commands::set_muted,
            commands::dismiss_advice,
            commands::restore_advice,
            commands::eject,
            commands::save_file,
            commands::report_content_height,
            commands::window_action,
            commands::set_zoom,
            commands::diagnostic_log,
            commands::quit,
        ])
        .build(context)
        .expect("RustPorts n'a pas pu démarrer");
    // Lancé à l'ouverture de session : jamais dans le Dock, même un instant
    #[cfg(target_os = "macos")]
    if start_hidden {
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
    app.run(|app, event| {
        // Clic dans le Dock, ou application relancée depuis le Finder
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
            window::show(app);
        }
        if let RunEvent::Exit = event {
            if let Some(s) = app.try_state::<SharedState>() {
                s.engine.lock().unwrap().close();
            }
            log::stop();
        }
        // Toutes les fenêtres fermées (ou détruites pour libérer la mémoire) : RustPorts reste près de l'horloge
        if let RunEvent::ExitRequested { api, code, .. } = event {
            let quitting = app.try_state::<SharedState>().is_some_and(|s| s.quitting.load(Ordering::SeqCst));
            if code.is_none() && !quitting {
                api.prevent_exit();
            }
        }
    });
}
