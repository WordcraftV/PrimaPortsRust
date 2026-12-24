//! RustPorts — cœur de l'application : collecte native (Windows), rapprochement des prises, conseils,
//! réglages et journal. Tout ce qui ne dépend pas de Windows est testé sur n'importe quel système.
/// Nom de l'application, le même que dans `ui/i18n.js`. Jusqu'à la 2.5.1, cette version s'appelait PrimaPorts, comme la
/// version Electron, qui garde ce nom.
pub const PRODUCT: &str = "RustPorts";

pub mod alerts;
pub mod decode;
pub mod edid;
pub mod engine;
pub mod log;
pub mod model;
pub mod ports;
pub mod text;

#[cfg(windows)]
pub mod collect;
#[cfg(windows)]
pub mod win;
#[cfg(windows)]
pub mod watch;
