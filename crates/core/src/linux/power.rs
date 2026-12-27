//! Secteur, chargeurs et batteries (/sys/class/power_supply).
use super::sysfs::{self, find, names, pairs, read, Root};
use super::typec::ucsi_source_w;
use crate::decode::{cycles, merge_batteries, Battery};
use crate::live::PowerNow;
use std::fs;
use std::path::PathBuf;

/// Une source ou une réserve de courant, telle que son pilote la décrit
pub struct Supply {
    pub name: String,
    pub dir: PathBuf,
    /// Lignes « POWER_SUPPLY_… » : une seule lecture, donc une seule question au contrôleur de la batterie
    pub props: Vec<(String, String)>,
}
impl Supply {
    fn get(&self, key: &str) -> Option<&str> {
        find(&self.props, &format!("POWER_SUPPLY_{key}"))
    }
    fn num(&self, key: &str) -> Option<f64> {
        self.get(key)?.parse().ok()
    }
    /// Batterie d'un appareil (souris, casque…), pas du PC
    pub fn of_device(&self) -> bool {
        self.get("SCOPE") == Some("Device")
    }
    fn is(&self, kind: &str) -> bool {
        self.get("TYPE") == Some(kind)
    }
    pub fn percent(&self) -> Option<i64> {
        self.num("CAPACITY").map(|p| p as i64).filter(|p| (0..=100).contains(p))
    }
    pub fn serial(&self) -> Option<&str> {
        self.get("SERIAL_NUMBER")
    }
    pub fn model(&self) -> Option<&str> {
        self.get("MODEL_NAME")
    }
}

pub fn supplies(root: &Root) -> Vec<Supply> {
    root.list("sys/class/power_supply")
        .into_iter()
        .map(|(name, dir)| {
            let mut props: Vec<(String, String)> = fs::read(dir.join("uevent")).map(|b| pairs(&String::from_utf8_lossy(&b)).map(|(k, v)| (k.to_string(), sysfs::clean(v))).collect()).unwrap_or_default();
            // Un pilote qui échoue sur une seule valeur rend tout « uevent » illisible : les attributs un par un
            if !props.iter().any(|(k, _)| k == "POWER_SUPPLY_TYPE") {
                props = names(&dir).into_iter().filter(|f| !matches!(f.as_str(), "uevent" | "power" | "device" | "subsystem")).filter_map(|f| Some((format!("POWER_SUPPLY_{}", f.to_uppercase()), read(&dir, &f)?))).collect();
            }
            Supply { name, dir, props }
        })
        .collect()
}

#[derive(Default, Debug)]
pub struct Reading {
    pub on_ac: bool,
    pub has_battery: bool,
    pub percent: Option<i64>,
    pub battery: Battery,
    /// Puissance que propose le chargeur USB‑C, quand la prise la donne
    pub charger_w: Option<f64>,
}

pub fn reading(list: &[Supply]) -> Reading {
    let own: Vec<&Supply> = list.iter().filter(|s| !s.of_device()).collect();
    let batteries: Vec<&Supply> = own.iter().copied().filter(|s| s.is("Battery") && s.get("PRESENT") != Some("0")).collect();
    let sources: Vec<&Supply> = own.iter().copied().filter(|s| s.is("Mains") || s.get("TYPE").is_some_and(|t| t.starts_with("USB"))).collect();
    let status = |v: &str| batteries.iter().any(|b| b.get("STATUS") == Some(v));
    let online = sources.iter().any(|s| s.get("ONLINE") == Some("1"));
    // Un portable dit s'il est sur secteur ; un PC fixe n'a souvent rien ici, et il l'est forcément
    let on_ac = online || status("Charging") || if batteries.is_empty() { !sources.iter().any(|s| s.is("Mains")) } else { sources.is_empty() && !status("Discharging") };
    let read: Vec<Battery> = batteries.iter().map(|b| battery(b)).collect();
    let percent = match batteries.as_slice() {
        [] => None,
        [one] => one.percent(),
        _ => {
            let sum = |f: fn(&Battery) -> Option<u32>| read.iter().map(|b| f(b).unwrap_or(0) as f64).sum::<f64>();
            let full = sum(|b| b.full_mwh);
            if full > 0.0 { Some((100.0 * sum(|b| b.remaining_mwh) / full).round().min(100.0) as i64) } else { batteries.iter().filter_map(|b| b.percent()).min() }
        }
    };
    Reading {
        on_ac,
        has_battery: !batteries.is_empty(),
        percent,
        battery: merge_batteries(read).unwrap_or_default(),
        charger_w: sources.iter().filter(|s| s.name.starts_with("ucsi-source-psy") && s.get("ONLINE") == Some("1")).find_map(|s| ucsi_source_w(&s.props)),
    }
}

/// Énergies en mWh et puissances en mW, que le pilote compte en watts‑heures ou en ampères‑heures
fn battery(s: &Supply) -> Battery {
    let volts = s.num("VOLTAGE_NOW").filter(|v| *v > 0.0);
    // Charge en ampères‑heures : la tension prévue par le fabricant donne l'énergie, comme le fait la batterie elle-même
    let design = s.num("VOLTAGE_MIN_DESIGN").filter(|v| *v > 0.0).or(volts);
    let energy = |name: &str| -> Option<u32> {
        let mwh = match s.num(&format!("ENERGY_{name}")) {
            Some(uwh) => uwh / 1e3,
            None => s.num(&format!("CHARGE_{name}"))? * design? / 1e9,
        };
        (mwh > 0.0 && mwh < 4e6).then_some(mwh.round() as u32)
    };
    let mw = match s.num("POWER_NOW") {
        Some(uw) => Some(uw / 1e3),
        None => s.num("CURRENT_NOW").zip(volts).map(|(ua, uv)| ua * uv / 1e9),
    };
    // Le sens vient de l'état : la plupart des pilotes donnent une puissance sans signe
    let rate = mw.map(|w| w.abs().min(1e6).round() as i32).map(|w| match s.get("STATUS") {
        Some("Charging") => w,
        Some("Discharging") => -w,
        _ => 0,
    });
    Battery {
        charging: s.get("STATUS") == Some("Charging"),
        backup: false,
        rate,
        voltage_mv: volts.map(|v| (v / 1e3).round() as u32),
        remaining_mwh: energy("NOW"),
        full_mwh: energy("FULL"),
        wear: energy("FULL").zip(energy("FULL_DESIGN")),
        cycles: s.num("CYCLE_COUNT").filter(|c| *c >= 0.0).and_then(|c| cycles(c as u32)),
    }
}

/// PC portable ou tablette : type déclaré par le fabricant (SMBIOS), sinon un écran rabattable ou une batterie
pub fn is_laptop(root: &Root) -> bool {
    match read(&root.path("sys/class/dmi/id"), "chassis_type").and_then(|t| t.parse::<u32>().ok()) {
        Some(8..=11 | 14 | 30..=32) => true,
        Some(3..=7 | 13 | 15 | 16 | 17 | 23..=25 | 34 | 35 | 36) => false,
        _ => !names(&root.path("proc/acpi/button/lid")).is_empty() || supplies(root).iter().any(|s| s.is("Battery") && !s.of_device()),
    }
}

/// PC tout-en-un : fixe, mais avec sa webcam et son Bluetooth montés dans l'écran
pub fn is_all_in_one(root: &Root) -> bool {
    read(&root.path("sys/class/dmi/id"), "chassis_type").as_deref() == Some("13")
}

pub fn power_now() -> PowerNow {
    let r = reading(&supplies(&Root::default()));
    let draw_w = if r.has_battery && !r.on_ac { r.battery.rate.filter(|r| *r < 0).map(|r| (-r as f64 / 100.0).round() / 10.0) } else { None };
    PowerNow { on_ac: r.on_ac, has_battery: r.has_battery, draw_w }
}

/// Ce qui change au branchement du secteur. Le pilote signale aussi chaque pour cent de batterie : c'est sans intérêt ici.
pub fn state(root: &Root) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (name, dir) in root.list("sys/class/power_supply") {
        if read(&dir, "scope").as_deref() != Some("Device") {
            out.push((name, [read(&dir, "online"), read(&dir, "status")].into_iter().flatten().collect::<Vec<_>>().join("|")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn supply(name: &str, props: &str) -> Supply {
        Supply { name: name.into(), dir: PathBuf::new(), props: pairs(props).map(|(k, v)| (format!("POWER_SUPPLY_{k}"), v.to_string())).collect() }
    }
    const BAT: &str = "TYPE=Battery\nPRESENT=1\nCYCLE_COUNT=312\nVOLTAGE_MIN_DESIGN=11580000\nVOLTAGE_NOW=12345000\nPOWER_NOW=8900000\nENERGY_FULL_DESIGN=57000000\nENERGY_FULL=49590000\nENERGY_NOW=40000000\nCAPACITY=80";

    #[test]
    fn batterie_en_watts_heures() {
        let r = reading(&[supply("AC", "TYPE=Mains\nONLINE=0"), supply("BAT0", &format!("{BAT}\nSTATUS=Discharging"))]);
        assert_eq!((r.on_ac, r.has_battery, r.percent), (false, true, Some(80)));
        assert_eq!((r.battery.rate, r.battery.voltage_mv, r.battery.full_mwh, r.battery.remaining_mwh), (Some(-8900), Some(12_345), Some(49_590), Some(40_000)));
        assert_eq!((r.battery.health(), r.battery.cycles), (Some(87), Some(312)));
        let r = reading(&[supply("AC", "TYPE=Mains\nONLINE=1"), supply("BAT0", &format!("{BAT}\nSTATUS=Charging"))]);
        assert_eq!((r.on_ac, r.battery.charging, r.battery.rate), (true, true, Some(8900)));
    }

    #[test]
    fn batterie_en_amperes_heures_et_courant_negatif() {
        let r = reading(&[supply("BAT1", "TYPE=Battery\nSTATUS=Discharging\nVOLTAGE_MIN_DESIGN=11400000\nVOLTAGE_NOW=12000000\nCURRENT_NOW=-1000000\nCHARGE_FULL_DESIGN=5000000\nCHARGE_FULL=4000000\nCHARGE_NOW=2000000\nCAPACITY=50\nCYCLE_COUNT=0")]);
        assert_eq!((r.on_ac, r.battery.rate), (false, Some(-12_000)));
        assert_eq!((r.battery.full_mwh, r.battery.health(), r.battery.cycles), (Some(45_600), Some(80), None), "cycles non comptés");
    }

    #[test]
    fn sans_batterie_deux_batteries_et_souris() {
        assert!(reading(&[]).on_ac, "PC fixe");
        let mouse = supply("hidpp_battery_0", "TYPE=Battery\nSCOPE=Device\nSTATUS=Discharging\nCAPACITY=55\nMODEL_NAME=MX Master 3S");
        let r = reading(&[mouse]);
        assert!(r.on_ac && !r.has_battery, "la pile d'une souris n'est pas la batterie du PC");
        let r = reading(&[supply("BAT0", "TYPE=Battery\nSTATUS=Not charging\nENERGY_FULL=24000000\nENERGY_NOW=24000000\nCAPACITY=100"), supply("BAT1", "TYPE=Battery\nSTATUS=Discharging\nENERGY_FULL=48000000\nENERGY_NOW=12000000\nPOWER_NOW=9000000\nCAPACITY=25")]);
        assert_eq!((r.percent, r.battery.rate, r.battery.full_mwh), (Some(50), Some(-9000), Some(72_000)));
        assert!(!r.on_ac);
        assert!(!reading(&[supply("BAT0", "TYPE=Battery\nPRESENT=0\nSTATUS=Unknown")]).has_battery, "emplacement vide");
    }

    #[test]
    fn chargeur_usb_c() {
        let r = reading(&[
            supply("AC", "TYPE=Mains\nONLINE=1"),
            supply("ucsi-source-psy-USBC000:001", "TYPE=USB\nONLINE=0\nVOLTAGE_MAX=5000000\nCURRENT_MAX=0"),
            supply("ucsi-source-psy-USBC000:002", "TYPE=USB\nONLINE=1\nVOLTAGE_MAX=20000000\nCURRENT_MAX=5000000"),
            supply("BAT0", &format!("{BAT}\nSTATUS=Charging")),
        ]);
        assert_eq!((r.on_ac, r.charger_w), (true, Some(100.0)));
    }
}
