//! Textes affichés hors de la fenêtre : menu de l'icône près de l'horloge et notifications.
//! Ils sont repris tels quels de `ui/i18n.js` (un test de `npm test` vérifie qu'ils restent identiques), y compris ceux
//! qui changent sous Linux ou sur Mac (clés « …@linux », « …@macos »).
use crate::engine::Engine;
use crate::model::{Advice, Device, Port, Snapshot};

/// (clé, français, anglais)
pub const STRINGS: &[(&str, &str, &str)] = &[
    ("tray.open", "Ouvrir {product}", "Open {product}"),
    ("tray.refresh", "Réanalyser", "Rescan"),
    ("tray.login", "Lancer au démarrage de {os}", "Start with {os}"),
    ("tray.login@linux", "Lancer au démarrage du PC", "Start when I log in"),
    ("tray.login@macos", "Lancer à l’ouverture de session", "Open at login"),
    ("tray.quit", "Quitter", "Quit"),
    ("tray.tooltip", "{product} — {n} port actif", "{product} — {n} active port"),
    ("tray.tooltipMany", "{product} — {n} ports actifs", "{product} — {n} active ports"),
    ("notif.stillRunning", "{product} reste actif", "{product} is still running"),
    ("notif.stillRunningBody", "Il continue de surveiller vos ports depuis la zone de notification.", "It keeps watching your ports from the notification area."),
    ("notif.stillRunningBody@macos", "Il continue de surveiller vos ports depuis la barre des menus, en haut de l’écran.", "It keeps watching your ports from the menu bar, at the top of the screen."),
    ("notif.stillRunningNoTray", "Il continue de surveiller vos ports. Pour rouvrir sa fenêtre, relancez {product} depuis le menu des applications.", "It keeps watching your ports. To open its window again, start {product} from the applications menu."),
    (
        "start.former",
        "PrimaPorts est encore ouvert. Quittez‑le : clic droit sur son icône près de l’horloge, puis « Quitter ». Cliquez ensuite sur OK : {product} reprendra vos réglages, votre activité et votre schéma du PC.",
        "PrimaPorts is still open. Quit it: right-click its icon next to the clock, then “Quit”. Then click OK: {product} will take over your settings, your activity and your PC map.",
    ),
    ("ev.added", "Branché", "Plugged in"),
    ("ev.removed", "Débranché", "Unplugged"),
    ("name.charger", "Chargeur secteur", "AC charger"),
    ("name.mains", "Alimentation secteur", "Mains power"),
    ("name.jackOut", "Casque ou enceintes", "Headphones or speakers"),
    ("name.jackIn", "Micro", "Microphone"),
    ("name.dock", "Station d’accueil USB‑C", "USB‑C dock"),
    ("name.usbTether", "Partage de connexion du téléphone (USB)", "Phone tethering (USB)"),
    ("name.dockUsb", "Station d’accueil USB", "USB dock"),
    ("name.dockTb", "Station d’accueil Thunderbolt", "Thunderbolt dock"),
    ("name.adapter", "Adaptateur multiport USB‑C", "USB‑C multiport adapter"),
    ("port.magsafe", "MagSafe", "MagSafe"),
    ("port.sd", "Carte SD", "SD card"),
    ("name.sdCard", "Carte SD", "SD card"),
    ("name.disk", "Disque externe", "External drive"),
    ("name.virtualDisplay", "Écran sans fil (AirPlay, Sidecar)", "Wireless display (AirPlay, Sidecar)"),
    ("port.place.left", "à gauche", "left"),
    ("port.place.right", "à droite", "right"),
    ("port.place.back", "à l’arrière", "back"),
    ("port.place.front", "à l’avant", "front"),
    ("port.place.top", "en haut", "top"),
    ("port.place.bottom", "en bas", "bottom"),
    ("port.place.middle", "au milieu", "middle"),
    ("port.place.left-back", "à gauche, vers l’écran", "left, near the screen"),
    ("port.place.left-front", "à gauche, vers vous", "left, near you"),
    ("port.place.right-back", "à droite, vers l’écran", "right, near the screen"),
    ("port.place.right-front", "à droite, vers vous", "right, near you"),
    ("mac.about", "À propos de {product}", "About {product}"),
    ("mac.settings", "Réglages…", "Settings…"),
    ("mac.hide", "Masquer {product}", "Hide {product}"),
    ("mac.hideOthers", "Masquer les autres", "Hide Others"),
    ("mac.showAll", "Tout afficher", "Show All"),
    ("mac.quit", "Quitter {product}", "Quit {product}"),
    ("mac.edit", "Édition", "Edit"),
    ("mac.undo", "Annuler", "Undo"),
    ("mac.redo", "Rétablir", "Redo"),
    ("mac.cut", "Couper", "Cut"),
    ("mac.copy", "Copier", "Copy"),
    ("mac.paste", "Coller", "Paste"),
    ("mac.selectAll", "Tout sélectionner", "Select All"),
    ("mac.window", "Fenêtre", "Window"),
    ("mac.minimize", "Placer dans le Dock", "Minimize"),
    ("mac.zoom", "Réduire/agrandir", "Zoom"),
    ("mac.fullscreen", "Plein écran", "Full Screen"),
    ("mac.close", "Fermer", "Close"),
    ("port.thunderbolt", "Thunderbolt", "Thunderbolt"),
    ("port.n", " n°{n}", " #{n}"),
    ("port.power", "Prise d'alimentation", "Power input"),
    ("port.jack", "Jack 3,5 mm", "3.5 mm jack"),
    ("port.ethernet", "Ethernet (RJ45)", "Ethernet (RJ45)"),
    ("port.ethernet-usb", "Ethernet (USB)", "Ethernet (USB)"),
    ("port.wireless-display", "Écran sans fil", "Wireless display"),
    ("port.video", "Vidéo", "Video"),
    ("port.ac", "Secteur", "Mains power"),
    ("port.dp-usb4", "DisplayPort (USB4 / Thunderbolt)", "DisplayPort (USB4 / Thunderbolt)"),
    ("port.usb-display", "Écran USB (DisplayLink)", "USB display (DisplayLink)"),
    ("adv.speed", "Peut aller plus vite", "Could be faster"),
    ("adv.speed.usb2-port", "{name} fonctionne à {rate} alors qu’il est compatible {cap} : la prise {port} est en USB 2.", "{name} runs at {rate} although it supports {cap}: port {port} is USB 2."),
    ("adv.speed.hub", "{name} fonctionne à {rate} alors qu’il est compatible {cap} : le hub sur lequel il est branché le ralentit.", "{name} runs at {rate} although it supports {cap}: the hub it is plugged into slows it down."),
    ("adv.speed.dock", "{name} fonctionne à {rate} alors qu’il est compatible {cap} : la station d’accueil le limite. Une prise USB 3 du PC lui ferait gagner du temps.", "{name} runs at {rate} although it supports {cap}: the dock limits it. A USB 3 port on the PC would make it faster."),
    ("adv.speed.cable", "{name} fonctionne à {rate} alors qu’il est compatible {cap} : le câble ou l’adaptateur est sans doute en USB 2.", "{name} runs at {rate} although it supports {cap}: the cable or adapter is probably USB 2."),
    ("adv.speed.gen1", "{name} fonctionne à {rate} alors qu’il est compatible {cap} : la prise ou le câble le limitent.", "{name} runs at {rate} although it supports {cap}: the port or the cable limits it."),
    ("adv.speed.unknown", "{name} fonctionne à {rate} alors qu’il est compatible {cap}.", "{name} runs at {rate} although it supports {cap}."),
    ("adv.speed.better", "À brancher plutôt sur la prise {port}.", "Better plug it into port {port}."),
    ("adv.screen", "Écran sous-employé", "Display below its best"),
    ("adv.screen.size", "{name} affiche {now} alors que sa définition d’origine est {best} : l’image est moins nette. À régler dans Paramètres → Système → Affichage.", "{name} shows {now} although its native resolution is {best}: the picture is less sharp. Change it in Settings → System → Display."),
    ("adv.screen.size@linux", "{name} affiche {now} alors que sa définition d’origine est {best} : l’image est moins nette. À changer dans les réglages d’affichage du bureau.", "{name} shows {now} although its native resolution is {best}: the picture is less sharp. Change it in the display settings of your desktop."),
    ("adv.screen.size@macos", "{name} affiche {now} alors que sa définition d’origine est {best} : l’image est moins nette. À changer dans Réglages Système → Moniteurs.", "{name} shows {now} although its native resolution is {best}: the picture is less sharp. Change it in System Settings → Displays."),
    ("adv.screen.hz", "{name} tourne à {now} alors qu’il peut monter à {best} à cette définition. À régler dans Paramètres → Système → Affichage → Affichage avancé.", "{name} runs at {now} although it can reach {best} at this resolution. Change it in Settings → System → Display → Advanced display."),
    ("adv.screen.hz@linux", "{name} tourne à {now} alors qu’il peut monter à {best} à cette définition. À changer dans les réglages d’affichage du bureau.", "{name} runs at {now} although it can reach {best} at this resolution. Change it in the display settings of your desktop."),
    ("adv.screen.hz@macos", "{name} tourne à {now} alors qu’il peut monter à {best} à cette définition. À changer dans Réglages Système → Moniteurs.", "{name} runs at {now} although it can reach {best} at this resolution. Change it in System Settings → Displays."),
    ("tray.eject", "Éjecter {name}", "Eject {name}"),
    ("ev.loose", "Déconnexions à répétition", "Keeps disconnecting"),
    ("ej.ok", "Peut être débranché", "Safe to unplug"),
    ("ej.okBody", "{name} peut être retiré en toute sécurité.", "{name} can be safely removed."),
    ("ej.busy", "Éjection impossible", "Cannot eject"),
    ("ej.busyApp", "{app} utilise encore ce disque. Fermez-le puis réessayez.", "{app} is still using this drive. Close it and try again."),
    ("ej.busyAny", "Un programme utilise encore ce disque. Fermez les fichiers ouverts puis réessayez.", "A program is still using this drive. Close any open files and try again."),
    ("ej.gone", "Le disque est déjà débranché.", "The drive is already unplugged."),
    ("ej.failed", "{os} refuse d’éjecter ce disque pour le moment.", "{os} refuses to eject this drive for now."),
    ("adv.charger", "Chargeur trop faible", "Charger too weak"),
    ("adv.charger.text", "La batterie se vide d’environ {w} W alors que le PC est branché. Essayez le chargeur d’origine ou un plus puissant, un autre câble ou une autre prise. C’est normal si vous avez limité la charge de la batterie.", "The battery is losing about {w} W although the PC is plugged in. Try the original charger or a more powerful one, another cable or another port. This is normal if you have limited the battery charge."),
    ("adv.loose", "Déconnexions à répétition", "Keeps disconnecting"),
    ("adv.loose.cable", "{name} : {n} déconnexions en dix minutes. Sans doute un faux contact : essayez un autre câble ou une autre prise. Ses notifications sont en pause.", "{name}: {n} disconnections in ten minutes. Probably a loose connection: try another cable or another port. Its notifications are paused."),
    ("adv.loose.radio", "{name} : {n} déconnexions en dix minutes. Sa pile est peut‑être faible, ou l’appareil trop loin du PC. Ses notifications sont en pause.", "{name}: {n} disconnections in ten minutes. Its battery may be low, or the device too far from the PC. Its notifications are paused."),
    ("adv.loose.charger", "{name} : {n} coupures en dix minutes. Vérifiez que la fiche est bien enfoncée et que le câble n’est pas abîmé. Ses notifications sont en pause.", "{name}: {n} power cuts in ten minutes. Check that the plug is pushed all the way in and that the cable is not damaged. Its notifications are paused."),
    ("adv.loose.one", "Un autre appareil de la même prise fait pareil : le hub ou son câble est sans doute en cause.", "Another device on the same port does the same: the hub or its cable is probably to blame."),
    ("adv.loose.many", "{n} autres appareils de la même prise font pareil : le hub ou son câble est sans doute en cause.", "{n} other devices on the same port do the same: the hub or its cable is probably to blame."),
    ("adv.keyboard", "Nouveau clavier", "New keyboard"),
    ("adv.keyboard.text", "{name} se présente comme un clavier et n’avait jamais été branché ici. Il peut donc taper à votre place : si ce n’est ni votre clavier, ni votre souris, ni un récepteur sans fil, débranchez‑le.", "{name} shows up as a keyboard and had never been plugged in here. It could type on your behalf: if it is not your keyboard, your mouse or a wireless receiver, unplug it."),
    ("adv.power", "Prise très sollicitée", "Port under strain"),
    ("adv.power.text", "Les appareils branchés sur {port} demandent jusqu’à {w} W, plus que les {max} W qu’elle garantit. Si l’un d’eux se déconnecte tout seul, utilisez un hub alimenté.", "The devices on {port} ask for up to {w} W, more than the {max} W it guarantees. If one of them disconnects by itself, use a powered hub."),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Fr,
    En,
}

impl Lang {
    /// Réglage explicite, sinon langue du système (français si elle commence par « fr », anglais sinon)
    pub fn resolve(pref: &str, system_locale: &str) -> Lang {
        match pref {
            "fr" => Lang::Fr,
            "en" => Lang::En,
            _ if system_locale.to_ascii_lowercase().starts_with("fr") => Lang::Fr,
            _ => Lang::En,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }
}

pub struct Text {
    pub lang: Lang,
    /// Système nommé dans les textes (« Windows », « Linux », « macOS »)
    pub os: &'static str,
}

impl Text {
    pub fn new(lang: Lang) -> Self {
        Text { lang, os: crate::OS }
    }

    /// Texte d'une clé, avec ses paramètres `{nom}` remplacés ; `{product}` est le nom de l'application, `{os}` le système
    pub fn t(&self, key: &str, params: &[(&str, String)]) -> String {
        let row = |wanted: &str| STRINGS.iter().find(|(k, _, _)| *k == wanted);
        let own = match self.os {
            "Linux" => row(&format!("{key}@linux")),
            "macOS" => row(&format!("{key}@macos")),
            _ => None,
        };
        let s = own.or_else(|| row(key)).map(|(_, fr, en)| if self.lang == Lang::Fr { *fr } else { *en }).unwrap_or(key);
        let mut out = s.replace("{product}", crate::PRODUCT).replace("{os}", self.os);
        if self.os == "macOS" {
            out = out.replace("PC", "Mac"); // « le PC », « the PC » : la phrase reste juste
        }
        for (k, v) in params {
            out = out.replace(&format!("{{{k}}}"), v);
        }
        out
    }

    /// Nombre avec au plus `digits` décimales, à la française (virgule) ou à l'anglaise
    pub fn num(&self, v: f64, digits: usize) -> String {
        let mut s = format!("{:.*}", digits, v);
        if s.contains('.') {
            s = s.trim_end_matches('0').trim_end_matches('.').to_string();
        }
        if s == "-0" {
            s = "0".into();
        }
        if self.lang == Lang::Fr {
            s = s.replace('.', ",");
        }
        s
    }

    pub fn rate(&self, mbps: f64) -> String {
        if mbps >= 1000.0 {
            format!("{} Gbit/s", self.num(mbps / 1000.0, 1))
        } else {
            format!("{} Mbit/s", self.num(mbps, 1))
        }
    }

    /// Nom d'une prise : « USB‑A 2.0 n°1 », « USB‑C », « HDMI »…
    pub fn port_label(&self, kind: &str, usb3: bool, n: Option<u32>, place: Option<&str>) -> String {
        let mut num = n.map(|n| self.t("port.n", &[("n", n.to_string())])).unwrap_or_default();
        // Où elle se trouve, quand le système le dit (Mac) : plus parlant qu'un numéro
        if let Some(at) = place.map(|p| self.place(p)).filter(|p| !p.is_empty()) {
            num = format!(" {at}");
        }
        match kind {
            "usb-c" => format!("USB‑C{num}"),
            "usb-a" => format!("{}{num}", if usb3 { "USB‑A 3" } else { "USB‑A 2.0" }),
            "usb" => format!("{}{num}", if usb3 { "USB 3" } else { "USB 2.0" }),
            "hdmi" => "HDMI".into(),
            "dp" => "DisplayPort".into(),
            "dvi" => "DVI".into(),
            "vga" => "VGA".into(),
            "bluetooth" => "Bluetooth".into(),
            "" => String::new(),
            other => self.t(&format!("port.{other}"), &[]),
        }
    }
    /// « left-back » → « à gauche, vers l'écran » ; vide si ces mots sont inconnus
    fn place(&self, at: &str) -> String {
        let say = |w: &str| {
            let key = format!("port.place.{w}");
            Some(self.t(&key, &[])).filter(|t| *t != key)
        };
        say(at).unwrap_or_else(|| at.split('-').filter_map(say).collect::<Vec<_>>().join(", "))
    }
    pub fn port_of(&self, p: &Port) -> String {
        self.port_label(&p.kind, p.usb3, p.n, p.place.as_deref())
    }
    /// Prise d'un événement du journal (objet `{type, usb3, n}` ou texte des versions 1.0)
    pub fn event_port(&self, e: &serde_json::Value) -> String {
        let label = match &e["port"] {
            serde_json::Value::String(s) => s.clone(),
            serde_json::Value::Object(p) => self.port_label(
                p.get("type").and_then(|v| v.as_str()).unwrap_or(""),
                p.get("usb3").and_then(|v| v.as_bool()).unwrap_or(false),
                p.get("n").and_then(|v| v.as_u64()).map(|n| n as u32),
                p.get("place").and_then(|v| v.as_str()),
            ),
            _ => String::new(),
        };
        if !label.is_empty() {
            return label;
        }
        self.conn_label(e["connection"].as_str().unwrap_or(""))
    }
    pub fn conn_label(&self, c: &str) -> String {
        match c {
            "usb" => "USB".into(),
            "bluetooth" => "Bluetooth".into(),
            "bluetooth-le" => "Bluetooth LE".into(),
            "hdmi" => "HDMI".into(),
            "dp" => "DisplayPort".into(),
            "dvi" => "DVI".into(),
            "vga" => "VGA".into(),
            "" => String::new(),
            other => self.t(&format!("port.{other}"), &[]),
        }
    }
    /// Surnom, sinon nom traduit (chargeur…), sinon nom donné par le système
    pub fn device_name(&self, d: &Device) -> String {
        if let Some(a) = &d.alias {
            return a.clone();
        }
        match &d.name_key {
            Some(k) => self.t(&format!("name.{k}"), &[]),
            None => d.name.clone(),
        }
    }
    pub fn event_name(&self, e: &serde_json::Value) -> String {
        if let Some(a) = e["alias"].as_str() {
            return a.into();
        }
        match e["nameKey"].as_str() {
            Some(k) => self.t(&format!("name.{k}"), &[]),
            None => e["name"].as_str().unwrap_or("").into(),
        }
    }

    /// Appareil dont parle un conseil, même s'il est absent de l'instantané
    fn advice_device(&self, a: &Advice, s: &Snapshot) -> String {
        match (a.device_id.as_deref().and_then(|id| s.device(id)), &a.device) {
            (Some(d), _) => self.device_name(d),
            (None, Some(e)) => self.event_name(e),
            _ => String::new(),
        }
    }

    /// Disques à proposer dans le menu de l'icône : (identifiant, « Éjecter Ultra USB 3.0 (E:) »)
    pub fn eject_items(&self, e: &Engine) -> Vec<(String, String)> {
        e.drives()
            .into_iter()
            .map(|(d, letters)| {
                let mut name = self.device_name(d);
                if !letters.is_empty() {
                    name.push_str(&format!(" ({})", letters.join(" ")));
                }
                (d.id.clone(), self.t("tray.eject", &[("name", name)]))
            })
            .collect()
    }

    /// Résultat d'une éjection demandée depuis l'icône : (titre, texte). Windows dit qui bloque : un programme (veto 3, avec
    /// son chemin), un service, un fichier ouvert…
    pub fn ejected(&self, name: &str, ok: bool, code: u32, veto: i32, veto_name: &str) -> (String, String) {
        if ok {
            return (self.t("ej.ok", &[]), self.t("ej.okBody", &[("name", name.into())]));
        }
        let file = veto_name.rsplit(['\\', '/']).next().unwrap_or("");
        let app = file.get(..file.len().saturating_sub(4)).filter(|_| file.to_ascii_lowercase().ends_with(".exe")).unwrap_or(file);
        let why = match (code, veto) {
            (13, _) => self.t("ej.gone", &[]),
            (_, 3) if !app.is_empty() => self.t("ej.busyApp", &[("app", app.into())]),
            (_, v) if v > 0 => self.t("ej.busyAny", &[]),
            _ => self.t("ej.failed", &[]),
        };
        // Disque parti entre-temps : son nom n'est plus connu
        (self.t("ej.busy", &[]), if name.is_empty() { why } else { format!("{name} : {why}") })
    }

    /// Conseil lisible : (titre, texte)
    pub fn advice(&self, a: &Advice, s: &Snapshot) -> (String, String) {
        let place = |id: &Option<String>| id.as_deref().and_then(|id| s.port(id)).map(|p| self.port_of(p)).unwrap_or_default();
        if a.kind == "power" {
            return (
                self.t("adv.power", &[]),
                self.t("adv.power.text", &[("port", place(&a.port_ref)), ("w", self.num(a.watts.unwrap_or(0.0), 1)), ("max", self.num(a.budget_w.unwrap_or(0.0), 1))]),
            );
        }
        if a.kind == "charger" {
            return (self.t("adv.charger", &[]), self.t("adv.charger.text", &[("w", self.num(a.watts.unwrap_or(0.0), 1))]));
        }
        let name = self.advice_device(a, s);
        if a.kind == "keyboard" {
            return (self.t("adv.keyboard", &[]), self.t("adv.keyboard.text", &[("name", name)]));
        }
        if a.kind == "loose" {
            let mut text = self.t(&format!("adv.loose.{}", a.cause.as_deref().unwrap_or("cable")), &[("n", a.count.unwrap_or(0).to_string()), ("name", name)]);
            if let Some(n) = a.others.filter(|n| *n > 0) {
                text.push(' ');
                text.push_str(&self.t(if n > 1 { "adv.loose.many" } else { "adv.loose.one" }, &[("n", n.to_string())]));
            }
            return (self.t("adv.loose", &[]), text);
        }
        if a.kind == "screen" {
            let text = |v: &Option<String>| v.clone().unwrap_or_default();
            return (self.t("adv.screen", &[]), self.t(&format!("adv.screen.{}", a.cause.as_deref().unwrap_or("hz")), &[("name", name), ("now", text(&a.now)), ("best", text(&a.best))]));
        }
        let mut text = self.t(
            &format!("adv.speed.{}", a.cause.as_deref().unwrap_or("unknown")),
            &[("name", name), ("rate", self.rate(a.mbps.unwrap_or(0.0))), ("cap", self.rate(a.capable_mbps.unwrap_or(0.0))), ("port", place(&a.port_ref))],
        );
        if a.better.as_deref().and_then(|id| s.port(id)).is_some() {
            text.push(' ');
            text.push_str(&self.t("adv.speed.better", &[("port", place(&a.better))]));
        }
        (self.t("adv.speed", &[]), text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_et_debits() {
        let fr = Text::new(Lang::Fr);
        let en = Text::new(Lang::En);
        assert_eq!((fr.num(9.5, 1), en.num(9.5, 1), fr.num(4.0, 1), fr.num(0.04, 1)), ("9,5".into(), "9.5".into(), "4".into(), "0".into()));
        assert_eq!((fr.rate(480.0), fr.rate(5000.0), en.rate(1.5)), ("480 Mbit/s".into(), "5 Gbit/s".into(), "1.5 Mbit/s".into()));
        assert_eq!(fr.port_label("usb-a", false, Some(2), None), "USB‑A 2.0 n°2");
        assert_eq!(en.port_label("usb-c", true, Some(1), None), "USB‑C #1");
        assert_eq!(fr.port_label("power", false, None, None), "Prise d'alimentation");
        assert_eq!(fr.port_label("usb-c", true, Some(1), Some("left-back")), "USB‑C à gauche, vers l’écran");
        assert_eq!(fr.port_label("usb-c", true, Some(3), Some("back-left")), "USB‑C à l’arrière, à gauche");
        assert_eq!(fr.port_label("usb-c", true, Some(2), Some("???")), "USB‑C n°2");
    }

    #[test]
    fn textes_du_mac() {
        let mac = |lang| Text { lang, os: "macOS" };
        assert!(mac(Lang::Fr).t("adv.charger.text", &[("w", "3".into())]).contains("alors que le Mac est branché"));
        assert_eq!(mac(Lang::En).t("tray.login", &[]), "Open at login");
        // Le nom d'un appareil reste celui qu'il donne
        assert!(mac(Lang::Fr).t("adv.loose.radio", &[("name", "PC Remote".into()), ("n", "3".into())]).starts_with("PC Remote : 3 déconnexions"));
        assert!(Text { lang: Lang::Fr, os: "Windows" }.t("adv.charger.text", &[]).contains("le PC est branché"));
    }

    #[test]
    fn resultat_d_une_ejection() {
        let fr = Text::new(Lang::Fr);
        assert_eq!(fr.ejected("Clé rouge", true, 0, 0, "").1, "Clé rouge peut être retiré en toute sécurité.");
        assert_eq!(fr.ejected("Clé", false, 23, 3, r"C:\Program Files\VLC\vlc.exe").1, "Clé : vlc utilise encore ce disque. Fermez-le puis réessayez.");
        assert_eq!(fr.ejected("Clé", false, 23, 3, "").1, format!("Clé : {}", fr.t("ej.busyAny", &[])));
        assert_eq!(fr.ejected("Clé", false, 23, 6, r"STORAGE\Volume").1, format!("Clé : {}", fr.t("ej.busyAny", &[])));
        assert_eq!(fr.ejected("Clé", false, 13, 0, "").1, format!("Clé : {}", fr.t("ej.gone", &[])));
        assert_eq!(fr.ejected("Clé", false, 23, 0, "é").1, format!("Clé : {}", fr.t("ej.failed", &[])));
        assert_eq!(fr.ejected("", false, 13, 0, "").1, fr.t("ej.gone", &[]));
    }

    #[test]
    fn texte_d_un_conseil() {
        let fr = Text::new(Lang::Fr);
        let mut s = Snapshot { ports: vec![Port { id: "a2".into(), kind: "usb-a".into(), n: Some(2), ..Default::default() }, Port { id: "a3".into(), kind: "usb-a".into(), usb3: true, ..Default::default() }], ..Default::default() };
        let mut d = Device::new("X", "storage", "SSD Samsung", "usb");
        d.alias = Some("Disque photos".into());
        s.devices = vec![d];
        let a = Advice { kind: "speed".into(), device_id: Some("X".into()), port_ref: Some("a2".into()), mbps: Some(480.0), capable_mbps: Some(5000.0), cause: Some("usb2-port".into()), better: Some("a3".into()), ..Default::default() };
        let (title, text) = fr.advice(&a, &s);
        assert_eq!(title, "Peut aller plus vite");
        assert_eq!(text, "Disque photos fonctionne à 480 Mbit/s alors qu’il est compatible 5 Gbit/s : la prise USB‑A 2.0 n°2 est en USB 2. À brancher plutôt sur la prise USB‑A 3.");
        let a = Advice { kind: "screen".into(), device_id: Some("X".into()), cause: Some("hz".into()), now: Some("60 Hz".into()), best: Some("144 Hz".into()), ..Default::default() };
        assert!(fr.advice(&a, &s).1.starts_with("Disque photos tourne à 60 Hz alors qu’il peut monter à 144 Hz"));
        // Appareil absent de l'instantané : le conseil sait le nommer
        let about = serde_json::json!({ "name": "Souris", "nameKey": null, "alias": "Ma souris", "category": "mouse", "connection": "usb" });
        let a = Advice { kind: "loose".into(), device_id: Some("PARTI".into()), cause: Some("cable".into()), count: Some(4), others: Some(2), device: Some(about), ..Default::default() };
        let (title, text) = fr.advice(&a, &s);
        assert_eq!(title, "Déconnexions à répétition");
        assert!(text.starts_with("Ma souris : 4 déconnexions en dix minutes.") && text.contains(" 2 autres appareils de la même prise"), "{text}");
        assert!(fr.advice(&Advice { others: Some(1), ..a }, &s).1.contains(" Un autre appareil de la même prise"));
        let a = Advice { kind: "charger".into(), watts: Some(6.24), ..Default::default() };
        assert!(fr.advice(&a, &s).1.starts_with("La batterie se vide d’environ 6,2 W"));
        assert_eq!(Lang::resolve("auto", "fr-CA"), Lang::Fr);
        assert_eq!(Lang::resolve("auto", "de-DE"), Lang::En);
    }
}
