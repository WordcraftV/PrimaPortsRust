//! Fenêtre principale : créée à la demande, cachée à la fermeture puis détruite au bout de 30 s pour libérer
//! le moteur web. Taille, position, zoom et couleurs mémorisés comme dans la version 1.x (`window.json`).
use crate::{os, worker, SharedState};
use rustports_core::engine::write_atomic;
use rustports_core::log;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::window::Color;
use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

const LABEL: &str = "main";
const DESTROY_AFTER: Duration = Duration::from_secs(30);
/// Options du moteur web. D'abord celles de Tauri, que ce réglage remplace. Puis, hors ligne pour de bon : WebView2 ne trouve
/// aucun serveur. De lui-même, il en contacte deux chez Microsoft (réglages d'Edge, mises à jour de ses composants), avec un
/// identifiant fixe. L'interface n'en a pas besoin : Tauri la lui donne sans passer par le réseau.
const WEB_OPTIONS: &str = r#"--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --host-rules="MAP * ~NOTFOUND""#;
/// Hauteur de la barre du haut sur Mac, quel que soit le zoom de l'interface : ses trois boutons, eux, ne grandissent pas
#[cfg(target_os = "macos")]
const MAC_BAR: f64 = 60.0;
/// Fenêtre refusée par WebView2 : un essai par seconde, vingt au plus
const ATTEMPTS: u32 = 20;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Colors {
    pub bg: String,
    pub ink: String,
}

/// Réglages de la fenêtre (même fichier et mêmes clés que PrimaPorts 1.x)
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Layout {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub maximized: bool,
    pub zoom: Option<f64>,
    pub colors: Option<Colors>,
}

pub struct State {
    file: PathBuf,
    pub layout: Mutex<Layout>,
    /// Une mise en page a déjà été enregistrée (sinon : premier lancement, hauteur ajustée au contenu)
    saved: AtomicBool,
    last_blur: Mutex<Option<Instant>>,
    last_save: Mutex<Option<Instant>>,
    /// Incrémenté à chaque affichage : annule une destruction programmée
    generation: AtomicU64,
    visible: AtomicBool,
    /// Réduite dans la barre des tâches : l'interface arrête ses relevés, comme si elle était cachée
    minimized: AtomicBool,
    /// En plein écran, un Mac masque les boutons de la fenêtre : l'interface n'a plus à leur laisser de place
    fullscreen: AtomicBool,
    told_about_tray: AtomicBool,
}

pub fn is_hex(v: &str) -> bool {
    v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit())
}
fn color(hex: &str) -> Option<Color> {
    is_hex(hex).then(|| {
        let n = u32::from_str_radix(&hex[1..], 16).unwrap_or(0);
        Color((n >> 16) as u8, (n >> 8) as u8, n as u8, 255)
    })
}
const LIGHT: (&str, &str) = ("#f5f5f2", "#16181d");

impl State {
    pub fn load(dir: &Path) -> State {
        let file = dir.join("window.json");
        let layout: Option<Layout> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok());
        State {
            file,
            saved: AtomicBool::new(layout.as_ref().is_some_and(|l| l.width.is_some())),
            layout: Mutex::new(layout.unwrap_or_default()),
            last_blur: Mutex::new(None),
            last_save: Mutex::new(None),
            generation: AtomicU64::new(0),
            visible: AtomicBool::new(false),
            minimized: AtomicBool::new(false),
            fullscreen: AtomicBool::new(false),
            told_about_tray: AtomicBool::new(false),
        }
    }
    fn write(&self) {
        let l = self.layout.lock().unwrap().clone();
        let _ = write_atomic(&self.file, serde_json::to_string(&l).unwrap_or_default().as_bytes());
        *self.last_save.lock().unwrap() = Some(Instant::now());
        self.saved.store(true, Ordering::SeqCst);
    }
    pub fn colors(&self) -> (String, String) {
        match &self.layout.lock().unwrap().colors {
            Some(c) if is_hex(&c.bg) && is_hex(&c.ink) => (c.bg.clone(), c.ink.clone()),
            _ => (LIGHT.0.into(), LIGHT.1.into()),
        }
    }
    pub fn set_colors(&self, bg: &str, ink: &str) {
        self.layout.lock().unwrap().colors = Some(Colors { bg: bg.into(), ink: ink.into() });
        self.write();
    }
    pub fn zoom(&self) -> f64 {
        self.layout.lock().unwrap().zoom.unwrap_or(1.0)
    }
}

/// Sur Mac, RustPorts n'est dans le Dock que pendant que sa fenêtre est ouverte
fn in_dock(_app: &AppHandle, _on: bool) {
    #[cfg(target_os = "macos")]
    {
        os::in_dock(_app, _on);
        if _on {
            crate::icon::show_in_dock(); // macOS remet l'icône d'origine à chaque retour dans le Dock
        }
    }
}

fn state(app: &AppHandle) -> Option<tauri::State<'_, SharedState>> {
    app.try_state::<SharedState>()
}
pub fn get(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}
/// Affichée à l'écran (ni cachée, ni réduite)
pub fn visible(app: &AppHandle) -> bool {
    state(app).is_some_and(|s| s.window.visible.load(Ordering::SeqCst) && !s.window.minimized.load(Ordering::SeqCst))
}
pub fn minimized(app: &AppHandle) -> bool {
    state(app).is_some_and(|s| s.window.minimized.load(Ordering::SeqCst))
}
/// Prévient l'interface quand la fenêtre est réduite ou rétablie : WebView2 ne le lui dit pas toujours
fn note_minimized(app: &AppHandle, w: &WebviewWindow) {
    let Some(s) = state(app) else { return };
    let now = w.is_minimized().unwrap_or(false);
    if s.window.minimized.swap(now, Ordering::SeqCst) != now {
        let _ = app.emit("minimized", now);
        if !now {
            s.worker.refresh(); // données fraîches au retour
        }
    }
}
/// Un Mac n'annonce pas qu'une fenêtre est rangée dans le Dock, seulement qu'elle n'est plus active : on regarde juste après
fn check_minimized(_app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let app = _app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(900));
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(w) = get(&handle) {
                    note_minimized(&handle, &w);
                }
            });
        });
    }
}
fn note_fullscreen(app: &AppHandle, w: &WebviewWindow) {
    let Some(s) = state(app) else { return };
    let now = w.is_fullscreen().unwrap_or(false);
    if s.window.fullscreen.swap(now, Ordering::SeqCst) != now {
        let _ = app.emit("fullscreen", now);
    }
}
/// La fenêtre est sous les yeux de l'utilisateur (visible et au premier plan)
pub fn foreground(app: &AppHandle) -> bool {
    visible(app) && get(app).and_then(|w| w.is_focused().ok()).unwrap_or(false)
}

/// Affiche la fenêtre (la recrée si elle a été détruite). Elle apparaît quand l'interface est prête.
pub fn show(app: &AppHandle) {
    let Some(s) = state(app) else { return };
    s.window.generation.fetch_add(1, Ordering::SeqCst);
    in_dock(app, true);
    match get(app) {
        Some(w) => {
            let _ = w.unminimize();
            let _ = w.show();
            note_minimized(app, &w);
            let _ = w.set_focus();
            s.window.visible.store(true, Ordering::SeqCst);
        }
        None => create(app, 1),
    }
    s.worker.refresh(); // données fraîches à l'ouverture
}

/// Appelé quand l'interface a chargé ses données : la fenêtre s'affiche sans éclair ni page vide
pub fn reveal(app: &AppHandle) {
    let (Some(s), Some(w)) = (state(app), get(app)) else { return };
    if !s.window.visible.swap(true, Ordering::SeqCst) {
        let _ = w.show();
        let _ = w.set_focus();
        #[cfg(target_os = "macos")]
        if s.engine.lock().unwrap().settings.notify {
            os::ask_to_notify();
        }
    }
}

pub fn hide(app: &AppHandle) {
    let Some(s) = state(app) else { return };
    let Some(w) = get(app) else { return };
    save_bounds(app, &w, true);
    let _ = w.hide();
    s.window.visible.store(false, Ordering::SeqCst);
    in_dock(app, false);
    if !s.window.told_about_tray.swap(true, Ordering::SeqCst) {
        let t = s.text.lock().unwrap();
        // Bureau sans icônes près de l'horloge : la fenêtre se rouvre depuis le menu des applications
        let how = if os::tray_available() { "notif.stillRunningBody" } else { "notif.stillRunningNoTray" };
        let (title, body) = (t.t("notif.stillRunning", &[]), t.t(how, &[]));
        drop(t);
        worker::notify(app, &title, &body);
    }
    // Fenêtre toujours cachée 30 s plus tard : détruite, la mémoire du moteur web est rendue au système
    let generation = s.window.generation.load(Ordering::SeqCst);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(DESTROY_AFTER);
        let Some(s) = state(&app) else { return };
        if s.window.generation.load(Ordering::SeqCst) == generation && !s.window.visible.load(Ordering::SeqCst) {
            if let Some(w) = get(&app) {
                let _ = w.destroy();
            }
        }
    });
}

/// Arrête RustPorts pour de bon
pub fn quit(app: &AppHandle) {
    if let Some(s) = state(app) {
        s.quitting.store(true, Ordering::SeqCst);
    }
    app.exit(0);
}

/// Clic sur l'icône près de l'horloge ou raccourci : cache la fenêtre si elle est au premier plan, sinon l'affiche.
/// Cliquer sur l'icône retire le focus à la fenêtre juste avant : un « blur » très récent compte comme premier plan.
pub fn toggle(app: &AppHandle) {
    let Some(s) = state(app) else { return };
    let recent_blur = s.window.last_blur.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_millis(400));
    let focused = get(app).and_then(|w| w.is_focused().ok()).unwrap_or(false);
    if visible(app) && (focused || recent_blur) {
        hide(app);
    } else {
        show(app);
    }
}

fn initial_bounds(app: &AppHandle, s: &State) -> (f64, f64, Option<(f64, f64)>, f64) {
    let l = s.layout.lock().unwrap().clone();
    let monitors = app.available_monitors().unwrap_or_default();
    let primary = app.primary_monitor().ok().flatten().or_else(|| monitors.first().cloned());
    let (mx, my, mw, mh) = primary
        .map(|m| {
            let f = m.scale_factor();
            let a = m.work_area();
            (a.position.x as f64 / f, a.position.y as f64 / f, a.size.width as f64 / f, a.size.height as f64 / f)
        })
        .unwrap_or((0.0, 0.0, 1280.0, 800.0));
    // Petits écrans (portables à 125-150 %) : interface un peu plus dense pour tout voir sans défiler
    let zoom = l.zoom.unwrap_or_else(|| ((mh / 900.0 * 20.0).round() / 20.0).clamp(0.8, 1.0));
    if let (Some(w), Some(h)) = (l.width, l.height) {
        // Position ignorée si elle tombe hors des écrans actuels (écran externe débranché…)
        let pos = match (l.x, l.y) {
            (Some(x), Some(y)) => monitors
                .iter()
                .any(|m| {
                    let f = m.scale_factor();
                    let a = m.work_area();
                    let (ax, ay, aw, ah) = (a.position.x as f64 / f, a.position.y as f64 / f, a.size.width as f64 / f, a.size.height as f64 / f);
                    x < ax + aw - 80.0 && x + w > ax + 80.0 && y >= ay - 10.0 && y < ay + ah - 80.0
                })
                .then_some((x, y)),
            _ => None,
        };
        return (w, h, pos, zoom);
    }
    let w = (1240.0 * zoom + 40.0).min(mw - 64.0).round();
    let h = (mh * 0.92).min(900.0).round();
    (w, h, Some((mx + ((mw - w) / 2.0).round(), my + ((mh - h) / 2.0).round())), zoom)
}

fn create(app: &AppHandle, attempt: u32) {
    let Some(s) = state(app) else { return };
    let (w, h, pos, zoom) = initial_bounds(app, &s.window);
    s.window.layout.lock().unwrap().zoom = Some(zoom);
    let (bg, _) = s.window.colors();
    // Connus de la page dès sa première image : sinon, quand elle tarde à charger, elle s'affiche un instant dans la langue du
    // moteur web au lieu de celle qui est choisie
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut boot = json!({ "lang": s.lang().code(), "os": rustports_core::OS.to_lowercase(), "zoom": zoom });
    #[cfg(target_os = "macos")]
    let lights = os::lights(MAC_BAR);
    #[cfg(target_os = "macos")]
    {
        boot["lights"] = json!(lights.right);
    }
    let mut b = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title(rustports_core::PRODUCT)
        .inner_size(w, h)
        .min_inner_size(420.0, 480.0)
        .visible(false)
        .additional_browser_args(WEB_OPTIONS)
        .initialization_script(format!("window.rustportsBoot={boot}"))
        // Glisser-déposer HTML (schéma du PC) au lieu du dépôt de fichiers de Tauri
        .disable_drag_drop_handler()
        // L'interface ne quitte jamais ses propres pages (un lien ou un fichier glissé n'est pas ouvert)
        .on_navigation(|url| url.host_str() == Some("tauri.localhost") || (url.scheme() == "tauri" && url.host_str() == Some("localhost")));
    // Barre de titre dessinée par l'interface. Sur Mac, elle garde les trois boutons du système, posés dessus
    #[cfg(not(target_os = "macos"))]
    {
        b = b.decorations(false);
    }
    #[cfg(target_os = "macos")]
    {
        b = b.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true).traffic_light_position(LogicalPosition::new(lights.x, lights.y)).accept_first_mouse(true);
    }
    if let Some(c) = color(&bg) {
        b = b.background_color(c);
    }
    if let Some((x, y)) = pos {
        b = b.position(x, y);
    } else {
        b = b.center();
    }
    let win = match b.build() {
        Ok(w) => w,
        Err(e) => return retry(app, attempt, &e.to_string()),
    };
    if attempt > 1 {
        log::write(&format!("fenêtre créée à l'essai {attempt}"));
    }
    if let Some(icon) = crate::icon::window_icon(app) {
        let _ = win.set_icon(icon);
    }
    let _ = win.set_zoom(zoom);
    if s.window.layout.lock().unwrap().maximized {
        let _ = win.maximize();
    }
    let handle = app.clone();
    win.on_window_event(move |e| match e {
        // Fermer = cacher près de l'horloge ; « Quitter » est dans le menu de l'icône
        WindowEvent::CloseRequested { api, .. } => {
            let quitting = state(&handle).is_some_and(|s| s.quitting.load(Ordering::SeqCst));
            if !quitting {
                api.prevent_close();
                hide(&handle);
            }
        }
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            if let Some(w) = get(&handle) {
                note_minimized(&handle, &w);
                note_fullscreen(&handle, &w);
                save_bounds(&handle, &w, false);
            }
        }
        WindowEvent::Focused(false) => {
            if let Some(s) = state(&handle) {
                *s.window.last_blur.lock().unwrap() = Some(Instant::now());
            }
            check_minimized(&handle);
        }
        #[cfg(target_os = "macos")]
        WindowEvent::Focused(true) => check_minimized(&handle),
        WindowEvent::Destroyed => {
            if let Some(s) = state(&handle) {
                s.window.visible.store(false, Ordering::SeqCst);
                s.window.minimized.store(false, Ordering::SeqCst);
            }
        }
        _ => {}
    });
    // Filet de sécurité : si l'interface tarde à se signaler, la fenêtre s'affiche quand même
    let app = app.clone();
    let generation = s.window.generation.load(Ordering::SeqCst);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(2500));
        if state(&app).is_some_and(|s| s.window.generation.load(Ordering::SeqCst) == generation) {
            reveal(&app);
        }
    });
}

/// WebView2 peut refuser la fenêtre un instant, par exemple si un moteur web lancé avec d'autres options tourne encore. On
/// réessaie, sauf si l'utilisateur l'a déjà fait.
fn retry(app: &AppHandle, attempt: u32, error: &str) {
    if attempt == 1 || attempt >= ATTEMPTS {
        log::write(&format!("fenêtre impossible à créer (moteur web ?), essai {attempt} : {error}"));
    }
    let Some(s) = state(app).filter(|_| attempt < ATTEMPTS) else { return };
    let (app, generation) = (app.clone(), s.window.generation.load(Ordering::SeqCst));
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(1));
        if get(&app).is_none() && state(&app).is_some_and(|s| s.window.generation.load(Ordering::SeqCst) == generation) {
            create(&app, attempt + 1);
        }
    });
}

/// Mémorise taille et position (au plus deux fois par seconde pendant un déplacement ; tout de suite si `now`)
fn save_bounds(app: &AppHandle, w: &WebviewWindow, now: bool) {
    let Some(s) = state(app) else { return };
    let maximized = w.is_maximized().unwrap_or(false);
    let minimized = w.is_minimized().unwrap_or(false);
    let fullscreen = cfg!(target_os = "macos") && w.is_fullscreen().unwrap_or(false);
    {
        let mut l = s.window.layout.lock().unwrap();
        l.maximized = maximized;
        if !maximized && !minimized && !fullscreen {
            let f = w.scale_factor().unwrap_or(1.0);
            if let (Ok(p), Ok(sz)) = (w.outer_position(), w.inner_size()) {
                let at = |v: i32| os::knows_window_position().then(|| (v as f64 / f).round());
                (l.x, l.y) = (at(p.x), at(p.y));
                l.width = Some((sz.width as f64 / f).round());
                l.height = Some((sz.height as f64 / f).round());
            }
        }
    }
    let recent = s.window.last_save.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_millis(500));
    if now || !recent {
        s.window.write();
    }
}

/// Hauteur du contenu mesurée par l'interface : au premier lancement, la fenêtre s'y ajuste
pub fn fit_to_content(app: &AppHandle, css_height: f64) {
    let (Some(s), Some(w)) = (state(app), get(app)) else { return };
    if s.window.saved.load(Ordering::SeqCst) || w.is_maximized().unwrap_or(false) || !(css_height > 0.0 && css_height < 20000.0) {
        return;
    }
    let Ok(Some(m)) = w.current_monitor() else { return };
    let f = m.scale_factor();
    let a = m.work_area();
    let (ay, ah) = (a.position.y as f64 / f, a.size.height as f64 / f);
    let width = w.inner_size().map(|sz| sz.width as f64 / f).unwrap_or(1000.0);
    let h = (css_height * s.window.zoom()).ceil().clamp(480.0, ah - 24.0);
    let _ = w.set_size(LogicalSize::new(width, h));
    if let Ok(p) = w.outer_position() {
        let _ = w.set_position(LogicalPosition::new(p.x as f64 / f, (ay + ((ah - h) / 2.0).round()).clamp(ay, ay + ah - h)));
    }
    save_bounds(app, &w, true);
}

/// Ctrl + / Ctrl - / Ctrl 0 : zoom de l'interface, mémorisé
pub fn set_zoom(app: &AppHandle, step: &str) -> f64 {
    let Some(s) = state(app) else { return 1.0 };
    let z = s.window.zoom();
    let z = match step {
        "in" => z + 0.05,
        "out" => z - 0.05,
        _ => 1.0,
    };
    let z = ((z * 20.0).round() / 20.0).clamp(0.7, 1.5);
    s.window.layout.lock().unwrap().zoom = Some(z);
    if let Some(w) = get(app) {
        let _ = w.set_zoom(z);
    }
    s.window.write();
    z
}

/// Fond de la fenêtre accordé à l'apparence choisie (pas d'éclair blanc au démarrage en thème sombre)
pub fn set_theme(app: &AppHandle, bg: &str, ink: &str) {
    let Some(s) = state(app) else { return };
    if !(is_hex(bg) && is_hex(ink)) {
        return;
    }
    s.window.set_colors(bg, ink);
    if let (Some(w), Some(c)) = (get(app), color(bg)) {
        let _ = w.set_background_color(Some(c));
    }
}
