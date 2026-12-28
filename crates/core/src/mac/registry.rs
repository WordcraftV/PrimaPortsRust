//! Photo du registre d'Apple (« IORegistry »), l'arbre où macOS décrit chaque appareil, chaque prise et chaque pilote.
//!
//! Une collecte photographie les seuls éléments utiles, et tout le reste ne lit que cette photo : les essais la remplacent par
//! celle d'autres Mac.
use crate::names::clean;
use serde_json::{json, Value};
use std::collections::HashMap;

/// Valeur d'une propriété
#[derive(Clone, Debug, PartialEq)]
pub enum Prop {
    Bool(bool),
    Int(i64),
    Real(f64),
    Text(String),
    Data(Vec<u8>),
    List(Vec<Prop>),
    Dict(Props),
}

impl Prop {
    /// Nombre ; ceux que donne le micrologiciel du Mac sont écrits en octets, le plus faible d'abord
    pub fn int(&self) -> Option<i64> {
        match self {
            Prop::Int(n) => Some(*n),
            Prop::Real(f) if f.is_finite() => Some(*f as i64),
            Prop::Data(b) if (1..=8).contains(&b.len()) => Some(b.iter().rev().fold(0i64, |n, &x| n << 8 | x as i64)),
            _ => None,
        }
    }
    /// Texte, propre à afficher ; rien s'il est vide
    pub fn text(&self) -> Option<String> {
        let t = match self {
            Prop::Text(t) => clean(t),
            Prop::Data(b) => clean(std::str::from_utf8(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).ok()?),
            _ => return None,
        };
        (!t.is_empty()).then_some(t)
    }
    pub fn yes(&self) -> bool {
        match self {
            Prop::Bool(b) => *b,
            Prop::Text(t) => t.eq_ignore_ascii_case("yes"),
            other => other.int().is_some_and(|n| n != 0),
        }
    }
    pub fn list(&self) -> &[Prop] {
        if let Prop::List(l) = self { l } else { &[] }
    }
    pub fn dict(&self) -> Option<&Props> {
        if let Prop::Dict(d) = self { Some(d) } else { None }
    }
    /// Pour le fichier de diagnostic
    pub fn json(&self) -> Value {
        match self {
            Prop::Bool(b) => json!(b),
            Prop::Int(n) => json!(n),
            Prop::Real(f) => json!(f),
            Prop::Text(t) => json!(clean(t)),
            Prop::Data(b) => json!(format!("<{}>", b.iter().take(64).map(|x| format!("{x:02x}")).collect::<String>())),
            Prop::List(l) => Value::Array(l.iter().take(24).map(Prop::json).collect()),
            Prop::Dict(d) => Value::Object(d.0.iter().map(|(k, v)| (k.clone(), v.json())).collect()),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Props(pub Vec<(String, Prop)>);

impl Props {
    pub fn get(&self, key: &str) -> Option<&Prop> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn int(&self, key: &str) -> Option<i64> {
        self.get(key)?.int()
    }
    pub fn text(&self, key: &str) -> Option<String> {
        self.get(key)?.text()
    }
    /// Première de ces propriétés qui contient un texte
    pub fn first(&self, keys: &[&str]) -> Option<String> {
        keys.iter().find_map(|k| self.text(k))
    }
    pub fn yes(&self, key: &str) -> bool {
        self.get(key).is_some_and(Prop::yes)
    }
    pub fn list(&self, key: &str) -> &[Prop] {
        self.get(key).map_or(&[], Prop::list)
    }
    pub fn dict(&self, key: &str) -> Option<&Props> {
        self.get(key)?.dict()
    }
}

/// Ce qu'une collecte demande au registre
#[derive(Clone, Copy)]
pub struct Want {
    /// Classe d'éléments, avec toutes celles qui en dérivent
    pub class: &'static str,
    /// Propriétés à lire (vide : toutes)
    pub own: &'static [&'static str],
    /// Propriétés à chercher chez ses parents quand il ne les a pas lui-même
    pub up: &'static [&'static str],
}

/// Un élément du registre
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub id: u64,
    /// Classe demandée, puis classe réelle
    pub of: &'static str,
    pub class: String,
    pub name: String,
    pub props: Props,
    pub parent: Option<u64>,
}

/// Un élément traversé en remontant vers la racine
#[derive(Clone, Debug, Default)]
pub struct Step {
    pub class: String,
    pub name: String,
    pub parent: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct Registry {
    pub nodes: Vec<Node>,
    pub steps: HashMap<u64, Step>,
}

impl Registry {
    /// Éléments d'une classe demandée
    pub fn all<'a>(&'a self, class: &'a str) -> impl Iterator<Item = &'a Node> {
        self.nodes.iter().filter(move |n| n.of == class)
    }
    /// Du parent direct jusqu'à la racine
    pub fn above(&self, node: &Node) -> Vec<u64> {
        let mut out = Vec::new();
        let mut next = node.parent;
        while let Some(id) = next.filter(|id| !out.contains(id) && out.len() < 64) {
            out.push(id);
            next = self.steps.get(&id).and_then(|s| s.parent);
        }
        out
    }
    /// Cet élément est-il sous l'un de ceux de `ids` ? Le plus proche
    pub fn owner(&self, node: &Node, ids: &dyn Fn(u64) -> bool) -> Option<u64> {
        self.above(node).into_iter().find(|&id| ids(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valeurs() {
        let p = Props(vec![
            ("port-number".into(), Prop::Data(vec![2, 0, 0, 0])),
            ("port-location".into(), Prop::Data(b"left-back\0".to_vec())),
            ("Amperage".into(), Prop::Int(-1759)),
            ("external".into(), Prop::Text("Yes".into())),
            ("vide".into(), Prop::Text("  ".into())),
            ("piège".into(), Prop::Text("Clé\u{1b}[31m\nUSB".into())),
        ]);
        assert_eq!((p.int("port-number"), p.text("port-location").as_deref(), p.int("Amperage")), (Some(2), Some("left-back"), Some(-1759)));
        assert_eq!((p.yes("external"), p.yes("absent"), p.text("vide"), p.text("piège").as_deref()), (true, false, None, Some("Clé [31m USB")));
        assert_eq!(p.first(&["absent", "vide", "port-location"]).as_deref(), Some("left-back"));
        assert_eq!((Prop::Data(vec![0; 9]).int(), Prop::Data(vec![0xFF, 0xFE]).text(), Prop::Real(f64::NAN).int()), (None, None, None));
    }

    #[test]
    fn remontee_vers_la_racine() {
        let step = |parent| Step { parent, ..Default::default() };
        let r = Registry { nodes: vec![Node { id: 9, parent: Some(3), ..Default::default() }], steps: HashMap::from([(3, step(Some(2))), (2, step(Some(1))), (1, step(Some(3)))]) };
        assert_eq!(r.above(&r.nodes[0]), [3, 2, 1], "un arbre qui boucle ne bloque rien");
        assert_eq!(r.owner(&r.nodes[0], &|id| id < 3), Some(2));
    }
}
