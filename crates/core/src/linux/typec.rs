//! Prises USB‑C du PC (/sys/class/typec) : ce qui y est branché, le sens du courant, la puissance du chargeur, l'image.
//! Le noyau ne les connaît que si le PC a un contrôleur USB‑C qui le lui dit (UCSI, sur la plupart des portables récents).
use super::sysfs::{hex, names, natural, read, Root};
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct TypeC {
    /// « port0 »
    pub name: String,
    /// Quelque chose y est branché
    pub partner: bool,
    /// Le PC reçoit son courant par cette prise
    pub powers_pc: bool,
    /// L'image d'un écran y passe (mode DisplayPort en service)
    pub video: bool,
    /// Puissance maximale que propose ce qui y est branché (W)
    pub source_w: Option<f64>,
    /// Voies USB de la prise (« usb1-port2 »)
    pub lanes: Vec<String>,
}

/// Partie choisie d'un attribut à choix : « source [sink] » → « sink »
fn chosen(text: &str) -> &str {
    text.split_once('[').and_then(|(_, r)| r.split_once(']')).map_or(text, |(c, _)| c)
}

pub fn read_all(root: &Root) -> Vec<TypeC> {
    let mut out = Vec::new();
    for (name, dir) in root.list("sys/class/typec") {
        if !name.strip_prefix("port").is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
            continue; // partenaire, câble…
        }
        let partner = dir.join(format!("{name}-partner"));
        let there = partner.is_dir();
        let mut lanes: Vec<String> = names(&dir).into_iter().filter(|n| n.starts_with("usb") && n.contains("-port")).collect();
        lanes.sort_by_key(|n| natural(n));
        out.push(TypeC {
            partner: there,
            powers_pc: there && read(&dir, "power_role").is_some_and(|r| chosen(&r) == "sink"),
            // Un mode est en service côté PC ou côté appareil, selon le pilote
            video: there && [&dir, &partner].iter().any(|d| displayport_active(d)),
            source_w: there.then(|| offered_w(&partner.join("usb_power_delivery/source-capabilities"))).flatten(),
            lanes,
            name,
        });
    }
    out
}

/// Mode alternatif DisplayPort (SVID FF01) en service
fn displayport_active(dir: &Path) -> bool {
    names(dir).iter().filter(|n| n.contains('.')).map(|n| dir.join(n)).any(|m| hex(&m, "svid") == Some(0xFF01) && read(&m, "active").as_deref() == Some("yes"))
}

/// Valeur d'un attribut du noyau en millièmes (« 20000mV »)
fn milli(dir: &Path, file: &str) -> Option<f64> {
    let t = read(dir, file)?;
    t.trim_end_matches(|c: char| c.is_alphabetic()).trim().parse().ok()
}

/// Puissance la plus haute parmi les tensions proposées par une source USB Power Delivery. Les plages réglables (PPS) sont
/// ignorées : leurs bornes ne se tiennent pas ensemble, et la tension fixe la plus haute dit déjà la puissance du chargeur.
fn offered_w(caps: &Path) -> Option<f64> {
    let best = names(caps)
        .iter()
        .map(|n| caps.join(n))
        .filter_map(|d| {
            let kind = d.file_name()?.to_str()?.to_string();
            let mw = if kind.contains("fixed") {
                milli(&d, "voltage")? * milli(&d, "maximum_current")? / 1000.0
            } else if kind.contains("variable") {
                milli(&d, "minimum_voltage")? * milli(&d, "maximum_current")? / 1000.0
            } else if kind.contains("battery") {
                milli(&d, "maximum_power")?
            } else {
                return None;
            };
            Some(mw / 1000.0)
        })
        .fold(0.0, f64::max);
    plausible_w(best)
}

/// Un chargeur USB‑C annonce de 5 à 240 W ; autre chose vient d'un pilote qui se trompe
pub fn plausible_w(w: f64) -> Option<f64> {
    (5.0..=240.0).contains(&w).then(|| w.round())
}

/// Même information par l'ancienne voie (avant Linux 6.9) : l'alimentation « ucsi-source-psy » de chaque prise. Ces noyaux
/// lisent mal les chargeurs à tension réglable : seule une tension normalisée, sous 5 A au plus, est crédible.
pub fn ucsi_source_w(uevent: &[(String, String)]) -> Option<f64> {
    let get = |k: &str| super::sysfs::find(uevent, k).and_then(|v| v.parse::<f64>().ok()).map(|v| v / 1e6);
    let (volts, amps) = (get("POWER_SUPPLY_VOLTAGE_MAX")?, get("POWER_SUPPLY_CURRENT_MAX")?);
    ([5.0, 9.0, 12.0, 15.0, 20.0, 28.0, 36.0, 48.0].contains(&volts) && amps <= 5.0).then(|| plausible_w(volts * amps)).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roles_et_puissances() {
        assert_eq!(chosen("source [sink]"), "sink");
        assert_eq!(chosen("sink"), "sink");
        assert_eq!((plausible_w(64.98), plausible_w(3.0), plausible_w(1e6)), (Some(65.0), None, None));
        let psy = |v: &str, a: &str| vec![("POWER_SUPPLY_VOLTAGE_MAX".to_string(), v.to_string()), ("POWER_SUPPLY_CURRENT_MAX".to_string(), a.to_string())];
        assert_eq!(ucsi_source_w(&psy("20000000", "3250000")), Some(65.0));
        assert_eq!(ucsi_source_w(&psy("5000000", "0")), None);
        assert_eq!(ucsi_source_w(&psy("13400000", "3000000")), None, "chargeur réglable mal lu par un ancien noyau");
    }
}
