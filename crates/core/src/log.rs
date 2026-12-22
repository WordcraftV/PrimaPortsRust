//! Journal de diagnostic : ce que fait PrimaPorts et ce qui a échoué, pour comprendre un problème après coup.
//! Aucun nom d'appareil, de réseau ni d'utilisateur : seulement des nombres, des durées et des erreurs.
//! Il reste sur le PC ; l'utilisateur l'enregistre lui-même depuis le menu « … ».
use crate::model::now_iso;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Deux fichiers de cette taille au plus : le journal en cours et le précédent
const MAX_BYTES: u64 = 128 * 1024;
const FILE: &str = "diagnostic.log";
const OLD: &str = "diagnostic.old.log";
const CLOSED: &str = "arrêt normal";

static CURRENT: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Ouvre le journal dans `dir` et note chaque plantage. Renvoie `false` si la session précédente ne s'est pas
/// terminée normalement (plantage, processus arrêté, extinction de Windows).
pub fn start(dir: &Path) -> bool {
    let _ = fs::create_dir_all(dir);
    let clean = fs::read_to_string(dir.join(FILE)).map(|t| t.trim_end().ends_with(CLOSED) || t.trim().is_empty()).unwrap_or(true);
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir.to_path_buf());
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        write(&format!("PLANTAGE {info} (fil « {} »)", std::thread::current().name().unwrap_or("?")));
        previous(info);
    }));
    clean
}

pub fn stop() {
    write(CLOSED);
}

/// Ajoute une ligne datée. Sans effet si le journal n'est pas ouvert ou si le disque est plein.
pub fn write(message: &str) {
    // Un plantage peut survenir pendant une écriture : ne jamais attendre le verrou
    let Ok(dir) = CURRENT.try_lock() else { return };
    let Some(dir) = dir.as_ref() else { return };
    let file = dir.join(FILE);
    if fs::metadata(&file).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = fs::rename(&file, dir.join(OLD));
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&file) {
        let _ = writeln!(f, "{} {}", now_iso(), scrub(message));
    }
}

/// Contenu du journal (session précédente comprise)
pub fn read() -> String {
    let Some(dir) = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return String::new() };
    [OLD, FILE].iter().filter_map(|f| fs::read_to_string(dir.join(f)).ok()).collect()
}

/// Une ligne par message, sans le dossier personnel (il contient le nom de l'utilisateur)
fn scrub(message: &str) -> String {
    let one_line = message.replace(['\r', '\n'], " ");
    match std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        Ok(home) if home.len() > 3 => one_line.replace(&home, "~").replace(&home.replace('\\', "\\\\"), "~"),
        _ => one_line,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Un seul test : le journal est unique pour tout le programme
    #[test]
    fn journal_de_diagnostic() {
        let dir = std::env::temp_dir().join(format!("primaports-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert!(start(&dir), "première session : rien d'anormal");
        write("collecte\n: 3 appareils");
        write(&format!("échec dans {}/x", std::env::var("HOME").unwrap_or_default()));
        let t = read();
        assert!(t.contains("Z collecte : 3 appareils") && t.lines().count() == 2, "{t}");
        assert!(std::env::var("HOME").map(|h| h.len() <= 3 || !t.contains(&h)).unwrap_or(true));
        assert!(!start(&dir), "pas d'arrêt normal");
        let _ = std::thread::Builder::new().name("essai".into()).spawn(|| panic!("panne d'essai")).unwrap().join();
        assert!(read().contains("PLANTAGE") && read().contains("panne d'essai"));
        stop();
        assert!(start(&dir));
        // Taille bornée : l'ancien journal est remplacé, jamais accumulé
        for _ in 0..4000 {
            write(&"x".repeat(100));
        }
        let size: u64 = [FILE, OLD].iter().map(|f| fs::metadata(dir.join(f)).unwrap().len()).sum();
        assert!(size < 2 * MAX_BYTES + 1000, "{size}");
        *CURRENT.lock().unwrap() = None;
        let _ = fs::remove_dir_all(&dir);
    }
}
