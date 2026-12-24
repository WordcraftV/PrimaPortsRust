//! Appareils Bluetooth connectés, tels que BlueZ (le service Bluetooth de Linux) les décrit.
use super::sysfs::{clean, names, Root};
use crate::names::bluetooth_category;
use std::collections::HashMap;
use std::time::Duration;
use zbus::blocking::connection::Builder;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Peer {
    pub address: String,
    pub name: String,
    pub category: &'static str,
    pub battery: Option<i64>,
    pub low_energy: bool,
}

type Interfaces = HashMap<String, HashMap<String, OwnedValue>>;

pub fn connected(root: &Root) -> Vec<Peer> {
    // Pas d'adaptateur, ou service absent : rien à demander, et surtout pas de service à réveiller
    if !root.is_real() || names(&root.path("sys/class/bluetooth")).is_empty() {
        return vec![];
    }
    ask().unwrap_or_default()
}

fn ask() -> Option<Vec<Peer>> {
    let bus = Builder::system().ok()?.method_timeout(Duration::from_secs(3)).build().ok()?;
    let reply = bus.call_method(Some("org.bluez"), "/", Some("org.freedesktop.DBus.ObjectManager"), "GetManagedObjects", &()).ok()?;
    let objects: HashMap<OwnedObjectPath, Interfaces> = reply.body().deserialize().ok()?;
    let mut out: Vec<Peer> = objects.values().filter_map(peer).collect();
    out.sort_by(|a, b| a.address.cmp(&b.address));
    Some(out)
}

fn peer(o: &Interfaces) -> Option<Peer> {
    let d = o.get("org.bluez.Device1")?;
    let text = |k: &str| d.get(k).and_then(|v| <&str>::try_from(v).ok()).map(clean).unwrap_or_default();
    if !d.get("Connected").and_then(|v| bool::try_from(v).ok()).unwrap_or(false) {
        return None;
    }
    let address = text("Address").to_uppercase();
    let class = d.get("Class").and_then(|v| u32::try_from(v).ok());
    // « Alias » reprend l'adresse quand l'appareil n'a pas de nom : autant ne rien afficher
    let name = [text("Name"), text("Alias")].into_iter().find(|n| !n.is_empty() && n.replace('-', ":").to_uppercase() != address).unwrap_or_default();
    let category = match text("Icon").as_str() {
        "input-keyboard" => "keyboard",
        "input-mouse" | "input-tablet" => "mouse",
        "input-gaming" => "gamepad",
        "phone" => "phone",
        "printer" => "printer",
        i if i.starts_with("audio-") || i == "multimedia-player" => "audio",
        i if i.starts_with("camera-") => "camera",
        _ => bluetooth_category(class.unwrap_or(0) as i64, &name),
    };
    Some(Peer {
        category,
        battery: o.get("org.bluez.Battery1").and_then(|b| b.get("Percentage")).and_then(|v| u8::try_from(v).ok()).map(|p| p.min(100) as i64),
        low_energy: class.is_none(), // seuls les appareils Bluetooth classiques ont une classe
        address,
        name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn object(list: &[(&str, &[(&str, Value<'static>)])]) -> Interfaces {
        list.iter().map(|(i, props)| (i.to_string(), props.iter().map(|(k, v)| (k.to_string(), v.try_to_owned().unwrap())).collect())).collect()
    }

    #[test]
    fn appareils_connectes_seulement() {
        let mouse = object(&[
            ("org.bluez.Device1", &[("Address", Value::from("d4:22:cd:00:11:22")), ("Name", Value::from("MX Master 3S")), ("Icon", Value::from("input-mouse")), ("Connected", Value::from(true))]),
            ("org.bluez.Battery1", &[("Percentage", Value::from(70u8))]),
        ]);
        assert_eq!(peer(&mouse), Some(Peer { address: "D4:22:CD:00:11:22".into(), name: "MX Master 3S".into(), category: "mouse", battery: Some(70), low_energy: true }));
        let casque = object(&[("org.bluez.Device1", &[("Address", Value::from("AA:BB:CC:DD:EE:FF")), ("Alias", Value::from("AA-BB-CC-DD-EE-FF")), ("Class", Value::from(0x240404u32)), ("Connected", Value::from(true))])]);
        assert_eq!(peer(&casque), Some(Peer { address: "AA:BB:CC:DD:EE:FF".into(), category: "audio", ..Default::default() }));
        assert_eq!(peer(&object(&[("org.bluez.Device1", &[("Address", Value::from("X")), ("Connected", Value::from(false))])])), None, "appairé, mais pas connecté");
        assert_eq!(peer(&object(&[("org.bluez.Adapter1", &[])])), None);
    }
}
