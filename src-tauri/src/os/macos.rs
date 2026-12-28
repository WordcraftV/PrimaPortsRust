//! Réglages propres au Mac, selon ses usages : données dans la Bibliothèque de l'utilisateur, démarrage par un « agent » à son nom,
//! notifications avec l'accord de l'utilisateur, présence dans le Dock seulement quand la fenêtre est ouverte.
#[path = "macos_banner.rs"]
mod banner;

use crate::{window, SharedState};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSBackingStoreType, NSImage, NSWindow, NSWindowButton, NSWindowStyleMask};
use objc2_foundation::{NSBundle, NSData, NSError, NSLocale, NSPoint, NSRect, NSSize, NSString, NSURL, NSUUID};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNMutableNotificationContent, UNNotification, UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationResponse, UNNotificationSettings, UNNotificationSound,
    UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use rustports_core::{log, PRODUCT};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, Once, OnceLock};
use std::time::{Duration, Instant};
use tauri::{ActivationPolicy, AppHandle, Emitter, Manager};

fn library() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Library")
}
/// Charge une bibliothèque d'Apple au premier usage seulement : RustPorts reste léger tant qu'elle ne sert pas
fn load(framework: &str) -> bool {
    let Ok(path) = std::ffi::CString::new(format!("/System/Library/Frameworks/{framework}.framework/{framework}")) else { return false };
    unsafe { !libc::dlopen(path.as_ptr(), libc::RTLD_LAZY).is_null() }
}

pub fn prepare() {}

/// Dossier des données, réservé à l'utilisateur : il contient l'historique de ses appareils
pub fn data_dir(_: &str, _: bool) -> Option<(PathBuf, Option<&'static str>)> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = library().join("Application Support").join(PRODUCT);
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir);
    Some((dir, None))
}
/// Aucune version précédente sur Mac : rien n'a été repris
pub fn forget_adopted_history() {}

// ------------------------------------------------------------------ démarrage avec la session
fn identifier() -> String {
    NSBundle::mainBundle().bundleIdentifier().map(|i| i.to_string()).unwrap_or_else(|| "io.github.wordcraftv.rustports".into())
}
fn agent() -> PathBuf {
    library().join("LaunchAgents").join(format!("{}.plist", identifier()))
}
/// Lancé depuis l'image disque, ou depuis une copie provisoire que fait macOS quand l'application n'a pas été rangée : ce chemin
/// n'existera plus au prochain démarrage
fn is_misplaced(program: &Path) -> bool {
    let p = program.to_string_lossy();
    p.starts_with("/Volumes/") || p.contains("/AppTranslocation/")
}
pub fn misplaced() -> bool {
    std::env::current_exe().is_ok_and(|p| is_misplaced(&p))
}
fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn agent_text(program: &Path, id: &str) -> String {
    let (program, id) = (xml(&program.to_string_lossy()), xml(id));
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{id}</string>
	<key>AssociatedBundleIdentifiers</key>
	<string>{id}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{program}</string>
		<string>--hidden</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>LimitLoadToSessionType</key>
	<string>Aqua</string>
	<key>ProcessType</key>
	<string>Interactive</string>
</dict>
</plist>
"#
    )
}
/// L'utilisateur a coupé RustPorts dans Réglages → Ouverture : macOS garde le fichier, mais ne le lance plus
fn refused_by_user(file: &Path) -> bool {
    const REQUIRES_APPROVAL: isize = 2;
    if !load("ServiceManagement") {
        return false;
    }
    let Some(class) = AnyClass::get(c"SMAppService") else { return false };
    let url = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    let status: isize = unsafe { msg_send![class, statusForLegacyURL: &*url] };
    status == REQUIRES_APPROVAL
}

pub fn open_at_login() -> bool {
    let Ok(program) = std::env::current_exe() else { return false };
    let file = agent();
    std::fs::read_to_string(&file).is_ok_and(|t| t == agent_text(&program, &identifier())) && !refused_by_user(&file)
}
pub fn set_open_at_login(on: bool) -> bool {
    let file = agent();
    match std::env::current_exe() {
        Ok(program) if on && !is_misplaced(&program) => {
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = std::fs::write(&file, agent_text(&program, &identifier()));
        }
        _ => {
            let _ = std::fs::remove_file(&file);
        }
    }
    open_at_login()
}

// ------------------------------------------------------------------ système
fn sysctl(key: &std::ffi::CStr) -> String {
    let (mut buf, mut len) = ([0u8; 128], 128usize);
    let ok = unsafe { libc::sysctlbyname(key.as_ptr(), buf.as_mut_ptr() as *mut _, &mut len, std::ptr::null_mut(), 0) } == 0;
    if ok { String::from_utf8_lossy(&buf[..len.min(128)]).trim_matches('\0').to_string() } else { String::new() }
}
/// Version du système, pour le journal de diagnostic
pub fn version() -> String {
    format!("macOS {} ({}) · {} · {}", sysctl(c"kern.osproductversion"), sysctl(c"kern.osversion"), sysctl(c"hw.model"), std::env::consts::ARCH)
}
/// Première langue choisie dans les Réglages (« fr-FR »)
pub fn locale() -> String {
    NSLocale::preferredLanguages().firstObject().map(|l| l.to_string()).unwrap_or_default()
}
/// La barre des menus affiche toujours l'icône
pub fn tray_available() -> bool {
    true
}
/// Un raccourci global est toujours possible : aucune commande à indiquer
pub fn shortcut_command() -> Option<String> {
    None
}
pub fn knows_window_position() -> bool {
    true
}

/// Dans le Dock et le sélecteur d'applications quand la fenêtre est ouverte ; seulement dans la barre des menus sinon
pub fn in_dock(app: &AppHandle, on: bool) {
    let _ = app.set_activation_policy(if on { ActivationPolicy::Regular } else { ActivationPolicy::Accessory });
}
/// Logo choisi par l'utilisateur, dans le Dock ; `None` : celui de l'application
pub fn set_dock_icon(png: Option<&[u8]>) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let image = png.and_then(|b| NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(b)));
    unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(image.as_deref()) };
}

/// Les trois boutons d'une fenêtre, posés sur une barre plus haute que la barre de titre
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lights {
    /// Position à donner à Tauri pour qu'ils soient centrés dans cette barre
    pub x: f64,
    pub y: f64,
    /// Fin du troisième bouton, depuis le bord de la fenêtre
    pub right: f64,
}
/// Bouton de macOS : largeur, hauteur, écart d'un bouton au suivant, milieu depuis le bas de la barre de titre
type Button = (f64, f64, f64, f64);
const MACOS_26: Button = (14.0, 14.0, 23.0, 16.0);

fn placed((width, height, gap, middle): Button, bar: f64) -> Lights {
    const X: f64 = 20.0;
    Lights { x: X, y: bar / 2.0 - height + middle, right: X + 2.0 * gap + width }
}
/// Taille et écart changent avec la version de macOS : mesurés, la première fois, sur une fenêtre qui n'est jamais affichée
pub fn lights(bar: f64) -> Lights {
    static KNOWN: OnceLock<Button> = OnceLock::new();
    let measured = || {
        let mtm = MainThreadMarker::new()?;
        let style = NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable | NSWindowStyleMask::FullSizeContentView;
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(640.0, 480.0));
        let window = unsafe { NSWindow::initWithContentRect_styleMask_backing_defer(mtm.alloc(), frame, style, NSBackingStoreType::Buffered, true) };
        unsafe { window.setReleasedWhenClosed(false) }; // rendue une seule fois, par nous
        let at = |b| window.standardWindowButton(b).map(|b| b.frame());
        let (close, next) = (at(NSWindowButton::CloseButton)?, at(NSWindowButton::MiniaturizeButton)?);
        let gap = next.origin.x - close.origin.x;
        (gap > close.size.width).then_some((close.size.width, close.size.height, gap, close.origin.y + close.size.height / 2.0))
    };
    let button = KNOWN.get().copied().or_else(|| measured().map(|m| *KNOWN.get_or_init(|| m)));
    placed(button.unwrap_or(MACOS_26), bar)
}

// ------------------------------------------------------------------ notifications
static APP: OnceLock<AppHandle> = OnceLock::new();

define_class!(
    /// Reçoit les questions de macOS sur nos notifications
    #[unsafe(super(NSObject))]
    #[name = "RustPortsNotificationDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    impl Delegate {
        /// Clic sur une bannière de RustPorts
        #[unsafe(method(openFromBanner:))]
        fn open_from_banner(&self, _: Option<&AnyObject>) {
            banner::close_all();
            if let Some(app) = APP.get() {
                window::show(app);
            }
        }
    }

    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// Affichée même si RustPorts est l'application active : la fenêtre peut être fermée
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(&self, _center: &UNUserNotificationCenter, _notification: &UNNotification, done: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>) {
            done.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List | UNNotificationPresentationOptions::Sound,));
        }

        /// Clic sur une notification : la fenêtre s'ouvre
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(&self, _center: &UNUserNotificationCenter, _response: &UNNotificationResponse, done: &block2::DynBlock<dyn Fn()>) {
            if let Some(app) = APP.get() {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || window::show(&handle));
            }
            done.call(());
        }
    }
);

/// Centre de notifications ; rien si le programme est lancé hors de son application (essais), où Apple l'interdit
fn center() -> Option<Retained<UNUserNotificationCenter>> {
    let bundle = NSBundle::mainBundle();
    (bundle.bundleIdentifier().is_some() && bundle.bundlePath().to_string().ends_with(".app")).then(UNUserNotificationCenter::currentNotificationCenter)
}
/// À faire au démarrage : un clic sur une notification peut relancer l'application
pub fn register_notifications(app: &AppHandle, _: &str) {
    let _ = APP.set(app.clone());
    if let Some(c) = center() {
        let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::alloc(), init] };
        c.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        DELEGATE.set(Some(delegate)); // le centre ne le garde pas lui-même
    }
}
thread_local! {
    static DELEGATE: RefCell<Option<Retained<Delegate>>> = const { RefCell::new(None) };
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Answer {
    Allowed,
    /// L'utilisateur a dit non : RustPorts se tait
    Refused,
    /// Question restée sans réponse, ou que macOS n'a pas posée : RustPorts affiche ses propres bannières
    Unavailable,
}
static ANSWER: Mutex<Option<Answer>> = Mutex::new(None);
pub fn notifications_blocked() -> bool {
    *ANSWER.lock().unwrap_or_else(|e| e.into_inner()) == Some(Answer::Refused)
}
fn note(answer: Answer, why: &str) {
    if ANSWER.lock().unwrap_or_else(|e| e.into_inner()).replace(answer) != Some(answer) {
        log::write(&format!("notifications {}{why}", match answer {
            Answer::Allowed => "autorisées",
            Answer::Refused => "refusées",
            Answer::Unavailable => "indisponibles, remplacées par des bannières",
        }));
        if let Some(app) = APP.get() {
            let _ = app.emit("notify-blocked", answer == Answer::Refused); // les réglages disent où les autoriser
        }
    }
}
/// Suite donnée une fois la réponse connue, sur un fil choisi par macOS. La première fois, il pose la question à l'utilisateur
fn ask(then: impl Fn(Answer) + Send + Sync + 'static) {
    let Some(c) = center() else { return };
    let then = Arc::new(then);
    // Question déjà restée sans réponse : ne pas la reposer à chaque branchement, voir seulement si les Réglages ont changé
    if *ANSWER.lock().unwrap_or_else(|e| e.into_inner()) == Some(Answer::Unavailable) {
        return look(&c, String::new(), then);
    }
    let answered = block2::RcBlock::new(move |granted: Bool, error: *mut NSError| {
        if granted.as_bool() {
            note(Answer::Allowed, "");
            return then(Answer::Allowed);
        }
        let why = unsafe { error.as_ref() }.map(|e| format!(" ({} {})", e.domain(), e.code())).unwrap_or_default();
        if let Some(c) = center() {
            look(&c, why, then.clone());
        }
    });
    c.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert | UNAuthorizationOptions::Sound, &answered);
}
/// Réponse d'après les Réglages de macOS
fn look(c: &UNUserNotificationCenter, why: String, then: Arc<impl Fn(Answer) + Send + Sync + 'static>) {
    let status = block2::RcBlock::new(move |s: NonNull<UNNotificationSettings>| {
        let answer = match unsafe { s.as_ref() }.authorizationStatus() {
            UNAuthorizationStatus::NotDetermined => Answer::Unavailable,
            UNAuthorizationStatus::Denied => Answer::Refused,
            _ => Answer::Allowed,
        };
        note(answer, &why);
        then(answer);
    });
    c.getNotificationSettingsWithCompletionHandler(&status);
}
/// Question posée à la première ouverture de la fenêtre, quand l'utilisateur est devant : posée au premier branchement, elle
/// passerait inaperçue, et rien ne serait affiché tant qu'il n'y a pas répondu
pub fn ask_to_notify() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| ask(|_| {}));
}
pub fn notify(app: &AppHandle, title: &str, body: &str) {
    let (app, title, body, asked) = (app.clone(), title.to_string(), body.to_string(), Instant::now());
    ask(move |answer| {
        // La réponse a pu tarder : ce qui date n'intéresse plus
        if answer == Answer::Refused || asked.elapsed() > Duration::from_secs(60) {
            return;
        }
        if answer == Answer::Unavailable {
            let (handle, title, body) = (app.clone(), title.clone(), body.clone());
            let _ = app.run_on_main_thread(move || {
                DELEGATE.with_borrow(|d| {
                    if let Some(d) = d {
                        banner::show(&handle, &title, &body, d);
                    }
                })
            });
            return;
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&title));
        content.setBody(&NSString::from_str(&body));
        content.setSound(Some(&UNNotificationSound::defaultSound()));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(&NSUUID::UUID().UUIDString(), &content, None);
        let sent = block2::RcBlock::new(|error: *mut NSError| {
            if let Some(e) = unsafe { error.as_ref() } {
                log::write(&format!("notification refusée ({} {})", e.domain(), e.code()));
            }
        });
        if let Some(c) = center() {
            c.addNotificationRequest_withCompletionHandler(&request, Some(&sent));
        }
    });
}

// ------------------------------------------------------------------ nom du réseau Wi‑Fi
/// macOS réserve le nom du réseau aux applications autorisées à utiliser la localisation. Demandé seulement quand l'utilisateur
/// veut voir ce nom ; RustPorts ne lit jamais sa position. À appeler sur le fil principal.
pub fn ask_wifi_name(app: &AppHandle) {
    const NOT_ASKED: i32 = 0;
    if !load("CoreLocation") {
        return;
    }
    let Some(class) = AnyClass::get(c"CLLocationManager") else { return };
    let manager: Retained<AnyObject> = unsafe { msg_send![class, new] };
    let status = |m: &AnyObject| -> i32 { unsafe { msg_send![m, authorizationStatus] } };
    if status(&manager) != NOT_ASKED {
        return;
    }
    let _: () = unsafe { msg_send![&*manager, requestWhenInUseAuthorization] };
    std::mem::forget(manager); // la question disparaîtrait avec lui
    let app = app.clone();
    std::thread::spawn(move || {
        // La réponse vient quand l'utilisateur le veut : la fiche se met à jour à ce moment-là
        for _ in 0..180 {
            std::thread::sleep(Duration::from_secs(1));
            let answered = AnyClass::get(c"CLLocationManager").is_some_and(|c| {
                let m: Retained<AnyObject> = unsafe { msg_send![c, new] };
                status(&m) != NOT_ASKED
            });
            if answered {
                app.state::<SharedState>().worker.refresh();
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boutons_centres_dans_la_barre() {
        // Milieu du bouton depuis le haut : hauteur que Tauri donne à la barre de titre, moins le milieu depuis le bas
        let middle = |b: Button| b.1 + placed(b, 60.0).y - b.3;
        let macos_13: Button = (14.0, 16.0, 20.0, 14.0);
        assert_eq!((middle(MACOS_26), middle(macos_13)), (30.0, 30.0));
        assert_eq!((placed(MACOS_26, 60.0).right, placed(macos_13, 60.0).right), (80.0, 74.0));
    }

    #[test]
    fn demarrage_avec_la_session() {
        let text = agent_text(Path::new("/Applications/Mes <outils> & co/RustPorts.app/Contents/MacOS/RustPorts"), "io.github.wordcraftv.rustports");
        assert!(text.contains("<string>/Applications/Mes &lt;outils&gt; &amp; co/RustPorts.app/Contents/MacOS/RustPorts</string>\n\t\t<string>--hidden</string>"));
        assert!(!is_misplaced(Path::new("/Applications/RustPorts.app/Contents/MacOS/RustPorts")));
        assert!(is_misplaced(Path::new("/Volumes/RustPorts/RustPorts.app/Contents/MacOS/RustPorts")), "lancé depuis l'image disque");
        assert!(is_misplaced(Path::new("/private/var/folders/x/AppTranslocation/1-2/d/RustPorts.app/Contents/MacOS/RustPorts")));
    }
}
