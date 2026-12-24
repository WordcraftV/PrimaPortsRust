//! Relevés d'un instant et résultats, communs à Windows et à Linux.
use crate::model::Device;
use serde::Serialize;

/// Origine d'un changement signalé par le système
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Device,
    Power,
    Network,
    Audio,
}

/// Relevé d'une connexion : octets reçus et envoyés depuis son activation, vitesse de liaison, signal Wi‑Fi.
/// L'interface en déduit le débit d'une seconde à l'autre.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NetSample {
    pub id: String,
    pub rx: u64,
    pub tx: u64,
    pub link_mbps: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signal: Option<u32>,
}

/// Relevé de l'alimentation : sert à mesurer la consommation d'un écran (une lecture par seconde, seulement pendant la
/// mesure demandée par l'utilisateur)
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PowerNow {
    #[serde(rename = "onAC")]
    pub on_ac: bool,
    pub has_battery: bool,
    /// Consommation du PC sur batterie (W)
    pub draw_w: Option<f64>,
}

/// Résultat d'une demande d'éjection. Sous Windows, `code` et `veto` sont les siens (CONFIGRET, PNP_VETO_TYPE) ; Linux
/// emploie les mêmes valeurs, que l'interface sait expliquer.
#[derive(Debug, Clone, Default, Serialize)]
pub struct EjectResult {
    pub ok: bool,
    pub code: u32,
    pub veto: i32,
    /// Programme qui bloque, quand il est connu
    #[serde(rename = "vetoName")]
    pub veto_name: String,
}
impl EjectResult {
    /// L'appareil n'est plus là
    pub const GONE: u32 = 13;
    /// Un programme (nommé) ou un fichier ouvert empêche l'éjection
    pub const BUSY_APP: i32 = 3;
    pub const BUSY_FILE: i32 = 6;
}

/// Connexion Wi‑Fi en cours
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Wifi {
    pub ssid: String,
    /// Qualité du signal, 0 à 100
    pub signal: u32,
    /// Norme : 4 (802.11n), 5 (ac), 6 (ax), 7 (be) ; 0 si plus ancienne
    pub generation: u32,
    pub channel: u32,
    /// Fréquence centrale du canal, en MHz
    pub mhz: u32,
    pub rx_mbps: f64,
    pub tx_mbps: f64,
}
impl Wifi {
    /// Ajoute ces détails à la fiche de la connexion
    pub fn describe(&self, d: &mut Device) {
        d.add_info("ssid", self.ssid.clone());
        d.add_info("signal", self.signal);
        if self.generation > 0 {
            d.add_info("wifiGen", self.generation);
        }
        let band = match self.mhz {
            2400..=2500 => Some("2.4"),
            4900..=5900 => Some("5"),
            5925..=7125 => Some("6"),
            _ if self.mhz == 0 && (1..=14).contains(&self.channel) => Some("2.4"),
            _ => None,
        };
        if let Some(b) = band {
            d.add_info("band", b);
        }
        if self.channel > 0 {
            d.add_info("channel", self.channel);
        }
        if self.tx_mbps > 0.0 {
            d.add_info("txRate", self.tx_mbps);
        }
    }
}
