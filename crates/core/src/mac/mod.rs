//! Tout ce qui est propre au Mac. macOS décrit les appareils dans son registre (IOKit) : aucun programme lancé, aucun droit
//! d'administrateur, aucune autorisation à donner, et rien ne tourne entre deux branchements.
//!
//! La lecture du registre et des bibliothèques d'Apple n'existe que sur Mac ; ce qui en est déduit est essayé partout.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub mod collect;
mod display;
mod net;
mod power;
mod registry;
mod sockets;
mod sound;
mod storage;
#[cfg(target_os = "macos")]
mod sys;
#[cfg(test)]
mod tests;
mod thunderbolt;
mod usb;
#[cfg(target_os = "macos")]
pub mod watch;

use registry::Want;

const DISKS: Want = Want { class: storage::MEDIA, own: &["BSD Name", "Whole", "Size", "Removable"], up: &["Protocol Characteristics", "Device Characteristics"] };
const POWER: [Want; 2] = [Want { class: power::BATTERY, own: &[], up: &[] }, Want { class: power::PACK, own: &["BatteryData"], up: &[] }];
/// Éjection d'un disque
pub(crate) const WANTS_DISKS: &[Want] = &[DISKS];
/// Relevé de l'alimentation, une fois par seconde pendant la mesure d'un écran
const WANTS_POWER: &[Want] = &POWER;
/// Collecte complète
const WANTS: &[Want] = &[
    Want { class: sockets::SOCKET, own: &["PortDescription", "PortTypeDescription", "PortType", "PortNumber", "ConnectionActive", "TransportsSupported", "TransportsActive"], up: &["port-location"] },
    Want { class: sockets::TRANSPORT, own: &[], up: &[] },
    Want { class: sockets::SOURCE, own: &[], up: &[] },
    Want { class: usb::PORT, own: &["locationID", "UsbConnector", "usb-port-type", "UsbIOPort", usb::COMPANION[0], usb::COMPANION[1], usb::COMPANION[2]], up: &["port-number", "IOPCITunnelled"] },
    Want { class: usb::DEVICE, own: &[], up: &[] },
    Want { class: usb::INTERFACE, own: &["bInterfaceNumber", "bInterfaceClass", "bInterfaceSubClass", "bInterfaceProtocol", "kUSBString", "USB Interface Name"], up: &[] },
    Want {
        class: usb::HID,
        own: &["PrimaryUsagePage", "PrimaryUsage", "DeviceUsagePairs", "Transport", "Product", "Manufacturer", "VendorID", "ProductID", "SerialNumber", "DeviceAddress", "BatteryPercent", "Built-In"],
        up: &[],
    },
    Want { class: collect::WIRELESS, own: &["DeviceAddress", "Product", "BatteryPercent"], up: &[] },
    DISKS,
    Want { class: collect::NETWORK, own: &["BSD Name", "IOBuiltin"], up: &[] },
    Want { class: display::FRAMEBUFFER, own: &["DisplayAttributes", "Transport", "external"], up: &[] },
    Want { class: display::INTEL, own: &["IODisplayEDID", "DisplayVendorID", "DisplayProductID", "IODisplayPrefsKey"], up: &["connector-type"] },
    Want { class: thunderbolt::SWITCH, own: &["Device Vendor Name", "Device Model Name", "Depth", "Route String"], up: &["Socket ID"] },
    POWER[0],
    POWER[1],
];
