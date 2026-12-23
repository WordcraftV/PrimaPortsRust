//! Interprétation de valeurs brutes de Windows (vitesse USB, entrée d'un écran, définition, batteries).
//! Rien ici n'appelle Windows : tout est testé sur n'importe quel système.
use serde_json::{json, Value};

/// Vitesse d'une liaison SuperSpeedPlus, en Mbit/s : `attr` est l'attribut de voie de la norme USB 3.2
/// (exposant sur les bits 4-5, mantisse sur les bits 16-31), `lanes` le nombre de voies compté à partir de zéro.
/// 10 Gbit/s sur deux voies = 20 Gbit/s (USB 3.2 Gen 2x2).
pub fn superspeedplus_mbps(attr: u32, lanes: u32) -> Option<f64> {
    let mantissa = (attr >> 16) as f64;
    let mbps = mantissa * [1e-6, 1e-3, 1.0, 1e3][(attr >> 4 & 3) as usize] * (lanes as f64 + 1.0);
    // Au-delà, ou en dessous de 10 Gbit/s : réponse incohérente du pilote
    (10_000.0..=80_000.0).contains(&mbps).then_some(mbps)
}

/// Entrée en service d'un écran (code MCCS « VCP 60 », lu par le câble vidéo). Les valeurs 1 à 18 sont normalisées ;
/// l'USB‑C ne l'est pas, mais Dell, Lenovo, LG… emploient 25 et 27. L'octet de poids fort est parfois du bruit.
pub fn video_input(code: u32) -> Option<&'static str> {
    Some(match code & 0xFF {
        1 => "VGA 1",
        2 => "VGA 2",
        3 => "DVI 1",
        4 => "DVI 2",
        15 => "DisplayPort 1",
        16 => "DisplayPort 2",
        17 => "HDMI 1",
        18 => "HDMI 2",
        25 | 27 => USB_C_INPUT,
        _ => return None,
    })
}
pub const USB_C_INPUT: &str = "USB‑C";

/// Affichage en cours d'un écran, et ce qu'il sait faire
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mode {
    pub w: u32,
    pub h: u32,
    pub hz: u32,
    /// Fréquence la plus haute proposée par Windows à cette définition
    pub max_hz: u32,
    /// Définition d'origine de l'écran (0 si inconnue)
    pub native_w: u32,
    pub native_h: u32,
}

impl Mode {
    pub fn info(&self) -> Value {
        json!({ "w": self.w, "h": self.h, "hz": self.hz, "maxHz": self.max_hz, "nativeW": self.native_w, "nativeH": self.native_h })
    }
    pub fn from_info(v: &Value) -> Option<Mode> {
        let n = |k: &str| v.get(k).and_then(Value::as_u64).unwrap_or(0) as u32;
        let m = Mode { w: n("w"), h: n("h"), hz: n("hz"), max_hz: n("maxHz"), native_w: n("nativeW"), native_h: n("nativeH") };
        (m.w > 0 && m.h > 0).then_some(m)
    }
    /// Écran en dessous de ses capacités : (cause, réglage actuel, réglage possible). La définition d'abord : elle
    /// rend l'image floue. Un écran pivoté inverse largeur et hauteur : on compare le nombre de points.
    pub fn below(&self) -> Option<(&'static str, String, String)> {
        let (px, native) = (self.w as u64 * self.h as u64, self.native_w as u64 * self.native_h as u64);
        if px > 0 && native > px + px / 50 {
            return Some(("size", format!("{} × {}", self.w, self.h), format!("{} × {}", self.native_w, self.native_h)));
        }
        // 59 et 60 Hz, 143 et 144 Hz : même fréquence, arrondie autrement
        let (hz, max) = (self.hz as u64, self.max_hz as u64);
        if hz > 1 && max >= hz + 10 && max * 5 >= hz * 6 {
            return Some(("hz", format!("{} Hz", self.hz), format!("{} Hz", self.max_hz)));
        }
        None
    }
}

#[derive(Default, Clone, Debug, PartialEq)]
pub struct Battery {
    pub charging: bool,
    /// Batterie de secours (onduleur) : à ne compter que s'il n'y en a pas d'autre
    pub backup: bool,
    /// mW : positif en charge, négatif en décharge
    pub rate: Option<i32>,
    pub voltage_mv: Option<u32>,
    pub remaining_mwh: Option<u32>,
    pub full_mwh: Option<u32>,
    /// Capacité pleine et capacité d'origine (mWh), quand la batterie donne les deux
    pub wear: Option<(u32, u32)>,
    /// Cycles de charge comptés par la batterie
    pub cycles: Option<u32>,
}

impl Battery {
    /// Ce qu'il reste de la capacité d'origine, en %. Neuve, une batterie dépasse souvent un peu sa capacité annoncée.
    /// Au-delà, ou presque à zéro : le fabricant a mal rempli ces valeurs, mieux vaut ne rien dire.
    pub fn health(&self) -> Option<i64> {
        let (full, design) = self.wear?;
        let p = (100.0 * full as f64 / design as f64).round();
        (5.0..=130.0).contains(&p).then_some(p.min(100.0) as i64)
    }
}
/// Beaucoup de portables ne comptent pas les cycles et répondent zéro, ou une valeur absurde
pub fn cycles(n: u32) -> Option<u32> {
    (1..=9_999).contains(&n).then_some(n)
}

/// Toutes les batteries du PC vues comme une seule (certains portables en ont deux) : énergies et puissances
/// s'additionnent ; la tension est celle de la batterie qui travaille, les cycles ceux de la plus sollicitée.
pub fn merge_batteries(mut all: Vec<Battery>) -> Option<Battery> {
    if all.iter().any(|b| !b.backup) {
        all.retain(|b| !b.backup);
    }
    let sum = |f: fn(&Battery) -> Option<u32>| all.iter().filter_map(f).reduce(|a, b| a.saturating_add(b));
    let working = all.iter().find(|b| b.rate.is_some_and(|r| r != 0)).or(all.first())?;
    Some(Battery {
        charging: all.iter().any(|b| b.charging),
        backup: working.backup,
        rate: all.iter().filter_map(|b| b.rate).reduce(|a, b| a.saturating_add(b)),
        voltage_mv: working.voltage_mv,
        remaining_mwh: sum(|b| b.remaining_mwh),
        full_mwh: sum(|b| b.full_mwh),
        wear: all.iter().filter_map(|b| b.wear).reduce(|a, b| (a.0.saturating_add(b.0), a.1.saturating_add(b.1))),
        cycles: all.iter().filter_map(|b| b.cycles).max(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vitesse_superspeedplus() {
        let gbps = |n: u32| n << 16 | 3 << 4;
        assert_eq!(superspeedplus_mbps(gbps(10), 0), Some(10_000.0));
        assert_eq!(superspeedplus_mbps(gbps(10), 1), Some(20_000.0), "Gen 2x2");
        assert_eq!(superspeedplus_mbps(gbps(5), 1), Some(10_000.0), "Gen 1x2");
        assert_eq!(superspeedplus_mbps(0, 0), None);
        assert_eq!(superspeedplus_mbps(u32::MAX, 3), None);
    }

    #[test]
    fn entree_d_un_ecran() {
        assert_eq!((video_input(15), video_input(17)), (Some("DisplayPort 1"), Some("HDMI 1")));
        assert_eq!((video_input(27), video_input(0x1B1B)), (Some(USB_C_INPUT), Some(USB_C_INPUT)));
        assert_eq!((video_input(0), video_input(200)), (None, None));
    }

    #[test]
    fn ecran_en_dessous_de_ses_capacites() {
        let m = Mode { w: 2560, h: 1440, hz: 60, max_hz: 144, native_w: 2560, native_h: 1440 };
        assert_eq!(m.below(), Some(("hz", "60 Hz".into(), "144 Hz".into())));
        assert_eq!(Mode { w: 1920, h: 1080, ..m }.below(), Some(("size", "1920 × 1080".into(), "2560 × 1440".into())));
        assert_eq!(Mode { w: 1440, h: 2560, hz: 144, ..m }.below(), None, "écran pivoté");
        assert_eq!(Mode { hz: 59, max_hz: 60, ..m }.below(), None);
        assert_eq!(Mode { hz: 60, max_hz: 75, ..m }.below().map(|x| x.0), Some("hz"));
        assert_eq!(Mode { hz: 1, max_hz: 60, ..m }.below(), None, "fréquence inconnue");
        assert_eq!(Mode { hz: u32::MAX, max_hz: u32::MAX, ..m }.below(), None, "valeur absurde d'un pilote");
        assert_eq!(Mode { native_w: 0, native_h: 0, hz: 144, ..m }.below(), None);
        assert_eq!(Mode::from_info(&m.info()), Some(m));
        assert_eq!(Mode::from_info(&json!(null)), None);
    }

    #[test]
    fn deux_batteries_n_en_font_qu_une() {
        let a = Battery { rate: Some(0), voltage_mv: Some(11_000), remaining_mwh: Some(20_000), full_mwh: Some(24_000), ..Default::default() };
        let b = Battery { rate: Some(-9_000), voltage_mv: Some(12_000), remaining_mwh: Some(10_000), full_mwh: Some(48_000), ..Default::default() };
        let m = merge_batteries(vec![a.clone(), b]).unwrap();
        assert_eq!((m.rate, m.voltage_mv, m.remaining_mwh, m.full_mwh, m.charging), (Some(-9_000), Some(12_000), Some(30_000), Some(72_000), false));
        let ups = Battery { backup: true, full_mwh: Some(300_000), ..Default::default() };
        assert_eq!(merge_batteries(vec![ups.clone(), a.clone()]), Some(a), "l'onduleur ne s'ajoute pas à la batterie du portable");
        assert_eq!(merge_batteries(vec![ups.clone()]), Some(ups));
        assert_eq!(merge_batteries(vec![]), None);
    }

    #[test]
    fn sante_de_la_batterie() {
        let b = |full, design| Battery { wear: Some((full, design)), ..Default::default() };
        assert_eq!(b(43_500, 50_000).health(), Some(87));
        assert_eq!(b(51_200, 50_000).health(), Some(100), "neuve : un peu au-dessus de la capacité annoncée");
        for (full, design) in [(50_000, 0), (0, 50_000), (50_000, 5_000), (400, 50_000), (0, 0)] {
            assert_eq!(b(full, design).health(), None, "{full} / {design}");
        }
        assert_eq!(Battery::default().health(), None);
        assert_eq!((cycles(0), cycles(312), cycles(65_535), cycles(u32::MAX)), (None, Some(312), None, None));
        // Deux batteries : l'usure se calcule sur leurs capacités réunies ; celle qui ne dit pas la sienne ne compte pas
        let mute = Battery { full_mwh: Some(20_000), ..Default::default() };
        let m = merge_batteries(vec![Battery { cycles: Some(120), ..b(20_000, 24_000) }, Battery { cycles: Some(480), ..b(28_000, 48_000) }, mute]).unwrap();
        assert_eq!((m.health(), m.cycles), (Some(67), Some(480)));
    }
}
