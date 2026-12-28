//! RustPorts — cœur de l'application : collecte native (Windows, Linux, Mac), rapprochement des prises, conseils,
//! réglages et journal. Tout ce qui ne dépend pas du système est testé partout.
/// Nom de l'application, le même que dans `ui/i18n.js`. Jusqu'à la 2.5.1, cette version s'appelait PrimaPorts, comme la
/// version Electron, qui garde ce nom.
pub const PRODUCT: &str = "RustPorts";
/// Système d'exploitation, tel qu'il est nommé dans les textes affichés (« {os} »)
pub const OS: &str = if cfg!(windows) {
    "Windows"
} else if cfg!(target_os = "macos") {
    "macOS"
} else {
    "Linux"
};

pub mod alerts;
pub mod decode;
pub mod edid;
pub mod engine;
pub mod live;
pub mod log;
pub mod model;
pub mod names;
pub mod ports;
pub mod text;

// Même façade pour tous les systèmes : `collect::Collector`, `collect::system` (relevés d'un instant) et `watch`
#[cfg(windows)]
pub mod collect;
#[cfg(windows)]
pub mod watch;
#[cfg(windows)]
pub mod win;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{collect, desktop, watch};

// Le Mac se déduit d'une photo de son registre : cette partie est essayée sur tous les systèmes
#[cfg(any(target_os = "macos", test))]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::{collect, watch};
