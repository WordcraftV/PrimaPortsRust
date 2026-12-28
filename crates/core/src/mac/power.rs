//! Batterie, chargeur et consommation d'un Mac.
use super::registry::{Prop, Props, Registry};
use crate::decode::{cycles, Battery};

pub const BATTERY: &str = "AppleSmartBattery";
/// Depuis macOS 27, les valeurs de la jauge sont ici
pub const PACK: &str = "AppleSmartBatteryPack";

#[derive(Clone, Debug, Default)]
pub struct Reading {
    pub on_ac: bool,
    pub has_battery: bool,
    pub percent: Option<i64>,
    pub battery: Battery,
    /// Puissance du chargeur (W), et son nom (« 96W USB-C Power Adapter »)
    pub charger_w: Option<f64>,
    pub charger: Option<String>,
    /// Ce que le Mac consomme en tout, mesuré par lui-même, même sur secteur (puces Apple)
    pub load_w: Option<f64>,
    /// Minutes avant d'être vide
    pub minutes: Option<i64>,
    /// Courant que chaque prise fournit : (numéro de la prise, watts)
    pub out: Vec<(i64, f64)>,
}

/// Tension d'usage d'un élément de batterie : elle convertit en watts‑heures les ampères‑heures que compte la jauge
const CELL_MV: f64 = 3820.0;

pub fn read(r: &Registry) -> Reading {
    let Some(b) = r.all(BATTERY).find(|n| n.props.yes("BatteryInstalled") || n.props.get("BatteryInstalled").is_none() && n.props.get("CurrentCapacity").is_some()) else {
        return Reading { on_ac: true, ..Default::default() }; // Mac de bureau
    };
    let p = &b.props;
    // La jauge a déjà changé de place d'un macOS à l'autre
    let places: Vec<&Props> = [Some(p), p.dict("BatteryData")].into_iter().chain(r.all(PACK).flat_map(|n| [n.props.dict("BatteryData"), Some(&n.props)])).flatten().collect();
    let gauge = |keys: &[&str]| keys.iter().find_map(|k| places.iter().find_map(|d| d.int(k))).filter(|n| *n > 0);
    let volts = gauge(&["Voltage", "AppleRawBatteryVoltage"]).filter(|v| (2_000..30_000).contains(v));
    let cells = places.iter().map(|d| d.list("CellVoltage").len()).find(|n| (1..=6).contains(n)).map(|n| n as f64).or(volts.map(|v| (v as f64 / 3900.0).round().max(1.0)));
    let mwh = |mah: Option<i64>| mah.zip(cells).map(|(a, n)| (a as f64 * n * CELL_MV / 1000.0).round() as u32).filter(|w| *w < 1_000_000);
    let design = gauge(&["DesignCapacity"]);
    let full = gauge(&["AppleRawMaxCapacity", "NominalChargeCapacity", "FullChargeCapacity"]).or_else(|| p.int("MaxCapacity").filter(|m| *m > 200));
    let left = gauge(&["AppleRawCurrentCapacity", "RemainingCapacity"]).or_else(|| p.int("CurrentCapacity").filter(|_| p.int("MaxCapacity").is_some_and(|m| m > 200)));
    let milliamps = p.int("InstantAmperage").filter(|a| *a != 0).or_else(|| p.int("Amperage")).filter(|a| a.abs() < 50_000);
    let on_ac = p.yes("ExternalConnected");
    let percent = match (p.int("CurrentCapacity"), p.int("MaxCapacity")) {
        (Some(now), Some(max)) if max > 0 => Some((100.0 * now as f64 / max as f64).round().clamp(0.0, 100.0) as i64),
        _ => None,
    };
    let adapter = p.dict("AdapterDetails").filter(|_| on_ac);
    let watts = |mw: i64| (100.0 * mw as f64 / 1000.0).round() / 100.0;
    let minutes = ["AvgTimeToEmpty", "TimeRemaining"].iter().find_map(|k| p.int(k).filter(|m| (1..48 * 60).contains(m)));
    Reading {
        on_ac,
        has_battery: true,
        percent,
        battery: Battery {
            charging: p.yes("IsCharging"),
            backup: false,
            rate: milliamps.zip(volts).map(|(a, v)| (a as f64 * v as f64 / 1000.0).round() as i32),
            voltage_mv: volts.map(|v| v as u32),
            remaining_mwh: mwh(left),
            full_mwh: mwh(full),
            wear: gauge(&["NominalChargeCapacity"]).or(full).zip(design).map(|(a, b)| (a as u32, b as u32)),
            cycles: gauge(&["CycleCount"]).and_then(|c| cycles(c as u32)),
        },
        charger_w: adapter.and_then(|a| a.int("Watts")).filter(|w| (1..=500).contains(w)).map(|w| w as f64),
        charger: adapter.and_then(|a| a.first(&["Name", "Description"])).filter(|n| n != "pd charger" && n.len() > 3),
        load_w: p.dict("PowerTelemetryData").and_then(|t| t.int("SystemLoad")).filter(|mw| (200..500_000).contains(mw)).map(|mw| (mw as f64 / 100.0).round() / 10.0),
        minutes: minutes.filter(|_| !on_ac),
        out: p
            .list("PowerOutDetails")
            .iter()
            .filter_map(Prop::dict)
            .filter_map(|d| Some((d.int("PortIndex")?, watts([d.int("Watts"), d.int("PDPowermW")].into_iter().flatten().find(|w| *w > 0).unwrap_or(0)))))
            .filter(|(_, w)| (0.0..=240.0).contains(w))
            .collect(),
    }
}

/// Ce qui change au branchement du chargeur ; macOS signale aussi chaque pour cent de batterie, sans intérêt ici
pub fn state(r: &Reading) -> (bool, bool, i64) {
    (r.on_ac, r.battery.charging, r.charger_w.unwrap_or(0.0) as i64)
}
