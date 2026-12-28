//! Bannière dessinée par RustPorts, tant que l'utilisateur n'a pas répondu à la question de macOS sur ses notifications : jusque-là,
//! macOS n'en affiche aucune.
use super::Delegate;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{msg_send, sel, AnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSClickGestureRecognizer, NSColor, NSFont, NSImage, NSImageView, NSPanel, NSScreen, NSStatusWindowLevel, NSTextField, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSData, NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};
use std::time::Duration;
use tauri::AppHandle;

const WIDTH: f64 = 340.0;
/// Entre le bord et le contenu, puis côté de l'icône
const PAD: f64 = 14.0;
const ICON: f64 = 36.0;
const GAP: f64 = 10.0;
/// Au-delà, les suivantes attendraient hors de vue
const AT_ONCE: usize = 4;
const SHOWN_FOR: Duration = Duration::from_secs(6);

thread_local! {
    static SHOWN: RefCell<Vec<(u64, Retained<NSPanel>)>> = const { RefCell::new(Vec::new()) };
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

/// En haut à droite de l'écran principal, sous les précédentes. Disparaît seule ; un clic ouvre RustPorts (`target`). À appeler sur
/// le fil principal.
pub fn show(app: &AppHandle, title: &str, body: &str, target: &Delegate) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(screen) = NSScreen::screens(mtm).firstObject().map(|s| s.visibleFrame()) else { return };
    let (count, lowest) = SHOWN.with_borrow(|l| (l.len(), l.iter().map(|(_, p)| p.frame().origin.y).fold(f64::INFINITY, f64::min)));
    if count >= AT_ONCE {
        return;
    }
    let text_x = PAD + ICON + GAP;
    let text_w = WIDTH - text_x - PAD;
    let label = |text: &str, bold: bool, lines: isize| {
        let l = NSTextField::wrappingLabelWithString(&NSString::from_str(text), mtm);
        l.setSelectable(false); // sinon, un clic sur le texte n'ouvrirait pas RustPorts
        let font = if bold { NSFont::boldSystemFontOfSize(13.0) } else { NSFont::systemFontOfSize(12.0) };
        l.setFont(Some(&font));
        if !bold {
            l.setTextColor(Some(&NSColor::secondaryLabelColor()));
        }
        l.setMaximumNumberOfLines(lines);
        l.setPreferredMaxLayoutWidth(text_w);
        let size: NSSize = unsafe { msg_send![&*l, intrinsicContentSize] };
        (l, size.height.ceil())
    };
    let ((title, title_h), (body, body_h)) = (label(title, true, 2), label(body, false, 4));
    let text_h = title_h + 2.0 + body_h;
    let height = text_h.max(ICON) + 2.0 * PAD;
    let y = lowest.min(screen.origin.y + screen.size.height) - GAP - height;
    if y < screen.origin.y {
        return;
    }
    let frame = rect(screen.origin.x + screen.size.width - WIDTH - GAP, y, WIDTH, height);

    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(NSPanel::alloc(mtm), frame, NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel, NSBackingStoreType::Buffered, false);
    unsafe { panel.setReleasedWhenClosed(false) }; // rendue une seule fois, par nous
    panel.setLevel(NSStatusWindowLevel + 1);
    panel.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle);
    panel.setHidesOnDeactivate(false);
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));

    // Même matière que les menus du Mac : claire ou sombre selon ses réglages
    let back = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), rect(0.0, 0.0, WIDTH, height));
    back.setMaterial(NSVisualEffectMaterial::Popover);
    back.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
    back.setState(NSVisualEffectState::Active);
    back.setWantsLayer(true);
    unsafe {
        let layer: Option<Retained<AnyObject>> = msg_send![&*back, layer];
        if let Some(layer) = layer {
            let _: () = msg_send![&*layer, setCornerRadius: 16.0f64];
            let _: () = msg_send![&*layer, setMasksToBounds: true];
        }
    }
    if let Some(image) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&crate::icon::banner_png())) {
        image.setSize(NSSize::new(ICON, ICON));
        let icon = NSImageView::imageViewWithImage(&image, mtm);
        icon.setFrame(rect(PAD, (height - ICON) / 2.0, ICON, ICON));
        back.addSubview(&icon);
    }
    let bottom = (height - text_h) / 2.0; // l'axe vertical d'un Mac part du bas
    body.setFrame(rect(text_x, bottom, text_w, body_h));
    title.setFrame(rect(text_x, bottom + body_h + 2.0, text_w, title_h));
    back.addSubview(&title);
    back.addSubview(&body);
    let click = unsafe { NSClickGestureRecognizer::initWithTarget_action(NSClickGestureRecognizer::alloc(mtm), Some(target), Some(sel!(openFromBanner:))) };
    back.addGestureRecognizer(&click);
    panel.setContentView(Some(&back));
    panel.setHasShadow(true);
    panel.orderFrontRegardless();

    let id = NEXT.replace(NEXT.get() + 1);
    SHOWN.with_borrow_mut(|l| l.push((id, panel)));
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(SHOWN_FOR);
        let _ = app.run_on_main_thread(move || close(|n| n == id));
    });
}

fn close(which: impl Fn(u64) -> bool) {
    let gone: Vec<Retained<NSPanel>> = SHOWN.with_borrow_mut(|l| {
        let (out, kept) = std::mem::take(l).into_iter().partition(|(id, _)| which(*id));
        *l = kept;
        let out: Vec<(u64, Retained<NSPanel>)> = out;
        out.into_iter().map(|(_, p)| p).collect()
    });
    gone.iter().for_each(|p| p.orderOut(None));
}
pub fn close_all() {
    close(|_| true);
}
