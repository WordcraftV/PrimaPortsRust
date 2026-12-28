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

/// Lancé sans avoir été rangé dans Applications : n'existe que sur Mac
#[cfg(not(target_os = "macos"))]
pub fn misplaced() -> bool {
    false
}
/// Notifications refusées par l'utilisateur ou par macOS, seul à demander un accord
#[cfg(not(target_os = "macos"))]
pub fn notifications_blocked() -> bool {
    false
}
