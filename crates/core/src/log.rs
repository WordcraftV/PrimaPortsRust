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
        let _ = writeln!(f, "{} {}", now_iso(), scrub(&message.replace(['\r', '\n'], " "), &private_names()));
    }
}

/// Contenu du journal (session précédente comprise). Nettoyé aussi à la lecture : des lignes ont pu être écrites par
/// une version qui masquait moins bien.
pub fn read() -> String {
    let Some(dir) = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).clone() else { return String::new() };
    let names = private_names();
    let text: String = [OLD, FILE].iter().filter_map(|f| fs::read_to_string(dir.join(f)).ok()).collect();
    text.lines().map(|l| scrub(l, &names) + "\n").collect()
}

/// Noms à ne jamais laisser dans le journal : l'utilisateur, son dossier, le PC. Trois lettres au moins : plus courts,
/// ce serait n'importe quel mot.
fn private_names() -> Vec<String> {
    let var = |k: &&str| std::env::var(k).unwrap_or_default();
    let folders = ["USERPROFILE", "HOME"].iter().map(var).filter_map(|p| p.rsplit(['\\', '/']).next().map(String::from));
    let names: Vec<String> = folders.chain(["USERNAME", "USER", "COMPUTERNAME"].iter().map(var)).filter(|n| n.chars().count() >= 3).collect();
    // Dans une adresse « file:/// », les espaces deviennent %20. Le nom le plus long d'abord : « Jean Dupont » avant « Jean »
    let mut all: Vec<String> = names.iter().filter(|n| n.contains(' ')).map(|n| n.replace(' ', "%20")).chain(names.iter().cloned()).collect();
    all.sort_by_key(|n| std::cmp::Reverse(n.len()));
    all
}

/// Retire d'une ligne ce qui désigne l'utilisateur, sous toutes les formes que Windows lui donne
fn scrub(line: &str, names: &[String]) -> String {
    names.iter().fold(hide_folders(line), |t, n| hide_name(&t, n))
}

/// Dossier personnel : « C:\Users\Jean Dupont », « file:///C:/Users/Jean%20Dupont », nom court « JEANDU~1 »
fn hide_folders(line: &str) -> String {
    let (mut out, mut after_users, mut first) = (String::with_capacity(line.len()), false, true);
    for part in line.split_inclusive(['\\', '/']) {
        let name = part.trim_end_matches(['\\', '/']);
        if !name.is_empty() {
            // Un nom de dossier s'arrête au premier caractère que Windows y interdit
            let end = name.find([':', '*', '?', '"', '<', '>', '|']).unwrap_or(name.len());
            let short = !first && name[..end].split_once('~').is_some_and(|(a, b)| (1..=6).contains(&a.chars().count()) && b.starts_with(|c: char| c.is_ascii_digit()));
            out.push_str(if end > 0 && (after_users || short) { "~" } else { &name[..end] });
            out.push_str(&name[end..]);
            after_users = name.eq_ignore_ascii_case("users");
            first = false;
        }
        out.push_str(&part[name.len()..]);
    }
    out
}

/// Un nom entier, quelle que soit la casse (« JEAN », mais pas le début de « jeannette »)
fn hide_name(text: &str, name: &str) -> String {
    let (t, n): (Vec<char>, Vec<char>) = (text.chars().collect(), name.chars().collect());
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    let (mut out, mut i) = (String::with_capacity(text.len()), 0);
    while i < t.len() {
        let end = i + n.len();
        let found = end <= t.len() && t[i..end].iter().zip(&n).all(|(a, b)| same(*a, *b));
        if found && (i == 0 || !t[i - 1].is_alphanumeric()) && t.get(end).is_none_or(|c| !c.is_alphanumeric()) {
            out.push('~');
            i = end;
        } else {
            out.push(t[i]);
            i += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nom_de_l_utilisateur_masque_sous_toutes_ses_formes() {
        let names: Vec<String> = ["Jean%20Dupont", "Jean Dupont", "PC-DE-JEAN"].map(String::from).to_vec();
        for (line, expected) in [
            (r"open C:\Users\Jean Dupont\AppData\x", r"open C:\Users\~\AppData\x"),
            (r"C:\Users\JEANDU~1\AppData\Local\Temp\x", r"C:\Users\~\AppData\Local\Temp\x"),
            (r"D:\Profils\JEANDU~1.DOM\x", r"D:\Profils\~\x"),
            (r"D:\Profils\jean dupont\x", r"D:\Profils\~\x"),
            ("'file:///C:/Users/Jean%20Dupont/AppData/x'", "'file:///C:/Users/~/AppData/x'"),
            ("file:///D:/Profils/Jean%20Dupont/x", "file:///D:/Profils/~/x"),
            (r"c:\users\jean dupont\AppData", r"c:\users\~\AppData"),
            (r#""C:\\Users\\Jean Dupont\\x""#, r#""C:\\Users\\~\\x""#),
            (r"C:\Users\Élodie: accès refusé", r"C:\Users\~: accès refusé"),
            (r"C:\Users\Jean Dupont", r"C:\Users\~"),
            ("serveur \\\\pc-de-jean\\partage", "serveur \\\\~\\partage"),
            // Le reste est intact
            ("collecte : 4 appareils, 0 prises, 22 ms", "collecte : 4 appareils, 0 prises, 22 ms"),
            ("src/worker.rs:12 à ~3 s, jeannette", "src/worker.rs:12 à ~3 s, jeannette"),
        ] {
            assert_eq!(scrub(line, &names), expected);
        }
    }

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
        // Ligne écrite par une version qui masquait moins bien : nettoyée à la lecture
        let _ = fs::OpenOptions::new().append(true).open(dir.join(FILE)).unwrap().write_all(b"2026 C:\\Users\\JEANDU~1\\x\n");
        assert!(read().contains(r"C:\Users\~\x") && !read().contains("JEANDU"));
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
