//! Ce que le bureau sait afficher.
use std::time::Duration;
use zbus::blocking::connection::Builder;

/// Un programme du bureau affiche-t-il les icônes près de l'horloge ? (protocole StatusNotifierItem : KDE, XFCE, Cinnamon,
/// Ubuntu… ; GNOME seul ne le fait pas)
pub fn tray_available() -> bool {
    let ask = || -> zbus::Result<bool> {
        let bus = Builder::session()?.method_timeout(Duration::from_secs(2)).build()?;
        let m = bus.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &("org.kde.StatusNotifierWatcher",))?;
        m.body().deserialize()
    };
    ask().unwrap_or(false)
}
