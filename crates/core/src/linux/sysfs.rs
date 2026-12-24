//! Lecture de /sys, /proc et /run. La racine est réglable : les essais lisent une fausse arborescence.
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

/// Clé de tri qui compte les nombres : « port2 » avant « port10 »
pub fn natural(name: &str) -> Vec<(String, u64)> {
    let mut out = vec![(String::new(), 0u64)];
    let mut digits = false;
    for c in name.chars() {
        if let Some(d) = c.to_digit(10) {
            let n = &mut out.last_mut().unwrap().1;
            *n = n.saturating_mul(10).saturating_add(d as u64);
            digits = true;
        } else {
            if std::mem::take(&mut digits) {
                out.push((String::new(), 0));
            }
            out.last_mut().unwrap().0.push(c);
        }
    }
    out
}

/// Texte venu d'un appareil : sur une ligne, sans caractère de commande, d'une longueur raisonnable
pub fn clean(text: &str) -> String {
    let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(256).collect();
    flat.split_whitespace().collect::<Vec<_>>().join(" ")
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
    fn ordre_naturel_et_textes_propres() {
        let mut v = vec!["usb10", "usb2", "1-10", "1-9", "1-9.2", "1-9.10"];
        v.sort_by_key(|n| natural(n));
        assert_eq!(v, ["1-9", "1-9.2", "1-9.10", "1-10", "usb2", "usb10"]);
        assert_eq!(clean("  Clé\u{1b}[31m\nUSB \u{0}"), "Clé [31m USB");
        assert_eq!(clean(&"x".repeat(5000)).len(), 256);
        assert_eq!(pairs("E:ID_FS_LABEL=CLE\nN:sdb1\nPOWER=a=b").collect::<Vec<_>>(), [("ID_FS_LABEL", "CLE"), ("POWER", "a=b")]);
    }
}
