//! Fabricants, familles d'appareils et petits outils de texte, communs à Windows et à Linux.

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
    fn familles_bluetooth() {
        assert_eq!(bluetooth_category(0x240404, "WH-1000XM5"), "audio");
        assert_eq!(bluetooth_category(0x002540, "Quelconque"), "keyboard");
        assert_eq!(bluetooth_category(0x002580, "Quelconque"), "mouse");
        assert_eq!(bluetooth_category(0, "MX Master 3S"), "mouse", "Bluetooth LE : pas de classe, le nom suffit");
        assert_eq!(bluetooth_category(0, "Bidule"), "usb");
    }

    #[test]
    fn empreinte_stable() {
        assert_eq!(fingerprint("PCI|DP-1"), fingerprint("pci|dp-1"));
        assert_ne!(fingerprint("pci|dp-1"), fingerprint("pci|dp-2"));
        assert_eq!(fingerprint("").len(), 12);
    }
}
