//! Ce qu'un seul relevé ne montre pas : il faut en comparer plusieurs dans le temps.
//! - chargeur trop faible : la batterie se vide alors que le PC est branché ;
//! - déconnexions à répétition : faux contact, câble abîmé, pile faible ;
//! - nouveau clavier : un appareil jamais vu, qui peut taper à la place de l'utilisateur (clé USB piégée).
//!
//! Rien ici n'appelle le système ni ne lit l'heure : tout est testé. Mêmes règles dans la version Electron (`app/alerts.js`).
use crate::engine::unserialized_model;
use crate::model::{Advice, Keyboard, Power, Snapshot};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const MINUTE: i64 = 60_000;

/// Moins de `span` ms écoulées. Jamais vrai pour une date à venir : l'horloge du PC a pu être reculée.
fn within(at: i64, now: i64, span: i64) -> bool {
    (0..=span).contains(&now.saturating_sub(at))
}

// ------------------------------------------------------------------ chargeur trop faible
/// Une pointe de consommation, ou les secondes qui suivent le branchement, ne comptent pas : il faut plusieurs relevés,
/// plusieurs minutes, et que la batterie ait vraiment perdu de l'énergie.
const DRAIN_W: f64 = 1.0;
const DRAIN_MS: i64 = 5 * MINUTE;
const DRAIN_READINGS: u32 = 3;
const DRAIN_SHARE: f64 = 0.01;
/// Plus aucun relevé depuis ce temps (cinq minutes d'habitude) : le PC a dormi, on repart de zéro
const DRAIN_GAP_MS: i64 = 12 * MINUTE;

#[derive(Default, Debug)]
pub struct Drain {
    since: i64,
    last: i64,
    from_wh: Option<f64>,
    readings: u32,
    misses: u32,
    raised: bool,
    /// Dernière puissance perdue
    watts: f64,
}

impl Drain {
    /// Relevé suivant. Vrai tant que la batterie se vide pour de bon alors que le PC est branché.
    fn step(&mut self, p: &Power, now: i64) -> bool {
        if !p.on_ac || !within(self.last, now, DRAIN_GAP_MS) {
            *self = Drain::default();
        }
        self.last = now;
        // PC fixe : aucun chargeur à changer. Un onduleur qui se teste vide aussi sa batterie, branché
        let Some(w) = p.drain_w.filter(|w| p.on_ac && p.laptop != Some(false) && *w >= DRAIN_W) else {
            // Un relevé isolé sans décharge ne prouve pas que le chargeur suffit
            self.misses += 1;
            if self.misses > 1 {
                *self = Drain { last: now, ..Default::default() };
            }
            return self.raised;
        };
        (self.misses, self.watts) = (0, w);
        if self.readings == 0 {
            (self.since, self.from_wh) = (now, p.remaining_wh);
        }
        self.readings += 1;
        let lost = self.from_wh.zip(p.remaining_wh).map_or(0.0, |(a, b)| a - b);
        let enough = p.capacity_wh.map_or(0.5, |c| c * DRAIN_SHARE);
        self.raised |= self.readings >= DRAIN_READINGS && now - self.since >= DRAIN_MS && lost >= enough;
        self.raised
    }
}

// ------------------------------------------------------------------ déconnexions à répétition
/// Revenu aussi vite, sur la même prise : ce n'est sans doute pas un débranchement voulu
const BACK_MS: i64 = 30_000;
const LOOSE_COUNT: usize = 3;
const LOOSE_MS: i64 = 10 * MINUTE;

#[derive(Default, Debug)]
struct Contact {
    /// Dernier départ : heure et prise
    gone: Option<(i64, Value)>,
    /// Retours rapides des dix dernières minutes
    blips: Vec<i64>,
    /// Début de l'épisode, quand l'appareil est jugé instable
    since: Option<i64>,
    /// Dernier événement : de quoi nommer l'appareil et sa prise, même absent
    event: Value,
}

/// Prise d'un appareil instable, pour réunir ceux qui se déconnectent ensemble (hub, station d'accueil)
fn place(id: &str, e: &Value) -> String {
    if e["category"] == "dock" {
        return id.into();
    }
    match (e["dock"].as_str(), e["port"]["type"].as_str()) {
        (Some(dock), _) => dock.into(),
        (_, Some("usb" | "usb-a" | "usb-c")) => e["port"].to_string(),
        _ => id.into(),
    }
}

#[derive(Default, Debug)]
pub struct Contacts(BTreeMap<String, Contact>);

impl Contacts {
    /// Branchements et débranchements d'une collecte. Ceux d'un appareil instable sont marqués : `quiet` (pas de
    /// notification) et `flap` (début de l'épisode : le journal ne garde que le dernier). Renvoie les appareils devenus
    /// instables à l'instant.
    fn step(&mut self, events: &mut [Value], now: i64) -> Vec<String> {
        for e in events.iter() {
            let Some(id) = e["id"].as_str() else { continue };
            let c = self.0.entry(id.into()).or_default();
            if e["type"] == "removed" {
                // Déjà « quiet » : éjecté par l'utilisateur, ce n'est pas un faux contact
                c.gone = (e["quiet"] != true).then(|| (now, e["port"].clone()));
            } else if c.gone.take().is_some_and(|(at, port)| within(at, now, BACK_MS) && port == e["port"]) {
                c.blips.push(now);
            }
            c.event = e.clone();
        }
        let mut fresh = Vec::new();
        for (id, c) in &mut self.0 {
            c.blips.retain(|t| within(*t, now, LOOSE_MS));
            if c.blips.is_empty() {
                c.since = None; // dix minutes de calme : c'est fini
            } else if c.since.is_none() && c.blips.len() >= LOOSE_COUNT {
                c.since = Some(now);
                fresh.push(id.clone());
            }
        }
        for e in events.iter_mut() {
            if let Some(since) = e["id"].as_str().and_then(|id| self.0.get(id)).and_then(|c| c.since) {
                e["quiet"] = json!(true);
                e["flap"] = json!(since);
            }
        }
        self.0.retain(|_, c| !c.blips.is_empty() || c.gone.as_ref().is_some_and(|(at, _)| within(*at, now, BACK_MS)));
        fresh
    }

    /// Un conseil par prise, avec les appareils concernés. La station d'accueil parle pour tout ce qu'elle porte.
    fn advice(&self, s: &Snapshot) -> Vec<(Advice, Vec<&String>)> {
        let mut groups: BTreeMap<String, Vec<(&String, &Contact)>> = BTreeMap::new();
        for (id, c) in self.0.iter().filter(|(_, c)| c.since.is_some()) {
            groups.entry(place(id, &c.event)).or_default().push((id, c));
        }
        let mut out: Vec<(Advice, Vec<&String>)> = groups
            .into_values()
            .map(|list| {
                let (id, c) = *list.iter().find(|(_, c)| c.event["category"] == "dock").unwrap_or(&list[0]);
                let e = &c.event;
                let cause = match (e["category"].as_str(), e["connection"].as_str()) {
                    (Some("power"), _) => "charger",
                    (_, Some(k)) if k.starts_with("bluetooth") => "radio",
                    _ => "cable",
                };
                let a = Advice {
                    key: format!("loose:{id}"),
                    kind: "loose".into(),
                    device_id: Some(id.clone()),
                    port_ref: s.device(id).and_then(|d| d.port_ref.clone()),
                    cause: Some(cause.into()),
                    count: list.iter().map(|(_, c)| c.blips.len() as u32).max(),
                    others: (list.len() > 1).then(|| list.len() as u32 - 1),
                    device: Some(about(e)),
                    ..Default::default()
                };
                (a, list.iter().map(|(id, _)| *id).collect())
            })
            .collect();
        out.sort_by(|a, b| a.0.key.cmp(&b.0.key)); // ordre fixe : la liste ne bouge pas sous les yeux
        out
    }
}

/// De quoi nommer un appareil sans l'instantané : mêmes champs qu'un événement du journal
fn about(e: &Value) -> Value {
    let mut o = json!({ "name": e["name"], "nameKey": e["nameKey"], "category": e["category"], "connection": e["connection"] });
    if !e["alias"].is_null() {
        o["alias"] = e["alias"].clone();
    }
    o
}

// ------------------------------------------------------------------ nouveau clavier
/// Appareils qui peuvent taper au clavier, déjà vus sur ce PC → combien à la fois. Un appareil sans numéro de série est
/// retenu par son modèle : le changer de prise n'en fait pas un inconnu, mais un second du même modèle, si.
pub type Known = BTreeMap<String, u32>;
const KNOWN_MAX: usize = 500;

/// Claviers jamais vus sur ce PC, aussitôt retenus. Au tout premier passage (`known` vide de tout), ceux qui sont là sont
/// ceux de l'utilisateur. `before` : claviers de la collecte précédente. Le second résultat dit si la liste a changé.
fn strangers(present: &[Keyboard], known: &mut Option<Known>, before: &[Keyboard]) -> (Vec<Keyboard>, bool) {
    let first = known.is_none();
    let known = known.get_or_insert_with(Known::new);
    let mut models: BTreeMap<String, Vec<&Keyboard>> = BTreeMap::new();
    for k in present {
        models.entry(unserialized_model(&k.id).unwrap_or_else(|| k.id.to_uppercase())).or_default().push(k);
    }
    let (mut fresh, mut changed) = (Vec::new(), first);
    for (key, mut list) in models {
        let seen = known.get(&key).copied().unwrap_or(0) as usize;
        if list.len() <= seen {
            continue;
        }
        changed = true;
        if known.len() >= KNOWN_MAX && !known.contains_key(&key) {
            known.pop_first();
        }
        known.insert(key, list.len() as u32);
        if !first {
            // Le nouveau venu d'abord, pas celui qui était déjà branché
            list.sort_by_key(|k| before.iter().any(|b| b.id == k.id));
            fresh.extend(list.iter().take(list.len() - seen).map(|k| (*k).clone()));
        }
    }
    (fresh, changed)
}

fn keyboard_advice(k: &Keyboard, s: &Snapshot) -> Advice {
    let device = match s.device(&k.id) {
        Some(d) => json!({ "name": d.name, "nameKey": d.name_key, "category": d.category, "connection": d.connection }),
        None => json!({ "name": k.name, "nameKey": Value::Null, "category": "keyboard", "connection": "usb" }),
    };
    Advice {
        key: format!("keyboard:{}", k.id),
        kind: "keyboard".into(),
        device_id: Some(k.id.clone()),
        port_ref: s.device(&k.id).and_then(|d| d.port_ref.clone()),
        device: Some(device),
        ..Default::default()
    }
}

// ------------------------------------------------------------------ ensemble
#[derive(Default, Debug)]
pub struct Watch {
    drain: Drain,
    drained: bool,
    contacts: Contacts,
    keyboards: Vec<Keyboard>,
    strangers: Vec<Keyboard>,
}

impl Watch {
    /// Collecte suivante : ajoute à l'instantané les conseils en cours, en tête, et marque les événements à taire.
    /// Renvoie les conseils apparus à l'instant (à notifier une fois), et si la liste des claviers connus a changé.
    pub fn step(&mut self, s: &mut Snapshot, events: &mut [Value], known: &mut Option<Known>, now: i64) -> (Vec<Advice>, bool) {
        let (mut all, mut fresh) = (Vec::new(), Vec::new());

        let (new, changed) = strangers(&s.keyboards, known, &self.keyboards);
        self.keyboards = s.keyboards.clone();
        self.strangers.retain(|k| s.keyboards.iter().any(|p| p.id == k.id));
        for k in &new {
            fresh.push(keyboard_advice(k, s));
            if !self.strangers.iter().any(|x| x.id == k.id) {
                self.strangers.push(k.clone());
            }
        }
        all.extend(self.strangers.iter().map(|k| keyboard_advice(k, s)));

        let unstable = self.contacts.step(events, now);
        for (a, ids) in self.contacts.advice(s) {
            // Tous nouveaux : un appareil de plus derrière un hub déjà signalé ne redonne pas l'alerte
            if !ids.is_empty() && ids.iter().all(|id| unstable.contains(id)) {
                fresh.push(a.clone());
            }
            all.push(a);
        }

        let was = std::mem::replace(&mut self.drained, self.drain.step(&s.power, now));
        if self.drained {
            let a = Advice { key: "charger:weak".into(), kind: "charger".into(), device_id: Some("POWER:AC".into()), watts: Some(self.drain.watts), ..Default::default() };
            if !was {
                fresh.push(a.clone());
            }
            all.push(a);
        }

        all.append(&mut s.advice);
        s.advice = all;
        (fresh, changed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Device;

    fn power(drain: Option<f64>, remaining: f64) -> Power {
        Power { on_ac: true, has_battery: true, drain_w: drain, capacity_wh: Some(50.0), remaining_wh: Some(remaining), ..Default::default() }
    }
    const T: i64 = 1_800_000_000_000;

    #[test]
    fn chargeur_trop_faible_apres_plusieurs_minutes() {
        let mut d = Drain::default();
        assert!(!d.step(&power(Some(6.0), 40.0), T));
        assert!(!d.step(&power(Some(6.0), 39.6), T + 3 * MINUTE));
        assert!(!d.step(&power(Some(6.0), 39.0), T + 4 * MINUTE), "assez perdu, mais trop tôt");
        assert!(d.step(&power(Some(6.0), 38.9), T + 6 * MINUTE));
        // Un relevé sans décharge ne l'efface pas, deux si
        assert!(d.step(&power(None, 38.9), T + 7 * MINUTE));
        assert!(d.step(&power(Some(5.0), 38.8), T + 8 * MINUTE));
        assert!(d.step(&power(None, 38.8), T + 9 * MINUTE));
        assert!(!d.step(&power(None, 38.8), T + 10 * MINUTE));
    }

    #[test]
    fn chargeur_suffisant_malgre_les_apparences() {
        // Pointe de consommation : la batterie n'a presque rien perdu
        let mut d = Drain::default();
        for i in 0..20 {
            assert!(!d.step(&power(Some(1.5), 40.0 - 0.01 * i as f64), T + i * 30_000), "perte trop petite");
        }
        // Sur batterie, ou décharge infime : jamais
        let mut d = Drain::default();
        for i in 0..20 {
            assert!(!d.step(&Power { on_ac: false, ..power(Some(20.0), 40.0 - i as f64) }, T + i * MINUTE));
        }
        let mut d = Drain::default();
        for i in 0..20 {
            assert!(!d.step(&power(Some(0.4), 40.0 - 0.1 * i as f64), T + i * MINUTE), "autodécharge");
        }
        // PC fixe : l'onduleur qui se teste vide sa batterie sans que rien ne soit à changer
        let mut d = Drain::default();
        for i in 0..20 {
            assert!(!d.step(&Power { laptop: Some(false), ..power(Some(80.0), 40.0 - i as f64) }, T + i * MINUTE));
        }
        // Le PC a dormi entre deux relevés : ce qu'il a perdu en veille, débranché, ne compte pas
        let mut d = Drain::default();
        d.step(&power(Some(6.0), 40.0), T);
        d.step(&power(Some(6.0), 39.9), T + MINUTE);
        assert!(!d.step(&power(Some(6.0), 20.0), T + 8 * 60 * MINUTE));
        assert!(!d.step(&power(Some(6.0), 19.9), T + 8 * 60 * MINUTE + MINUTE));
    }

    fn event(kind: &str, id: &str, port: Value) -> Value {
        json!({ "type": kind, "id": id, "name": id, "nameKey": null, "category": "usb", "connection": "usb", "port": port })
    }
    fn a1() -> Value {
        json!({ "type": "usb-a", "usb3": true, "n": 1 })
    }
    /// Débranché puis rebranché `back` ms plus tard ; renvoie les marques de l'événement de retour
    fn blip(c: &mut Contacts, ids: &[&str], port: Value, at: i64, back: i64) -> (Vec<String>, Vec<Value>) {
        let mut e: Vec<Value> = ids.iter().map(|i| event("removed", i, port.clone())).collect();
        let mut fresh = c.step(&mut e, at);
        let mut e: Vec<Value> = ids.iter().map(|i| event("added", i, port.clone())).collect();
        fresh.extend(c.step(&mut e, at + back));
        (fresh, e)
    }

    #[test]
    fn deconnexions_a_repetition_puis_le_calme() {
        let mut c = Contacts::default();
        let s = Snapshot::default();
        assert!(blip(&mut c, &["M"], a1(), T, 2_000).0.is_empty());
        let (fresh, e) = blip(&mut c, &["M"], a1(), T + MINUTE, 2_000);
        assert!(fresh.is_empty() && e[0].get("quiet").is_none(), "deux fois : encore rien");
        let (fresh, e) = blip(&mut c, &["M"], a1(), T + 2 * MINUTE, 2_000);
        assert_eq!((fresh, e[0]["quiet"].clone(), e[0]["flap"].clone()), (vec!["M".to_string()], json!(true), json!(T + 2 * MINUTE + 2_000)));
        let (fresh, e) = blip(&mut c, &["M"], a1(), T + 3 * MINUTE, 2_000);
        assert!(fresh.is_empty(), "une seule alerte par épisode");
        assert_eq!(e[0]["flap"], json!(T + 2 * MINUTE + 2_000), "même épisode");
        let a = &c.advice(&s)[0].0;
        assert_eq!((a.kind.as_str(), a.cause.as_deref(), a.count, a.others), ("loose", Some("cable"), Some(4), None));
        assert_eq!(a.device.as_ref().unwrap()["name"], "M", "nommé même absent de l'instantané");
        // Dix minutes sans déconnexion : terminé, et un nouvel épisode redonnera l'alerte
        c.step(&mut [], T + 14 * MINUTE);
        assert!(c.advice(&s).is_empty() && c.0.is_empty());
        // Horloge du PC reculée pendant un épisode : il s'arrête, au lieu de durer jusqu'à la date d'avant
        for i in 0..3 {
            blip(&mut c, &["M"], a1(), T + (20 + i) * MINUTE, 2_000);
        }
        assert_eq!(c.advice(&s).len(), 1);
        c.step(&mut [], T - 600 * MINUTE);
        assert!(c.advice(&s).is_empty());
    }

    #[test]
    fn debranchements_voulus_jamais_pris_pour_un_faux_contact() {
        let mut c = Contacts::default();
        for i in 0..6 {
            assert!(blip(&mut c, &["CLE"], a1(), T + i * MINUTE, 45_000).0.is_empty(), "remis tranquillement");
        }
        // Essayé sur plusieurs prises
        let mut c = Contacts::default();
        for i in 0..6 {
            let mut e = [event("removed", "CLE", json!({ "type": "usb-a", "usb3": true, "n": i }))];
            c.step(&mut e, T + i * 20_000);
            let mut e = [event("added", "CLE", json!({ "type": "usb-a", "usb3": true, "n": i + 1 }))];
            assert!(c.step(&mut e, T + i * 20_000 + 5_000).is_empty());
        }
        // Éjecté par l'utilisateur à chaque fois
        let mut c = Contacts::default();
        for i in 0..6 {
            let mut e = [event("removed", "CLE", a1())];
            e[0]["quiet"] = json!(true);
            c.step(&mut e, T + i * MINUTE);
            assert!(c.step(&mut [event("added", "CLE", a1())], T + i * MINUTE + 5_000).is_empty());
        }
        // Trois fois, mais étalées sur une heure
        let mut c = Contacts::default();
        for i in 0..4 {
            assert!(blip(&mut c, &["M"], a1(), T + i * 15 * MINUTE, 2_000).0.is_empty());
        }
    }

    #[test]
    fn un_hub_qui_se_deconnecte_ne_donne_qu_un_conseil() {
        let mut c = Contacts::default();
        for i in 0..3 {
            blip(&mut c, &["CLAVIER", "SOURIS", "CLE"], a1(), T + i * MINUTE, 3_000);
        }
        let s = Snapshot::default();
        let list = c.advice(&s);
        assert_eq!(list.len(), 1);
        assert_eq!((list[0].0.others, list[0].1.len()), (Some(2), 3));
        // Deux casques Bluetooth : chacun le sien, et la cause n'est pas un câble
        let mut c = Contacts::default();
        for i in 0..3 {
            for kind in ["removed", "added"] {
                let mut e: Vec<Value> = ["B1", "B2"].iter().map(|id| { let mut e = event(kind, id, json!({ "type": "bluetooth" })); e["connection"] = json!("bluetooth-le"); e }).collect();
                c.step(&mut e, T + i * MINUTE + if kind == "added" { 5_000 } else { 0 });
            }
        }
        assert_eq!(c.advice(&s).iter().map(|(a, _)| a.cause.clone().unwrap()).collect::<Vec<_>>(), ["radio", "radio"]);
        // Station d'accueil : c'est elle qui parle
        let mut c = Contacts::default();
        for i in 0..3 {
            for kind in ["removed", "added"] {
                let mut dock = event(kind, "DOCK:1", json!({ "type": "usb-c", "usb3": true, "n": null }));
                dock["category"] = json!("dock");
                let mut key = event(kind, "CLAVIER", json!({ "type": "usb-c", "usb3": true, "n": null }));
                key["dock"] = json!("DOCK:1");
                c.step(&mut [key, dock], T + i * MINUTE + if kind == "added" { 5_000 } else { 0 });
            }
        }
        let list = c.advice(&s);
        assert_eq!((list.len(), list[0].0.device_id.as_deref(), list[0].0.others), (1, Some("DOCK:1"), Some(1)));
    }

    fn kb(id: &str) -> Keyboard {
        Keyboard { id: id.into(), name: "Clavier".into() }
    }

    #[test]
    fn nouveau_clavier_signale_une_seule_fois() {
        const A2: &str = "USB\\VID_046D&PID_C52B\\6&1A2B3C&0&2";
        const A3: &str = "USB\\VID_046D&PID_C52B\\6&1A2B3C&0&3";
        const DUCK: &str = "USB\\VID_03EB&PID_2401\\123456";
        let mut known = None;
        let (fresh, changed) = strangers(&[kb(A2)], &mut known, &[]);
        assert!(fresh.is_empty() && changed, "premier passage : les claviers déjà là sont ceux de l'utilisateur");
        assert_eq!(strangers(&[kb(A2)], &mut known, &[kb(A2)]), (vec![], false));
        assert_eq!(strangers(&[kb(A3)], &mut known, &[]), (vec![], false), "le même, sur une autre prise");
        assert_eq!(strangers(&[kb(A2), kb(DUCK)], &mut known, &[kb(A2)]), (vec![kb(DUCK)], true));
        assert_eq!(strangers(&[kb(A2), kb(DUCK)], &mut known, &[]), (vec![], false), "connu, même après un redémarrage");
        // Une clé piégée qui copie le modèle du clavier de l'utilisateur, pendant que celui-ci est branché
        assert_eq!(strangers(&[kb(A2), kb(A3)], &mut known, &[kb(A2)]), (vec![kb(A3)], true));
        // Même modèle, autre numéro de série : un autre appareil
        assert_eq!(strangers(&[kb("USB\\VID_03EB&PID_2401\\999")], &mut known, &[]).0.len(), 1);
        // Aucun clavier au premier passage : le premier branché ensuite est nouveau
        let mut known = None;
        strangers(&[], &mut known, &[]);
        assert_eq!(strangers(&[kb(DUCK)], &mut known, &[]).0.len(), 1);
        // La liste reste bornée
        let mut known = Some((0..KNOWN_MAX).map(|i| (format!("K{i:04}"), 1)).collect::<Known>());
        strangers(&[kb(DUCK)], &mut known, &[]);
        assert_eq!(known.unwrap().len(), KNOWN_MAX);
    }

    #[test]
    fn conseils_en_tete_et_alertes_une_seule_fois() {
        let mut w = Watch::default();
        let mut known = Some(Known::new());
        let snap = || {
            let mut d = Device::new("USB\\VID_03EB&PID_2401\\1", "mouse", "Souris gravée", "usb");
            d.port_ref = Some("a1".into());
            Snapshot { devices: vec![d], keyboards: vec![kb("USB\\VID_03EB&PID_2401\\1")], advice: vec![Advice { kind: "speed".into(), ..Default::default() }], power: power(None, 40.0), ..Default::default() }
        };
        let mut s = snap();
        let (fresh, changed) = w.step(&mut s, &mut [], &mut known, T);
        assert!(changed);
        assert_eq!(fresh.iter().map(|a| a.kind.as_str()).collect::<Vec<_>>(), ["keyboard"]);
        assert_eq!(s.advice.iter().map(|a| a.kind.as_str()).collect::<Vec<_>>(), ["keyboard", "speed"], "le plus important d'abord");
        assert_eq!((s.advice[0].port_ref.as_deref(), s.advice[0].device.as_ref().unwrap()["name"].as_str()), (Some("a1"), Some("Souris gravée")));
        let mut s = snap();
        assert_eq!(w.step(&mut s, &mut [], &mut known, T + MINUTE), (vec![], false));
        assert_eq!(s.advice.len(), 2, "le conseil reste tant que l'appareil est là");
        let mut s = Snapshot { keyboards: vec![], ..snap() };
        w.step(&mut s, &mut [], &mut known, T + 2 * MINUTE);
        assert_eq!(s.advice.len(), 1, "débranché : plus rien à dire");
    }
}
