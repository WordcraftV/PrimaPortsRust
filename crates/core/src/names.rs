//! Fabricants, familles d'appareils et petits outils de texte, communs à tous les systèmes.

/// Fabricant d'un identifiant USB (« 046D »), pour les plus courants
pub fn vendor_name(vid: &str) -> Option<&'static str> {
    Some(match vid {
        "046D" => "Logitech", "1532" => "Razer", "045E" => "Microsoft", "1038" => "SteelSeries", "0951" => "Kingston",
        "0781" => "SanDisk", "090C" => "Silicon Motion", "05AC" => "Apple", "04E8" => "Samsung", "2717" => "Xiaomi",
        "18D1" => "Google", "13D3" => "IMC Networks", "0BDA" => "Realtek", "8087" => "Intel", "1B1C" => "Corsair",
        "3434" => "Keychron", "258A" => "Sinowealth", "0B05" => "ASUS", "17EF" => "Lenovo", "413C" => "Dell",
        "03F0" => "HP", "04A9" => "Canon", "04B8" => "Epson", "054C" => "Sony", "057E" => "Nintendo", "0D8C" => "C-Media",
        "1915" => "Nordic", "0E8D" => "MediaTek", "322E" => "Sonix", "2109" => "VIA Labs", "05E3" => "Genesys Logic",
        "152D" => "JMicron", "174C" => "ASMedia", "1058" => "Western Digital", "0BC2" => "Seagate", "14CD" => "Super Top",
        "1E7D" => "ROCCAT", "0C45" => "Microdia", "046A" => "Cherry", "20A0" => "Clay Logic", "1050" => "Yubico",
        "0A12" => "CSR", "2357" => "TP-Link", "0846" => "Netgear", "2001" => "D-Link", "0B95" => "ASIX", "1A86" => "QinHeng",
        _ => return None,
    })
}

/// Texte venu d'un appareil : sur une ligne, sans caractère de commande, d'une longueur raisonnable
pub fn clean(text: &str) -> String {
    let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(256).collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Clé de tri qui compte les nombres : « port2 » avant « port10 »
pub fn natural(name: &str) -> Vec<(String, u64)> {
    let mut out = vec![(String::new(), 0u64)];
    let mut digits = false;
    for c in name.chars() {
        if let Some(d) = c.to_digit(10) {
            let n = &mut out.last_mut().unwrap().1;
            *n = n.saturating_mul(10).saturating_add(d as u64);
            digits = true;
        } else {
            if std::mem::take(&mut digits) {
                out.push((String::new(), 0));
            }
            out.last_mut().unwrap().0.push(c);
        }
    }
    out
}

pub fn starts_with_ci(s: &str, prefix: &str) -> bool {
    s.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix))
}
/// `words` en minuscules
pub fn contains_any(s: &str, words: &[&str]) -> bool {
    let l = s.to_lowercase();
    words.iter().any(|w| l.contains(w))
}

/// Manette, d'après son nom : beaucoup ont une prise casque intégrée et passeraient pour un appareil audio
pub fn is_gamepad_name(name: &str) -> bool {
    contains_any(name, &["game controller", "gamecontroller", "contrôleur de jeu", "gamepad", "manette", "xbox", "dualsense", "dualshock", "wireless controller"])
}

/// Marque et modèle d'un appareil USB entier, d'après son identifiant Windows (« USB\VID_046D&PID_C52B\… ») : ni l'une de ses
/// fonctions (« &MI_01 »), ni un hub racine
pub fn usb_ids(id: &str) -> Option<(u16, u16)> {
    let up = id.to_uppercase();
    let rest = up.strip_prefix("USB\\VID_")?;
    if rest.get(4..9)? != "&PID_" || rest.get(13..14)? != "\\" {
        return None;
    }
    Some((u16::from_str_radix(rest.get(..4)?, 16).ok()?, u16::from_str_radix(rest.get(9..13)?, 16).ok()?))
}

/// Ce qu'un appareil USB sait faire. Seuls les trois premiers cas peuvent être un composant monté dans le PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Functions {
    /// Bluetooth, et rien d'autre
    Bluetooth,
    /// Son, avec parfois des touches de volume
    Sound,
    /// Réglages propres au fabricant (éclairage, ventilateurs…)
    Settings,
    /// Tout le reste : clavier, disque, réseau, webcam…
    Other,
}

/// Ce qu'un appareil USB sait faire sous Windows, d'après sa famille et celle de tout ce qui en dépend : (identifiant, famille)
pub fn windows_functions<'a>(own: Option<&'a str>, below: impl Iterator<Item = (&'a str, Option<&'a str>)>) -> Functions {
    // Relié sans fil à un adaptateur Bluetooth, ou ajouté par Windows (sorties audio…) : ce ne sont pas ses fonctions
    const NOT_ITS_OWN: [&str; 4] = ["BTH", "HID\\{", "SWD\\", "SWC\\"];
    let classes: Vec<String> = below.filter(|(id, _)| !NOT_ITS_OWN.iter().any(|p| starts_with_ci(id, p))).filter_map(|(_, c)| c).chain(own).map(str::to_lowercase).collect();
    let has = |c: &str| classes.iter().any(|x| x == c);
    let only = |allowed: &[&str]| classes.iter().all(|c| allowed.contains(&c.as_str()));
    if has("bluetooth") && only(&["bluetooth", "usb"]) {
        Functions::Bluetooth
    } else if has("media") && only(&["media", "hidclass", "usb"]) {
        Functions::Sound
    } else if only(&["hidclass", "usb", "usbdevice"]) {
        Functions::Settings
    } else {
        Functions::Other
    }
}

/// Composant monté dans le boîtier et relié en USB à la carte mère : éclairage, son, Bluetooth, refroidissement, alimentation.
/// Beaucoup de cartes mères de PC fixes déclarent sa prise comme accessible, ou n'en disent rien : il semblerait branché.
///
/// Un appareil piégé peut imiter ces identifiants. Dès qu'il sait taper, stocker ou accéder au réseau (`Functions::Other`), il
/// reste donc visible.
pub fn is_internal_part(vid: u16, pid: u16, product: &str, what: Functions) -> bool {
    match what {
        // Modules Wi‑Fi et Bluetooth : ces marques ne vendent qu'aux fabricants de PC. Realtek équipe aussi les clés Bluetooth,
        // mais toujours avec sa puce 8761
        Functions::Bluetooth => match vid {
            0x8087 | 0x0489 | 0x04CA | 0x0CF3 | 0x0E8D | 0x13D3 => true,
            0x0BDA => !matches!(pid, 0x8760..=0x877F | 0xA720..=0xA72F),
            _ => false,
        },
        // Son des cartes mères récentes (Realtek ALC4080…) : Gigabyte, ASUS, MSI, ASRock. Leurs casques ont un vrai nom
        Functions::Sound => matches!(vid, 0x0414 | 0x0B05 | 0x0DB0 | 0x26CE) && product.trim().eq_ignore_ascii_case("USB Audio"),
        Functions::Settings => match vid {
            // Éclairage de la carte mère : ASUS, MSI (un numéro par modèle), ASRock, Gigabyte (puce ITE)
            0x0B05 if contains_any(product, &["aura led controller", "aura motherboard"]) => true,
            0x1462 => contains_any(product, &["mystic light"]),
            0x26CE => contains_any(product, &["led controller"]),
            0x048D => matches!(pid, 0x5702 | 0x5711 | 0x8297) || contains_any(product, &["led controller", "ite device", "gigabyte device"]),
            // Refroidissement, ventilateurs et alimentations, d'après le noyau Linux et liquidctl. Absents exprès : les
            // éclairages de bureau des mêmes marques, qui se branchent bien dehors (Corsair LS100 et LT100, NZXT HUE 2 Ambient)
            0x0B05 => matches!(pid, 0x1887 | 0x1988),
            0x0416 => pid == 0x7395,
            0x0C70 => matches!(pid, 0xF001 | 0xF003 | 0xF00A..=0xF014 | 0xF0B6 | 0xF0BD),
            0x0CF2 => matches!(pid, 0x7750 | 0xA100..=0xA105),
            0x0DB0 => matches!(pid, 0xB130 | 0xCA00 | 0xCA02),
            0x1044 => pid == 0x7A4D,
            0x1B1C => matches!(pid, 0x0C02..=0x0C1C | 0x0C20..=0x0C22 | 0x0C29..=0x0C41 | 0x1C03..=0x1C27 | 0x1D00),
            0x1E71 => matches!(pid, 0x170E | 0x1711 | 0x1714 | 0x1715 | 0x2001 | 0x2006..=0x2022 | 0x3008..=0x3014),
            0x2433 => pid == 0xB200,
            0x7793 => matches!(pid, 0x2500 | 0x5911 | 0x5912),
            _ => false,
        },
        Functions::Other => false,
    }
}

/// Famille d'un appareil Bluetooth : sa classe (« Class of Device »), sinon son nom
pub fn bluetooth_category(class: i64, name: &str) -> &'static str {
    let (major, minor) = ((class >> 8) & 0x1F, (class >> 6) & 0x3);
    match major {
        2 => return "phone",
        4 => return "audio",
        6 => return "printer",
        5 if minor == 1 => return "keyboard",
        5 if minor == 2 => return "mouse",
        _ => {}
    }
    if contains_any(name, &["key", "clavier", "kb"]) {
        "keyboard"
    } else if contains_any(name, &["mouse", "souris", "mx master", "mx anywhere", "trackpad"]) {
        "mouse"
    } else if contains_any(name, &["buds", "pods", "jbl", "bose", "sony wh", "headset", "casque", "speaker", "enceinte", "boom", "charge", "flip", "soundcore", "beats"]) {
        "audio"
    } else if contains_any(name, &["redmi", "galaxy", "iphone", "pixel", "xiaomi", "oneplus", "phone", "honor", "huawei", "oppo"]) {
        "phone"
    } else {
        "usb"
    }
}

/// Empreinte FNV-1a 64 bits (12 caractères hexadécimaux) : distingue sans rien révéler
pub fn fingerprint(text: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.to_lowercase().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{:012x}", h & 0xFFFF_FFFF_FFFF)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordre_naturel_et_textes_propres() {
        let mut v = vec!["usb10", "usb2", "1-10", "1-9", "1-9.2", "1-9.10"];
        v.sort_by_key(|n| natural(n));
        assert_eq!(v, ["1-9", "1-9.2", "1-9.10", "1-10", "usb2", "usb10"]);
        assert_eq!(clean("  Clé\u{1b}[31m\nUSB \u{0}"), "Clé [31m USB");
        assert_eq!(clean(&"x".repeat(5000)).len(), 256);
    }

    #[test]
    fn familles_bluetooth() {
        assert_eq!(bluetooth_category(0x240404, "WH-1000XM5"), "audio");
        assert_eq!(bluetooth_category(0x002540, "Quelconque"), "keyboard");
        assert_eq!(bluetooth_category(0x002580, "Quelconque"), "mouse");
        assert_eq!(bluetooth_category(0, "MX Master 3S"), "mouse", "Bluetooth LE : pas de classe, le nom suffit");
        assert_eq!(bluetooth_category(0, "Bidule"), "usb");
    }

    #[test]
    fn identifiants_windows() {
        assert_eq!(usb_ids(r"USB\VID_0B05&PID_19AF\9876543210"), Some((0x0B05, 0x19AF)));
        assert_eq!(usb_ids(r"usb\vid_046d&pid_c52b\6&1f2&0&3"), Some((0x046D, 0xC52B)));
        for other in [r"USB\VID_0B05&PID_19AF&MI_02\7&1", r"USB\ROOT_HUB30\4&1", r"HID\VID_0B05&PID_19AF\1", r"USB\VID_0B05&PID_19AF", r"USB\VID_0B05&PID_é9AF\1", ""] {
            assert_eq!(usb_ids(other), None, "{other}");
        }
    }

    #[test]
    fn fonctions_vues_par_windows() {
        let what = |own: &'static str, below: &[(&'static str, &'static str)]| windows_functions(Some(own), below.iter().map(|(id, c)| (*id, Some(*c))));
        let aura = ("HID\\VID_0B05&PID_19AF\\7&1", "HIDClass");
        assert_eq!(what("HIDClass", &[aura]), Functions::Settings);
        // Faux éclairage : clavier, disque ou carte réseau en plus
        assert_eq!(what("HIDClass", &[aura, ("HID\\VID_0B05&PID_19AF\\7&2", "Keyboard")]), Functions::Other);
        assert_eq!(what("USB", &[("USBSTOR\\DISK&VEN_X\\1", "DiskDrive")]), Functions::Other);
        assert_eq!(what("USB", &[("USB\\VID_0B05&PID_19AF&MI_00\\7&3", "Net")]), Functions::Other);
        assert_eq!(what("SCSIAdapter", &[]), Functions::Other);
        // Module Bluetooth auquel sont reliés un clavier, un casque et un partage de connexion
        let paired = [("BTH\\MS_BTHPAN\\1", "Net"), ("BTHENUM\\DEV_1\\1", "Bluetooth"), ("HID\\{00001124-0000-1000-8000-00805F9B34FB}_VID&0002046D\\1", "Keyboard"), ("BTHHFENUM\\X\\1", "MEDIA")];
        assert_eq!(what("Bluetooth", &paired), Functions::Bluetooth);
        // Son de la carte mère : ses sorties sont ajoutées par Windows
        assert_eq!(what("USB", &[("USB\\VID_0DB0&PID_A47C&MI_00\\1", "MEDIA"), ("USB\\VID_0DB0&PID_A47C&MI_05\\1", "HIDClass"), ("SWD\\MMDEVAPI\\{0.0.0}", "AudioEndpoint")]), Functions::Sound);
    }

    #[test]
    fn composants_internes_reconnus() {
        use Functions::*;
        let part = is_internal_part;
        // Cartes mères ASUS, MSI, ASRock et Gigabyte : éclairage, puis son
        assert!(part(0x0B05, 0x19AF, "AURA LED Controller", Settings) && part(0x1462, 0x7D75, "MYSTIC LIGHT ", Settings));
        assert!(part(0x26CE, 0x01A2, "LED Controller", Settings) && part(0x048D, 0x5702, "ITE Device", Settings));
        assert!(part(0x0DB0, 0xA47C, "USB Audio", Sound) && part(0x0414, 0xA014, "USB Audio", Sound));
        // Modules Bluetooth, refroidissement, alimentation
        assert!(part(0x0489, 0xE0E2, "Wireless_Device", Bluetooth) && part(0x0BDA, 0xC852, "Bluetooth Radio", Bluetooth));
        assert!(part(0x1E71, 0x2007, "NZXT Kraken Base", Settings) && part(0x1B1C, 0x1C07, "HX1000i Power Supply", Settings));
    }

    #[test]
    fn vrais_appareils_jamais_caches() {
        use Functions::*;
        let part = is_internal_part;
        // Clés Bluetooth : Realtek 8761 (sans marque, ASUS, TP-Link), CSR
        for (vid, pid) in [(0x0BDA, 0x8771), (0x0BDA, 0xA728), (0x0B05, 0x190E), (0x2357, 0x0604), (0x0A12, 0x0001)] {
            assert!(!part(vid, pid, "Bluetooth Radio", Bluetooth), "{vid:04X}:{pid:04X}");
        }
        assert!(!part(0x0B05, 0x1A5E, "ROG Delta S", Sound) && !part(0x0D8C, 0x0014, "USB Audio", Sound), "casque, carte son USB");
        // Éclairages de bureau et écran des mêmes marques
        assert!(!part(0x1B1C, 0x0C1E, "LS100", Settings) && !part(0x1B1C, 0x0C23, "LT100", Settings) && !part(0x1E71, 0x2002, "HUE 2 Ambient", Settings));
        assert!(!part(0x1462, 0x3FA4, "MSI Gaming Controller", Settings));
        // Clé piégée qui se fait passer pour l'éclairage de la carte mère, mais qui sait taper
        assert!(!part(0x0B05, 0x19AF, "AURA LED Controller", Other));
    }

    #[test]
    fn empreinte_stable() {
        assert_eq!(fingerprint("PCI|DP-1"), fingerprint("pci|dp-1"));
        assert_ne!(fingerprint("pci|dp-1"), fingerprint("pci|dp-2"));
        assert_eq!(fingerprint("").len(), 12);
    }
}
