//! Prises physiques d'un Mac à puce Apple. macOS les nomme lui-même (« Port-USB-C@2 », « Port-MagSafe 3@1 »), et dit pour chacune si
//! quelque chose y est branché, ce qui y passe (USB, image, Thunderbolt) et le chargeur qui s'y trouve.
use super::registry::{Node, Prop, Props, Registry};
use serde_json::{json, Value};

/// Prise ; classe commune, puis celles des premiers macOS qui ne l'avaient pas encore
pub const SOCKET: &str = "IOPort";
/// Ce qui passe par une prise : USB, image, Thunderbolt
pub const TRANSPORT: &str = "IOPortTransportState";
/// Ce qu'elle fournit ou reçoit : le chargeur, avec les puissances qu'il propose
pub const SOURCE: &str = "IOPortFeaturePowerSource";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    UsbC,
    UsbA,
    MagSafe,
    Hdmi,
    SdCard,
    /// Ethernet, casque… : déjà montrés par ailleurs, sous leur vrai nom
    Other,
}

#[derive(Clone, Debug)]
pub struct Socket {
    /// « USB-C@2 »
    pub name: String,
    pub kind: Kind,
    pub number: i64,
    /// Où elle est sur le Mac (« left-back »), quand il le dit
    pub place: Option<String>,
    pub connected: bool,
    /// Ce qu'elle sait transporter, et ce qui y passe en ce moment (« USB3 », « DisplayPort », « CIO » pour Thunderbolt)
    pub supported: Vec<String>,
    pub active: Vec<String>,
    /// Image qui y passe
    pub video: Vec<Video>,
    /// Puissance que le chargeur y propose (W), s'il alimente le Mac par ici
    pub charger_w: Option<f64>,
}

/// Une image qui passe par une prise, et ce que l'on sait de l'écran au bout
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Video {
    pub name: Option<String>,
    pub vendor: Option<i64>,
    pub product: Option<i64>,
}

fn kind(text: &str) -> Kind {
    let l = text.to_lowercase();
    match () {
        _ if l.contains("magsafe") => Kind::MagSafe,
        _ if l.contains("usb-c") || l.contains("type-c") => Kind::UsbC,
        _ if l.contains("usb-a") || l.contains("type-a") || l.contains("usb") => Kind::UsbA,
        _ if l.contains("hdmi") => Kind::Hdmi,
        _ if l.contains("sd") => Kind::SdCard,
        _ => Kind::Other,
    }
}

fn texts(p: &Props, key: &str) -> Vec<String> {
    p.list(key).iter().filter_map(Prop::text).collect()
}
/// « Port-USB-C@2/DisplayPort » → « USB-C@2 »
fn parent_name(n: &Node) -> Option<String> {
    let described = n.props.first(&["TransportDescription", "PowerSourceDescription", "FeatureDescription"]);
    if let Some(name) = described.as_deref().and_then(|d| d.strip_prefix("Port-")).and_then(|d| d.split('/').next()) {
        return Some(name.to_string());
    }
    Some(format!("{}@{}", n.props.first(&["ParentPortTypeDescription", "ParentBuiltInPortTypeDescription"])?, n.props.int("ParentPortNumber").or_else(|| n.props.int("ParentBuiltInPortNumber"))?))
}
fn number_of(p: &Props, keys: &[&str]) -> Option<i64> {
    let deep = |d: &Props| keys.iter().find_map(|k| d.int(k)).filter(|n| *n > 0);
    deep(p).or_else(|| p.dict("Metadata").and_then(deep))
}

pub fn read(r: &Registry) -> Vec<Socket> {
    let mut out: Vec<(u64, Socket)> = r
        .all(SOCKET)
        .filter_map(|n| {
            let described = n.props.text("PortDescription").or_else(|| Some(n.name.clone()).filter(|x| x.starts_with("Port-")))?;
            let name = described.strip_prefix("Port-").unwrap_or(&described).to_string();
            let what = n.props.text("PortTypeDescription").unwrap_or_else(|| name.clone());
            let number = n.props.int("PortNumber").or_else(|| name.rsplit_once('@')?.1.parse().ok()).unwrap_or(0);
            let socket = Socket {
                kind: kind(&what),
                number,
                place: n.props.text("port-location"),
                connected: n.props.yes("ConnectionActive"),
                supported: texts(&n.props, "TransportsSupported"),
                active: texts(&n.props, "TransportsActive"),
                video: vec![],
                charger_w: None,
                name,
            };
            Some((n.id, socket))
        })
        .collect();
    // Les éléments rattachés à une prise : sous elle dans l'arbre, ou à son nom
    let owner = |out: &[(u64, Socket)], n: &Node| {
        let above = r.above(n);
        let name = parent_name(n);
        out.iter().position(|(id, _)| above.contains(id)).or_else(|| out.iter().position(|(_, s)| Some(&s.name) == name.as_ref()))
    };
    for n in r.all(TRANSPORT).filter(|n| n.class.contains("DisplayPort")) {
        let alive = n.props.yes("Active") || n.props.int("SinkCount").unwrap_or(0) > 0;
        if let Some(i) = owner(&out, n).filter(|_| alive) {
            out[i].1.video.push(Video {
                name: n.props.first(&["ProductName", "MonitorName", "DisplayName"]).or_else(|| n.props.dict("Metadata")?.first(&["ProductName", "MonitorName", "DisplayName"])),
                vendor: number_of(&n.props, &["LegacyManufacturerID", "VendorID", "ManufacturerID"]),
                product: number_of(&n.props, &["ProductID"]),
            });
        }
    }
    for n in r.all(SOURCE) {
        // Celle que le Mac a retenue pour s'alimenter ; un chargeur en réserve n'en a pas
        let Some(won) = n.props.dict("WinningPowerSourceOption").filter(|d| !d.0.is_empty()) else { continue };
        let watts = |d: &Props| d.int("Max Power (mW)").map(|mw| mw as f64 / 1000.0);
        let best = n.props.list("PowerSourceOptions").iter().filter_map(Prop::dict).filter_map(watts).fold(watts(won).unwrap_or(0.0), f64::max);
        if let Some(i) = owner(&out, n) {
            let s = &mut out[i].1;
            s.charger_w = Some(s.charger_w.unwrap_or(0.0).max(best));
        }
    }
    let mut out: Vec<Socket> = out.into_iter().map(|(_, s)| s).collect();
    out.sort_by_key(|s| (s.kind as u8, s.number));
    out.dedup_by(|a, b| a.name == b.name);
    out
}

impl Socket {
    pub fn is_usb(&self) -> bool {
        matches!(self.kind, Kind::UsbC | Kind::UsbA)
    }
    pub fn carries(&self, what: &str) -> bool {
        self.supported.iter().any(|t| t == what)
    }
    /// Thunderbolt et USB4 passent par « CIO »
    pub fn thunderbolt(&self) -> bool {
        self.carries("CIO")
    }
    /// Une des prises USB‑C du MacBook Neo, pareille à l'autre, n'est qu'en USB 2
    pub fn usb3(&self) -> bool {
        self.is_usb() && (self.supported.is_empty() || self.carries("USB3") || self.carries("CIO"))
    }
    pub fn json(&self) -> Value {
        json!({ "name": self.name, "place": self.place, "connected": self.connected, "supported": self.supported, "active": self.active, "video": self.video.len(), "chargerW": self.charger_w })
    }
}
