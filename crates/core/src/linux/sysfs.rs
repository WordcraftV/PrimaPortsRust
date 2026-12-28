//! Lecture de /sys, /proc et /run. La racine est réglable : les essais lisent une fausse arborescence.
pub use crate::names::{clean, natural};
use std::fs;
use std::path::{Path, PathBuf};

/// Racine du système de fichiers
#[derive(Clone, Debug)]
pub struct Root(PathBuf);

impl Default for Root {
    fn default() -> Self {
        Root("/".into())
    }
}

impl Root {
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Root(dir.into())
    }
    /// Le vrai système : ses services et ses pilotes peuvent être interrogés
    pub fn is_real(&self) -> bool {
        self.0 == Path::new("/")
    }
    /// Chemin d'un fichier (« sys/class/net »)
    pub fn path(&self, rel: &str) -> PathBuf {
        self.0.join(rel.trim_start_matches('/'))
    }
    /// Contenu d'un dossier : (nom, dossier réel, liens suivis), dans l'ordre où on les compterait (usb2 avant usb10)
    pub fn list(&self, rel: &str) -> Vec<(String, PathBuf)> {
        let mut out: Vec<(String, PathBuf)> = names(&self.path(rel)).into_iter().filter_map(|n| Some((n.clone(), fs::canonicalize(self.path(rel).join(n)).ok()?))).collect();
        out.sort_by_key(|(n, _)| natural(n));
        out
    }
}

/// Noms des entrées d'un dossier (vide s'il n'existe pas)
pub fn names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir).map(|l| l.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect()).unwrap_or_default()
}

/// Attribut d'un périphérique ; rien s'il est absent, illisible ou vide
pub fn read(dir: &Path, file: &str) -> Option<String> {
    let bytes = fs::read(dir.join(file)).ok()?;
    Some(clean(&String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]))).filter(|s| !s.is_empty())
}
pub fn num(dir: &Path, file: &str) -> Option<i64> {
    read(dir, file)?.parse().ok()
}
/// Nombre en hexadécimal, avec ou sans « 0x »
pub fn hex(dir: &Path, file: &str) -> Option<u32> {
    let s = read(dir, file)?;
    u32::from_str_radix(s.trim_start_matches("0x"), 16).ok()
}
/// Nom de ce que vise un lien (« driver » → « usbhid »)
pub fn link_name(dir: &Path, link: &str) -> Option<String> {
    Some(fs::read_link(dir.join(link)).ok()?.file_name()?.to_str()?.to_string())
}
/// Lignes `CLÉ=valeur` d'un fichier « uevent » ou de la base d'udev (préfixe « E: »)
pub fn pairs(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.lines().filter_map(|l| l.strip_prefix("E:").unwrap_or(l).split_once('='))
}

/// Ce qu'udev sait d'un périphérique (« b8:17 » disque, « n3 » carte réseau) : nom, système de fichiers…
pub fn udev(root: &Root, id: &str) -> Vec<(String, String)> {
    let text = fs::read(root.path("run/udev/data").join(id)).unwrap_or_default();
    pairs(&String::from_utf8_lossy(&text)).map(|(k, v)| (k.to_string(), clean(v))).collect()
}
pub fn find<'a>(list: &'a [(String, String)], key: &str) -> Option<&'a str> {
    list.iter().find(|(k, v)| k == key && !v.is_empty()).map(|(_, v)| v.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lignes_d_udev() {
        assert_eq!(pairs("E:ID_FS_LABEL=CLE\nN:sdb1\nPOWER=a=b").collect::<Vec<_>>(), [("ID_FS_LABEL", "CLE"), ("POWER", "a=b")]);
    }
}
