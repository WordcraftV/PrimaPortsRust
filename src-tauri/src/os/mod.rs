//! Ce que RustPorts demande au système, avec la même façade partout : préparation du programme, dossier des données,
//! démarrage avec la session, langue, icône près de l'horloge et raccourci global disponibles ou non.
#[cfg(windows)]
#[path = "windows.rs"]
mod imp;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;

pub use imp::*;
