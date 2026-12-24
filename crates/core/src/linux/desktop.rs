//! Ce que le bureau sait afficher.
use std::time::Duration;
use zbus::blocking::connection::Builder;
use zbus::blocking::Connection;

fn session() -> zbus::Result<Connection> {
    Builder::session()?.method_timeout(Duration::from_secs(2)).build()
}

/// Un programme du bureau affiche-t-il les icônes près de l'horloge ? (protocole StatusNotifierItem : KDE, XFCE, Cinnamon,
/// Ubuntu… ; GNOME seul ne le fait pas)
pub fn tray_available() -> bool {
    let ask = || -> zbus::Result<bool> {
        let m = session()?.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &("org.kde.StatusNotifierWatcher",))?;
        m.body().deserialize()
    };
    ask().unwrap_or(false)
}

/// Texte d'une notification, à afficher tel quel. La plupart des bureaux y lisent des balises (gras, liens, images), et le nom
/// d'un appareil piégé peut en contenir. Ceux qui n'en lisent pas afficheraient « &amp; » : il faut demander.
pub fn notification_body(text: &str) -> String {
    if !text.contains(['&', '<', '>']) || !reads_markup() {
        return text.into();
    }
    escape(text)
}
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
fn reads_markup() -> bool {
    let ask = || -> zbus::Result<Vec<String>> {
        let m = session()?.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "GetCapabilities", &())?;
        m.body().deserialize()
    };
    ask().map_or(true, |c| c.iter().any(|x| x == "body-markup"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn nom_d_appareil_jamais_lu_comme_une_balise() {
        assert_eq!(super::escape(r#"<a href="http://x">Bang & Co</a>"#), r#"&lt;a href="http://x"&gt;Bang &amp; Co&lt;/a&gt;"#);
        assert_eq!(super::notification_body("Clé « Photos »"), "Clé « Photos »");
    }
}
