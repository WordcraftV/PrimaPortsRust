//! Moteur : réglages, préférences, surnoms, journal des branchements, estimation de la consommation.
//! Même format de fichiers que PrimaPorts 1.x (`settings.json` et `history.json`) :
//! le journal et les réglages sont repris tels quels.
use crate::alerts::{Known, Watch};
use crate::model::{iso_from_ms, ms_from_iso, now_ms, Advice, Snapshot};
use crate::ports;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const WEEK_MS: i64 = 7 * 24 * 3600 * 1000;
/// Une mesure de consommation retenue toutes les 2 minutes au plus
const DRAW_EVERY_MS: i64 = 2 * 60 * 1000;
const HISTORY_MAX: usize = 500;
const MAX_NAME: usize = 60;
const MAX_ENTRIES: usize = 500;
/// Journal d'un appareil instable : écrit sur le disque une fois par minute au plus, pas à chaque déconnexion
const FLAP_SAVE_MS: i64 = 60_000;
/// Raccourcis globaux proposés (format des accélérateurs Electron / Tauri)
pub const SHORTCUTS: [&str; 3] = ["CommandOrControl+Alt+P", "CommandOrControl+Shift+P", "Alt+Shift+P"];
const BOOL_PREFS: [&str; 6] = ["notify", "notifyPlug", "notifyAdvice", "advice", "wifiDetails", "keyboardAlert"];

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().count() <= 512
}

#[derive(Clone, Debug, PartialEq)]
pub struct Draw {
    pub w: f64,
    pub at: i64,
}

/// Réglages enregistrés. Les clés inconnues (versions futures) sont conservées telles quelles.
#[derive(Clone, Debug)]
pub struct Settings {
    pub charger_w: Option<f64>,
    pub draws: Vec<Draw>,
    pub lang: String,
    pub notify: bool,
    pub notify_plug: bool,
    pub notify_advice: bool,
    pub advice: bool,
    /// Nom et signal du Wi‑Fi demandés par l'utilisateur (Windows 11 les lie à la localisation)
    pub wifi_details: bool,
    /// Prévenir quand un appareil jamais vu se présente comme un clavier
    pub keyboard_alert: bool,
    /// Ceux déjà vus (voir `alerts`) ; absent tant qu'aucune collecte n'a eu lieu
    pub keyboards: Option<Known>,
    pub shortcut: Option<String>,
    pub names: BTreeMap<String, String>,
    pub muted: Vec<String>,
    pub dismissed: Vec<String>,
    /// Sortie vidéo → (prise, indiquée par l'utilisateur ?) : voir `ports::Memory`
    pub outputs: BTreeMap<String, (String, bool)>,
    /// Modèle d'écran → (consommation mesurée en watts, date)
    pub measured: BTreeMap<String, (f64, String)>,
    extra: Map<String, Value>,
}

fn valid_output(key: &str) -> bool {
    (1..=32).contains(&key.len()) && key.chars().all(|c| c.is_ascii_alphanumeric())
}
fn valid_target(to: &str) -> bool {
    to == "other" || ((to.starts_with("port:") || to.starts_with("dock:")) && to.len() > 5 && valid_id(to))
}
const MAX_SCREEN_W: f64 = 200.0;

impl Default for Settings {
    fn default() -> Self {
        Settings::from_value(Value::Null)
    }
}

impl Settings {
    /// Lit des réglages en ne gardant que ce qui est valide (fichier abîmé ou modifié à la main)
    pub fn from_value(v: Value) -> Self {
        let mut m = match v {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        let flag = |m: &mut Map<String, Value>, k: &str| m.remove(k).and_then(|v| v.as_bool()).unwrap_or(true);
        let ids = |m: &mut Map<String, Value>, k: &str| -> Vec<String> {
            match m.remove(k) {
                Some(Value::Array(a)) => a.into_iter().filter_map(|x| x.as_str().map(String::from)).filter(|s| valid_id(s)).take(MAX_ENTRIES).collect(),
                _ => vec![],
            }
        };
        let charger_w = m.remove("chargerW").and_then(|v| v.as_f64()).filter(|w| (5.0..=300.0).contains(w));
        let draws = match m.remove("draws") {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|d| Some(Draw { w: d.get("w")?.as_f64()?, at: d.get("at")?.as_f64()? as i64 }))
                .filter(|d| d.w > 0.0)
                .collect(),
            _ => vec![],
        };
        let lang = match m.remove("lang").as_ref().and_then(|v| v.as_str()) {
            Some(l @ ("fr" | "en")) => l.to_string(),
            _ => "auto".into(),
        };
        let shortcut = m.remove("shortcut").and_then(|v| v.as_str().map(String::from)).filter(|s| SHORTCUTS.contains(&s.as_str()));
        let names = match m.remove("names") {
            Some(Value::Object(n)) => n
                .into_iter()
                .filter_map(|(k, v)| Some((k, v.as_str()?.to_string())))
                .filter(|(k, v)| valid_id(k) && !v.trim().is_empty() && v.chars().count() <= MAX_NAME)
                .take(MAX_ENTRIES)
                .collect(),
            _ => BTreeMap::new(),
        };
        let outputs = match m.remove("outputs") {
            Some(Value::Object(o)) => o
                .into_iter()
                .filter_map(|(k, v)| Some((k, (v.get("to")?.as_str()?.to_string(), v.get("user").and_then(Value::as_bool).unwrap_or(false)))))
                .filter(|(k, (to, _))| valid_output(k) && valid_target(to))
                .take(MAX_ENTRIES)
                .collect(),
            _ => BTreeMap::new(),
        };
        let measured = match m.remove("measured") {
            Some(Value::Object(o)) => o
                .into_iter()
                .filter_map(|(k, v)| Some((k, (v.get("w")?.as_f64()?, v.get("at").and_then(Value::as_str).unwrap_or("").to_string()))))
                .filter(|(k, (w, _))| valid_id(k) && k.len() <= 64 && (0.0..=MAX_SCREEN_W).contains(w))
                .take(MAX_ENTRIES)
                .collect(),
            _ => BTreeMap::new(),
        };
        let keyboards = match m.remove("keyboards") {
            Some(Value::Object(o)) => Some(o.into_iter().filter_map(|(k, v)| Some((k, v.as_u64()?.min(100) as u32))).filter(|(k, n)| valid_id(k) && *n > 0).take(MAX_ENTRIES).collect()),
            _ => None,
        };
        Settings {
            outputs,
            measured,
            keyboards,
            charger_w,
            draws,
            lang,
            notify: flag(&mut m, "notify"),
            notify_plug: flag(&mut m, "notifyPlug"),
            notify_advice: flag(&mut m, "notifyAdvice"),
            advice: flag(&mut m, "advice"),
            wifi_details: m.remove("wifiDetails").and_then(|v| v.as_bool()).unwrap_or(false),
            keyboard_alert: flag(&mut m, "keyboardAlert"),
            shortcut,
            names,
            muted: ids(&mut m, "muted"),
            dismissed: ids(&mut m, "dismissed"),
            extra: m,
        }
    }

    pub fn to_value(&self) -> Value {
        let mut m = self.extra.clone();
        m.insert("chargerW".into(), json!(self.charger_w));
        m.insert("draws".into(), Value::Array(self.draws.iter().map(|d| json!({ "w": d.w, "at": d.at })).collect()));
        m.insert("lang".into(), json!(self.lang));
        m.insert("notify".into(), json!(self.notify));
        m.insert("notifyPlug".into(), json!(self.notify_plug));
        m.insert("notifyAdvice".into(), json!(self.notify_advice));
        m.insert("advice".into(), json!(self.advice));
        m.insert("wifiDetails".into(), json!(self.wifi_details));
        m.insert("keyboardAlert".into(), json!(self.keyboard_alert));
        if let Some(k) = &self.keyboards {
            m.insert("keyboards".into(), json!(k));
        }
        m.insert("shortcut".into(), json!(self.shortcut));
        m.insert("names".into(), json!(self.names));
        m.insert("muted".into(), json!(self.muted));
        m.insert("dismissed".into(), json!(self.dismissed));
        m.insert("outputs".into(), Value::Object(self.outputs.iter().map(|(k, (to, user))| (k.clone(), json!({ "to": to, "user": user }))).collect()));
        m.insert("measured".into(), Value::Object(self.measured.iter().map(|(k, (w, at))| (k.clone(), json!({ "w": w, "at": at }))).collect()));
        Value::Object(m)
    }
}

/// Lecture tolérante : fichier, sinon sa copie temporaire (arrêt pendant une écriture), sinon la version précédente
fn read_json(file: &Path) -> Option<Value> {
    [file.to_path_buf(), tmp_path(file), bak_path(file)].iter().find_map(|f| parse(f))
}
/// Contenu d'un fichier de données, s'il est intact (une coupure de courant peut le laisser vide ou rempli de zéros)
fn parse(file: &Path) -> Option<Value> {
    let v = serde_json::from_slice::<Value>(strip_bom(&fs::read(file).ok()?)).ok()?;
    (v.is_object() || v.is_array()).then_some(v)
}
fn strip_bom(b: &[u8]) -> &[u8] {
    b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(b)
}
/// Premier lancement avec un nouveau dossier de données : reprend les fichiers de l'ancien, sans y toucher.
/// Passe par un dossier temporaire : une copie interrompue ne laisse pas des réglages à moitié repris.
pub fn adopt_data(old: &Path, new: &Path) -> std::io::Result<bool> {
    if new.exists() || !old.is_dir() {
        return Ok(false);
    }
    let tmp = with_suffix(new, ".tmp");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    for f in ["settings.json", "history.json", "window.json", "icon.json"] {
        let from = [old.join(f), bak_path(&old.join(f))].into_iter().find(|p| parse(p).is_some());
        if let Some(from) = from {
            fs::copy(from, tmp.join(f))?;
        }
    }
    fs::rename(&tmp, new)?;
    Ok(true)
}

/// Dossier de cette version sous son ancien nom : il devient le nôtre, avec tout son contenu et sa date de création, dont
/// `forget_adopted` a besoin. Si un programme le retient, ses fichiers sont copiés.
pub fn rename_data(former: &Path, ours: &Path) -> std::io::Result<bool> {
    if ours.exists() || !former.is_dir() {
        return Ok(false);
    }
    fs::rename(former, ours).map(|_| true).or_else(|_| adopt_data(former, ours))
}

/// Renomme un dossier que son ancien propriétaire finit peut-être de lâcher : le moteur web met quelques secondes à
/// s'arrêter. Faux si le dossier est encore retenu après `patience` ; rien n'est alors perdu, il reste où il est.
pub fn move_dir(from: &Path, to: &Path, patience: Duration) -> bool {
    let start = Instant::now();
    while from.is_dir() && !to.exists() {
        if fs::rename(from, to).is_ok() {
            break;
        }
        if start.elapsed() >= patience {
            return false;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    true
}

/// Activité effacée par l'utilisateur : la part reprise de l'ancien dossier (`until` : moment de la reprise, en ms) y est
/// effacée aussi, sinon une copie resterait sur le PC. Ce que l'autre version a noté depuis lui appartient et reste.
pub fn forget_adopted(old: &Path, until: i64) {
    let file = old.join("history.json");
    if let Some(Value::Array(all)) = read_json(&file) {
        let kept: Vec<&Value> = all.iter().filter(|e| e["time"].as_str().and_then(ms_from_iso).is_some_and(|t| t > until)).collect();
        if kept.len() < all.len() {
            let _ = write_atomic(&file, serde_json::to_string(&kept).unwrap_or_default().as_bytes());
        }
    }
    let _ = fs::remove_file(bak_path(&file));
}

fn with_suffix(file: &Path, suffix: &str) -> PathBuf {
    let mut s = file.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}
fn tmp_path(file: &Path) -> PathBuf {
    with_suffix(file, ".tmp")
}
fn bak_path(file: &Path) -> PathBuf {
    with_suffix(file, ".bak")
}

/// Écrit dans un fichier temporaire, attend que le disque l'ait vraiment enregistré, puis le renomme : ni un arrêt
/// brutal ni une coupure de courant ne laissent un JSON tronqué
pub fn write_atomic(file: &Path, data: &[u8]) -> std::io::Result<()> {
    replace(file, data, false)
}
/// Comme `write_atomic`, en gardant la version précédente (`.bak`) si elle est intacte
fn write_backed(file: &Path, data: &[u8]) -> std::io::Result<()> {
    replace(file, data, true)
}
fn replace(file: &Path, data: &[u8], backup: bool) -> std::io::Result<()> {
    let tmp = tmp_path(file);
    {
        let mut f = fs::File::create(&tmp)?;
        std::io::Write::write_all(&mut f, data)?;
        let _ = f.sync_all();
    }
    if backup && parse(file).is_some() {
        let _ = fs::rename(file, bak_path(file)); // un arrêt ici : la copie temporaire, complète, est relue
    }
    if fs::rename(&tmp, file).is_err() {
        // Renommage refusé (antivirus qui tient le fichier…) : écriture directe
        fs::write(file, data)?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(())
}

pub struct Engine {
    dir: PathBuf,
    pub snapshot: Option<Snapshot>,
    pub history: Vec<Value>,
    pub settings: Settings,
    /// Surnom ou silence passé à un nouvel identifiant à la dernière collecte : l'interface doit relire les préférences
    pub prefs_moved: bool,
    /// Conseils apparus à la dernière collecte et qui méritent une notification (voir `alerts`)
    pub alerts: Vec<Advice>,
    /// Journal modifié autrement qu'en y ajoutant les événements de la dernière collecte : l'interface doit le relire
    pub history_rewritten: bool,
    watch: Watch,
    /// Conseils passagers masqués : jusqu'à la fin de l'épisode, jamais enregistrés
    hidden: BTreeSet<String>,
    /// Dernière écriture du journal
    history_saved: i64,
    /// Disques que l'utilisateur vient d'éjecter (demande, appareil) : il le sait, leur départ n'est pas notifié
    leaving: Vec<(String, String)>,
}

/// Modèle d'un appareil sans numéro de série. Windows lui fabrique alors un identifiant qui dépend de la prise
/// (« USB\\VID_046D&PID_C52B\\6&1A2B3C&0&2 » : un « & » en deuxième position), qui change donc avec elle.
pub(crate) fn unserialized_model(id: &str) -> Option<String> {
    let (model, instance) = id.rsplit_once('\\')?;
    let up = model.to_uppercase();
    (["USB\\", "USBSTOR\\", "DISPLAY\\"].iter().any(|p| up.starts_with(p)) && instance.as_bytes().get(1) == Some(&b'&')).then_some(up)
}

impl Engine {
    pub fn open(dir: impl Into<PathBuf>) -> Self {
        let dir = dir.into();
        let _ = fs::create_dir_all(&dir);
        let history = match read_json(&dir.join("history.json")) {
            Some(Value::Array(a)) => a.into_iter().filter(|e| e.is_object()).take(HISTORY_MAX).collect(),
            _ => vec![],
        };
        let settings = Settings::from_value(read_json(&dir.join("settings.json")).unwrap_or(Value::Null));
        Engine { dir, snapshot: None, history, settings, prefs_moved: false, alerts: vec![], history_rewritten: false, watch: Watch::default(), hidden: BTreeSet::new(), history_saved: 0, leaving: vec![] }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
    fn save_settings(&self) {
        let _ = write_backed(&self.dir.join("settings.json"), serde_json::to_string_pretty(&self.settings.to_value()).unwrap_or_default().as_bytes());
    }
    fn save_history(&self) {
        let _ = write_backed(&self.dir.join("history.json"), serde_json::to_string(&self.history).unwrap_or_default().as_bytes());
    }

    /// Intègre une nouvelle collecte : prises et conseils, surnoms, consommation estimée, branchements.
    /// Renvoie les événements (branché / débranché) depuis la collecte précédente ; `quiet` : à ne pas notifier.
    pub fn apply(&mut self, next: Snapshot) -> Vec<Value> {
        self.apply_at(next, now_ms())
    }
    fn apply_at(&mut self, mut next: Snapshot, now: i64) -> Vec<Value> {
        // Garde-fou : seuls les appareils réellement connectés et externes
        next.devices.retain(|d| d.status != "paired" && !d.tags.iter().any(|t| t == "internal" || t == "virtual"));
        // Au branchement, Windows annonce le secteur quelques secondes avant que la batterie cesse de se vider : ce premier
        // relevé ne dit rien du chargeur
        if self.snapshot.as_ref().is_some_and(|prev| !prev.power.on_ac) {
            next.power.drain_w = None;
        }
        let learned = ports::enrich_with(&mut next, &self.memory());
        self.learn(learned);
        self.follow_moved(&next);
        self.apply_names(&mut next);
        self.enrich_power(&mut next, true);
        let mut events = match &self.snapshot {
            Some(prev) => diff(prev, &next),
            None => vec![],
        };
        for e in &mut events {
            if let Some(i) = self.leaving.iter().position(|(_, id)| e["id"] == id.as_str()) {
                self.leaving.remove(i);
                if e["type"] == "removed" {
                    e["quiet"] = json!(true);
                }
            }
        }
        let (alerts, learned) = self.watch.step(&mut next, &mut events, &mut self.settings.keyboards, now);
        if learned {
            self.save_settings();
        }
        self.hidden.retain(|k| next.advice.iter().any(|a| a.key == *k)); // épisode terminé : le prochain sera montré
        self.alerts = alerts;
        self.record(&events, &next.generated_at, now);
        self.snapshot = Some(next);
        events
    }

    /// Ajoute les événements au journal. Un appareil qui se déconnecte sans arrêt n'y laisse que deux lignes, le constat
    /// et son dernier état : sans cela, il chasserait tout le reste.
    fn record(&mut self, events: &[Value], time: &str, now: i64) {
        self.history_rewritten = false;
        let mut lines = events.to_vec();
        for a in self.alerts.iter().filter(|a| a.kind == "loose") {
            let Some(mut e) = events.iter().find(|e| e["id"].as_str() == a.device_id.as_deref()).cloned() else { continue };
            e["type"] = json!("loose");
            e["time"] = json!(time);
            if let Some(o) = e.as_object_mut() {
                o.remove("flap");
            }
            lines.push(e);
            self.history_rewritten = true;
        }
        if lines.is_empty() {
            return;
        }
        for e in events.iter().filter(|e| e.get("flap").is_some()) {
            let n = self.history.len();
            self.history.retain(|h| h["id"] != e["id"] || h.get("flap") != e.get("flap"));
            self.history_rewritten |= self.history.len() != n;
        }
        let routine = lines.iter().all(|e| e.get("flap").is_some()) && (0..FLAP_SAVE_MS).contains(&now.saturating_sub(self.history_saved));
        lines.append(&mut self.history);
        lines.truncate(HISTORY_MAX);
        self.history = lines;
        if !routine {
            self.save_history();
            self.history_saved = now;
        }
    }

    fn memory(&self) -> ports::Memory {
        ports::Memory { outputs: self.settings.outputs.clone(), measured: self.settings.measured.clone() }
    }

    /// Mémorise les sorties vidéo reconnues sur un indice sûr (jamais à la place d'un choix de l'utilisateur)
    fn learn(&mut self, learned: Vec<(String, String)>) {
        let mut changed = false;
        for (out, to) in learned {
            if !valid_output(&out) || !valid_target(&to) {
                continue;
            }
            match self.settings.outputs.get(&out) {
                Some((_, true)) => continue,
                Some((t, false)) if *t == to => continue,
                None if self.settings.outputs.len() >= MAX_ENTRIES => continue,
                _ => {}
            }
            self.settings.outputs.insert(out, (to, false));
            changed = true;
        }
        if changed {
            self.save_settings();
        }
    }

    /// L'utilisateur indique où passe une sortie vidéo (`None` : laisser RustPorts deviner).
    /// Prise d'effet à la collecte suivante.
    pub fn set_output(&mut self, key: &str, to: Option<&str>) -> Result<Value, &'static str> {
        if !valid_output(key) || to.is_some_and(|t| !valid_target(t)) {
            return Err("invalid-output");
        }
        match to {
            None => {
                self.settings.outputs.remove(key);
            }
            Some(t) => {
                if !self.settings.outputs.contains_key(key) && self.settings.outputs.len() >= MAX_ENTRIES {
                    return Err("invalid-output");
                }
                self.settings.outputs.insert(key.into(), (t.into(), true));
            }
        }
        self.save_settings();
        Ok(self.prefs())
    }

    /// Consommation d'un modèle d'écran mesurée sur batterie (`None` : l'oublier). Prise d'effet à la collecte suivante.
    pub fn set_measured(&mut self, model: &str, w: Option<f64>) -> Result<Value, &'static str> {
        if !valid_id(model) || model.len() > 64 || w.is_some_and(|w| !(0.0..=MAX_SCREEN_W).contains(&w)) {
            return Err("invalid-measure");
        }
        match w {
            None => {
                self.settings.measured.remove(model);
            }
            Some(w) => {
                if !self.settings.measured.contains_key(model) && self.settings.measured.len() >= MAX_ENTRIES {
                    return Err("invalid-measure");
                }
                self.settings.measured.insert(model.into(), ((w * 10.0).round() / 10.0, crate::model::now_iso()));
            }
        }
        self.save_settings();
        Ok(self.prefs())
    }

    /// Appareil sans numéro de série branché sur une autre prise : son surnom et son silence le suivent. Seulement sans
    /// ambiguïté : un seul appareil de ce modèle branché, encore inconnu à cette place, et un seul réglage pour ce modèle.
    fn follow_moved(&mut self, s: &Snapshot) {
        let mut present: HashMap<String, Vec<&str>> = HashMap::new();
        for d in &s.devices {
            if let Some(m) = unserialized_model(&d.id) {
                present.entry(m).or_default().push(&d.id);
            }
        }
        let former = |keys: Vec<&String>, model: &str, id: &str| -> Option<String> {
            let same: Vec<&String> = keys.into_iter().filter(|k| unserialized_model(k).as_deref() == Some(model)).collect();
            match same.as_slice() {
                [k] if k.as_str() != id => Some(k.to_string()),
                _ => None,
            }
        };
        self.prefs_moved = false;
        for (model, ids) in &present {
            let [id] = ids.as_slice() else { continue };
            if let Some(old) = former(self.settings.names.keys().collect(), model, id) {
                if let Some(name) = self.settings.names.remove(&old) {
                    self.settings.names.insert(id.to_string(), name);
                    self.prefs_moved = true;
                }
            }
            if let Some(old) = former(self.settings.muted.iter().collect(), model, id) {
                self.settings.muted.retain(|m| *m != old);
                self.settings.muted.push(id.to_string());
                self.prefs_moved = true;
            }
        }
        if self.prefs_moved {
            self.save_settings();
        }
    }

    fn apply_names(&self, s: &mut Snapshot) {
        for d in &mut s.devices {
            d.alias = self.settings.names.get(&d.id).cloned();
        }
    }

    // Windows ne donne ni la puissance du chargeur (saisie par l'utilisateur ; Linux, parfois) ni la consommation du PC sur
    // secteur : les consommations mesurées sur batterie servent à l'estimer.
    fn enrich_power(&mut self, s: &mut Snapshot, record: bool) {
        let p = &mut s.power;
        let now = now_ms();
        if record && !p.on_ac {
            if let Some(w) = p.draw_w.filter(|w| *w > 0.0) {
                if self.settings.draws.last().is_none_or(|l| now.saturating_sub(l.at) >= DRAW_EVERY_MS) {
                    self.settings.draws.push(Draw { w, at: now });
                    let n = self.settings.draws.len();
                    if n > 20 {
                        self.settings.draws.drain(..n - 20);
                    }
                    self.save_settings();
                }
            }
        }
        let mut recent: Vec<f64> = self.settings.draws.iter().filter(|d| now.saturating_sub(d.at) < WEEK_MS).map(|d| d.w).collect();
        recent.sort_by(|a, b| a.total_cmp(b));
        // Indiquée par l'utilisateur, sinon annoncée par le chargeur USB‑C (Linux)
        p.charger_w = self.settings.charger_w.or(p.charger_seen_w);
        if !recent.is_empty() {
            p.pc_estimate_w = Some((recent[recent.len() / 2] * 10.0).round() / 10.0); // médiane
            p.pc_estimate_at = self.settings.draws.last().map(|d| iso_from_ms(d.at));
        } else {
            p.pc_estimate_w = None;
            p.pc_estimate_at = None;
        }
    }

    /// Republie l'instantané courant après un changement de réglage (surnom, chargeur)
    fn refresh_current(&mut self) {
        if let Some(mut s) = self.snapshot.take() {
            self.apply_names(&mut s);
            self.enrich_power(&mut s, false);
            self.snapshot = Some(s);
        }
    }

    // ---------------------------------------------------------------- préférences
    pub fn prefs(&self) -> Value {
        let s = &self.settings;
        json!({
            "notify": s.notify, "notifyPlug": s.notify_plug, "notifyAdvice": s.notify_advice, "advice": s.advice,
            "wifiDetails": s.wifi_details, "keyboardAlert": s.keyboard_alert, "shortcut": s.shortcut, "names": s.names, "muted": s.muted,
            "dismissed": s.dismissed.iter().chain(&self.hidden).collect::<Vec<_>>(),
            "outputs": s.outputs.iter().filter(|(_, (_, user))| *user).map(|(k, (to, _))| (k.clone(), json!(to))).collect::<Map<String, Value>>(),
        })
    }

    pub fn set_pref(&mut self, key: &str, value: &Value) -> Result<Value, &'static str> {
        if BOOL_PREFS.contains(&key) {
            let b = value.as_bool().ok_or("invalid-pref")?;
            let s = &mut self.settings;
            *match key {
                "notify" => &mut s.notify,
                "notifyPlug" => &mut s.notify_plug,
                "notifyAdvice" => &mut s.notify_advice,
                "wifiDetails" => &mut s.wifi_details,
                "keyboardAlert" => &mut s.keyboard_alert,
                _ => &mut s.advice,
            } = b;
        } else if key == "shortcut" {
            self.settings.shortcut = match value {
                Value::Null => None,
                Value::String(v) if SHORTCUTS.contains(&v.as_str()) => Some(v.clone()),
                _ => return Err("invalid-pref"),
            };
        } else {
            return Err("invalid-pref");
        }
        self.save_settings();
        Ok(self.prefs())
    }

    /// Surnom d'un appareil (texte vide : nom d'origine)
    pub fn set_name(&mut self, id: &str, name: &str) -> Result<Value, &'static str> {
        if !valid_id(id) {
            return Err("invalid-name");
        }
        let clean: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let n = clean.split_whitespace().collect::<Vec<_>>().join(" ");
        if n.chars().count() > MAX_NAME {
            return Err("invalid-name");
        }
        if n.is_empty() {
            self.settings.names.remove(id);
        } else {
            if !self.settings.names.contains_key(id) && self.settings.names.len() >= MAX_ENTRIES {
                return Err("invalid-name");
            }
            self.settings.names.insert(id.into(), n);
        }
        self.save_settings();
        self.refresh_current();
        Ok(self.prefs())
    }

    fn toggle(&mut self, list: &str, id: &str, on: bool) -> Result<Value, &'static str> {
        if !valid_id(id) {
            return Err("invalid-id");
        }
        let v = if list == "muted" { &mut self.settings.muted } else { &mut self.settings.dismissed };
        v.retain(|x| x != id);
        if on {
            if v.len() >= MAX_ENTRIES {
                return Err("invalid-id");
            }
            v.push(id.into());
        }
        self.save_settings();
        Ok(self.prefs())
    }
    /// Plus de notification pour cet appareil
    pub fn set_muted(&mut self, id: &str, on: bool) -> Result<Value, &'static str> {
        self.toggle("muted", id, on)
    }
    /// Conseil masqué. Un constat passager (déconnexions, nouveau clavier) ne l'est que pour cette fois.
    pub fn dismiss_advice(&mut self, key: &str) -> Result<Value, &'static str> {
        if key.starts_with("loose:") || key.starts_with("keyboard:") {
            if self.snapshot.as_ref().is_some_and(|s| s.advice.iter().any(|a| a.key == key)) {
                self.hidden.insert(key.into());
            }
            return Ok(self.prefs());
        }
        self.toggle("dismissed", key, true)
    }
    pub fn restore_advice(&mut self) -> Value {
        self.hidden.clear();
        self.settings.dismissed.clear();
        self.save_settings();
        self.prefs()
    }

    pub fn set_charger(&mut self, w: Option<f64>) -> Result<Option<f64>, &'static str> {
        if let Some(v) = w {
            if !(v.is_finite() && (5.0..=300.0).contains(&v)) {
                return Err("charger-range");
            }
        }
        self.settings.charger_w = w;
        self.save_settings();
        self.refresh_current();
        Ok(w)
    }

    pub fn set_lang(&mut self, lang: &str) -> Result<String, &'static str> {
        if !["auto", "fr", "en"].contains(&lang) {
            return Err("invalid-lang");
        }
        self.settings.lang = lang.into();
        self.save_settings();
        Ok(lang.into())
    }

    /// Fermeture : dernier état d'un appareil instable, pas encore écrit (voir `record`)
    pub fn close(&self) {
        if self.history.first().is_some_and(|e| e.get("flap").is_some()) {
            self.save_history();
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.save_history();
        let _ = fs::remove_file(bak_path(&self.dir.join("history.json"))); // effacé pour de bon
    }

    /// Appareil USB à éjecter pour un disque de l'instantané courant. L'interface ne donne que l'identifiant de
    /// l'appareil : l'appareil réellement éjecté vient du collecteur, jamais d'ailleurs.
    pub fn eject_target(&self, id: &str) -> Result<String, &'static str> {
        let d = self.snapshot.as_ref().and_then(|s| s.device(id)).ok_or("eject-unknown")?;
        match &d.eject {
            Some(e) if d.category == "storage" && e.len() > 4 && e.len() <= 512 && e.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("USB\\")) && !e.contains(['\r', '\n', '\0']) => Ok(e.clone()),
            _ => Err("eject-unknown"),
        }
    }

    /// Disques à proposer dans le menu de l'icône : identifiant de l'appareil et ses lettres (« E: »), un seul par appareil
    /// USB (un lecteur de cartes en montre plusieurs, éjectés ensemble)
    pub fn drives(&self) -> Vec<(&crate::model::Device, Vec<String>)> {
        let mut out: Vec<(&crate::model::Device, Vec<String>)> = vec![];
        for d in self.snapshot.iter().flat_map(|s| &s.devices).filter(|d| self.eject_target(&d.id).is_ok()) {
            let letters = d.info.iter().filter(|(k, _)| k == "volume").filter_map(|(_, v)| v["letter"].as_str().map(String::from));
            match out.iter_mut().find(|(o, _)| o.eject == d.eject) {
                Some((_, l)) => l.extend(letters),
                None => out.push((d, letters.collect())),
            }
        }
        out
    }

    /// L'utilisateur demande d'éjecter un disque : renvoie l'appareil USB à éjecter. La réponse à sa demande lui dira s'il peut
    /// débrancher : le départ de l'appareil ne sera pas annoncé en plus. C'est noté dès la demande, car une collecte peut tomber
    /// en pleine éjection, quand le disque est déjà parti mais pas encore l'appareil.
    pub fn start_ejecting(&mut self, id: &str) -> Result<String, &'static str> {
        let target = self.eject_target(id)?;
        self.ejection_refused(&target); // demande précédente restée sans suite
        self.leaving.extend(self.snapshot.iter().flat_map(|s| &s.devices).filter(|d| d.eject.as_ref() == Some(&target)).map(|d| (target.clone(), d.id.clone())));
        Ok(target)
    }
    /// L'appareil reste : s'il part ensuite, ce sera à signaler
    pub fn ejection_refused(&mut self, target: &str) {
        self.leaving.retain(|(t, _)| t != target);
    }

    /// Conseil affiché : réglage correspondant actif, conseil pas masqué
    pub fn shown(&self, a: &Advice) -> bool {
        (if a.kind == "keyboard" { self.settings.keyboard_alert } else { self.settings.advice }) && !self.settings.dismissed.contains(&a.key) && !self.hidden.contains(&a.key)
    }
}

/// Branchements et débranchements entre deux collectes. L'événement garde de quoi afficher la prise dans
/// n'importe quelle langue, même après débranchement.
/// Connexions sans fil au réseau (Wi‑Fi, 4G/5G) : elles vont et viennent seules (veille, changement de réseau),
/// ce n'est pas un branchement. Ni événement, ni notification, ni ligne dans le journal.
fn quiet(d: &crate::model::Device) -> bool {
    matches!(d.connection.as_str(), "wifi" | "cellular")
}

pub fn diff(prev: &Snapshot, next: &Snapshot) -> Vec<Value> {
    let before: HashSet<&str> = prev.devices.iter().map(|d| d.id.as_str()).collect();
    let after: HashSet<&str> = next.devices.iter().map(|d| d.id.as_str()).collect();
    let mut ports: HashMap<&str, &crate::model::Port> = prev.ports.iter().map(|p| (p.id.as_str(), p)).collect();
    ports.extend(next.ports.iter().map(|p| (p.id.as_str(), p)));
    let ev = |kind: &str, d: &crate::model::Device| {
        let port = match d.port_ref.as_deref().and_then(|r| ports.get(r)) {
            Some(p) => match &p.place {
                None => json!({ "type": p.kind, "usb3": p.usb3, "n": p.n }),
                Some(place) => json!({ "type": p.kind, "usb3": p.usb3, "n": p.n, "place": place }),
            },
            None => match &d.port_type {
                Some(t) => json!({ "type": t }),
                None => Value::Null,
            },
        };
        let mut e = json!({
            "time": next.generated_at, "type": kind, "id": d.id, "name": d.name, "nameKey": d.name_key,
            "category": d.category, "connection": d.connection, "port": port,
        });
        if let Some(a) = &d.alias {
            e["alias"] = json!(a);
        }
        if let Some(dock) = &d.dock {
            e["dock"] = json!(dock);
        }
        e
    };
    let mut out: Vec<Value> = next.devices.iter().filter(|d| !quiet(d) && !before.contains(d.id.as_str())).map(|d| ev("added", d)).collect();
    out.extend(prev.devices.iter().filter(|d| !quiet(d) && !after.contains(d.id.as_str())).map(|d| ev("removed", d)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Device, Power};

    fn tmpdir() -> PathBuf {
        let d = std::env::temp_dir().join(format!("rustports-test-{}-{}", std::process::id(), now_ms() ^ rand_suffix()));
        fs::create_dir_all(&d).unwrap();
        d
    }
    fn rand_suffix() -> i64 {
        use std::sync::atomic::{AtomicI64, Ordering};
        static N: AtomicI64 = AtomicI64::new(1);
        N.fetch_add(7919, Ordering::Relaxed)
    }
    fn snap(devices: Vec<Device>) -> Snapshot {
        Snapshot { generated_at: crate::model::now_iso(), devices, power: Power { on_ac: true, ..Default::default() }, ..Default::default() }
    }
    fn dev(id: &str) -> Device {
        Device::new(id, "usb", id, "usb")
    }

    #[test]
    fn branchements_journal_et_surnoms() {
        let dir = tmpdir();
        let mut e = Engine::open(&dir);
        assert!(e.apply(snap(vec![dev("M")])).is_empty());
        e.set_name("D", "  Clé\nrouge ").unwrap();
        let ev = e.apply(snap(vec![dev("M"), dev("D")]));
        assert_eq!(ev.len(), 1);
        assert_eq!((ev[0]["type"].as_str(), ev[0]["alias"].as_str()), (Some("added"), Some("Clé rouge")));
        let ev = e.apply(snap(vec![dev("D")]));
        assert_eq!(ev[0]["type"], "removed");
        assert_eq!(e.snapshot.as_ref().unwrap().devices[0].alias.as_deref(), Some("Clé rouge"));
        let saved: Value = serde_json::from_slice(&fs::read(dir.join("history.json")).unwrap()).unwrap();
        assert_eq!(saved.as_array().unwrap().len(), 2);
        assert!(!tmp_path(&dir.join("history.json")).exists());
        // Rechargé tel quel
        let e2 = Engine::open(&dir);
        assert_eq!(e2.history.len(), 2);
        assert_eq!(e2.settings.names.get("D").map(String::as_str), Some("Clé rouge"));
    }

    #[test]
    fn reglages_retrouves_apres_une_coupure_de_courant() {
        let dir = tmpdir();
        let mut e = Engine::open(&dir);
        e.set_name("A", "Disque photos").unwrap();
        e.set_name("B", "Souris").unwrap();
        // Fichier rempli de zéros : la version précédente est relue, et jamais remplacée par le fichier abîmé
        fs::write(dir.join("settings.json"), vec![0u8; 300]).unwrap();
        let mut e = Engine::open(&dir);
        assert_eq!(e.settings.names.get("A").map(String::as_str), Some("Disque photos"));
        e.set_muted("C", true).unwrap();
        fs::write(dir.join("settings.json"), b"").unwrap();
        assert_eq!(Engine::open(&dir).settings.names.get("A").map(String::as_str), Some("Disque photos"));
        // Un journal effacé l'est aussi dans la copie de secours
        e.apply(snap(vec![dev("M")]));
        e.apply(snap(vec![dev("M"), dev("N")]));
        e.apply(snap(vec![dev("M")]));
        assert!(bak_path(&dir.join("history.json")).exists());
        e.clear_history();
        assert!(!bak_path(&dir.join("history.json")).exists());
    }

    #[test]
    fn dossier_de_donnees_repris_une_seule_fois() {
        let base = tmpdir();
        let (old, new) = (base.join("PrimaPorts"), base.join("RustPorts"));
        let _ = fs::remove_dir_all(&base);
        assert!(!adopt_data(&old, &new).unwrap(), "rien à reprendre");
        Engine::open(&old).set_name("A", "Disque photos").unwrap();
        fs::write(old.join("Cookies"), "autre version").unwrap();
        assert!(adopt_data(&old, &new).unwrap());
        assert!(!new.join("Cookies").exists() && old.join("settings.json").exists());
        let mut e = Engine::open(&new);
        assert_eq!(e.settings.names["A"], "Disque photos");
        e.set_name("A", "Autre").unwrap();
        assert!(!adopt_data(&old, &new).unwrap());
        assert_eq!(Engine::open(&old).settings.names["A"], "Disque photos", "les deux versions ne se gênent plus");
    }

    #[test]
    fn dossier_de_l_ancien_nom_devient_le_notre() {
        let base = tmpdir();
        let (former, ours) = (base.join("PrimaPorts 2"), base.join("RustPorts"));
        let _ = fs::remove_dir_all(&base);
        assert!(!rename_data(&former, &ours).unwrap(), "rien à reprendre");
        Engine::open(&former).set_name("A", "Disque photos").unwrap();
        fs::write(former.join("diagnostic.log"), "journal").unwrap();
        assert!(rename_data(&former, &ours).unwrap());
        assert_eq!(Engine::open(&ours).settings.names["A"], "Disque photos");
        assert!(!former.exists() && ours.join("diagnostic.log").exists(), "déplacé, pas copié : aucun double ne reste");
        // L'ancienne version, relancée, recrée son dossier : le nôtre n'est pas écrasé
        Engine::open(&former).set_name("A", "Autre").unwrap();
        assert!(!rename_data(&former, &ours).unwrap());
        assert_eq!(Engine::open(&ours).settings.names["A"], "Disque photos");

        // Apparence et schéma, rangés par le moteur web
        let (from, to) = (base.join("ancien"), base.join("nouveau"));
        assert!(move_dir(&from, &to, Duration::ZERO), "rien à déplacer");
        fs::create_dir_all(from.join("EBWebView")).unwrap();
        assert!(move_dir(&from, &to, Duration::ZERO));
        assert!(!from.exists() && to.join("EBWebView").is_dir());
        fs::create_dir_all(&from).unwrap();
        assert!(move_dir(&from, &to, Duration::ZERO) && from.exists(), "destination déjà là : on n'y touche pas");
    }

    #[test]
    fn effacer_l_activite_efface_aussi_la_copie_d_origine() {
        let base = tmpdir();
        let (old, new) = (base.join("PrimaPorts"), base.join("RustPorts"));
        fs::create_dir_all(&old).unwrap();
        let file = old.join("history.json");
        // Dates du format de la version 1.x (heure locale et décalage)
        let ev = |time: &str, name: &str| json!({ "type": "added", "time": time, "name": name });
        let before = json!([ev("2026-12-03T10:00:00.0000000+01:00", "iPhone de Jean"), ev("illisible", "Clé de Jean")]);
        fs::write(&file, before.to_string()).unwrap();
        fs::write(old.join("history.json.bak"), before.to_string()).unwrap();
        assert!(adopt_data(&old, &new).unwrap());
        let adopted = ms_from_iso("2026-12-03T09:30:00Z").unwrap();
        // La version 1.x, toujours utilisée, a noté un branchement depuis
        let later = json!([ev("2026-12-03T11:00:00.0000000+01:00", "Souris"), before[0], before[1]]);
        fs::write(&file, later.to_string()).unwrap();
        let mut e = Engine::open(&new);
        assert_eq!(e.history.len(), 2);
        e.clear_history();
        forget_adopted(&old, adopted);
        let left = fs::read_to_string(&file).unwrap();
        assert!(!left.contains("Jean") && left.contains("Souris"), "{left}");
        assert!(!old.join("history.json.bak").exists());
        forget_adopted(&base.join("absent"), adopted); // pas de version 1.x : rien à faire
        assert!(!base.join("absent").exists());
    }

    #[test]
    fn surnom_et_silence_suivent_un_appareil_sans_numero_de_serie() {
        const A: &str = "USB\\VID_046D&PID_C52B\\6&1A2B3C&0&2";
        const B: &str = "USB\\VID_046D&PID_C52B\\6&1A2B3C&0&3";
        let mut e = Engine::open(tmpdir());
        e.apply(snap(vec![dev(A)]));
        e.set_name(A, "Ma souris").unwrap();
        e.set_muted(A, true).unwrap();
        e.apply(snap(vec![]));
        e.apply(snap(vec![dev(B)]));
        assert!(e.prefs_moved);
        assert_eq!(e.snapshot.as_ref().unwrap().devices[0].alias.as_deref(), Some("Ma souris"));
        assert_eq!((e.prefs()["names"].clone(), e.prefs()["muted"].clone()), (json!({ B: "Ma souris" }), json!([B])));
        // Deux souris identiques branchées : impossible de savoir laquelle, rien ne bouge
        e.apply(snap(vec![dev(A), dev(B)]));
        assert!(!e.prefs_moved);
        assert_eq!(e.prefs()["names"], json!({ B: "Ma souris" }));
        // Un numéro de série désigne un appareil précis : son surnom ne passe pas à un autre
        let (x, y) = ("USB\\VID_0781&PID_5581\\4C530001", "USB\\VID_0781&PID_5581\\4C530002");
        e.set_name(x, "Clé rouge").unwrap();
        e.apply(snap(vec![dev(y)]));
        assert_eq!(e.snapshot.as_ref().unwrap().devices[0].alias, None);
    }

    #[test]
    fn preferences_validees() {
        let mut e = Engine::open(tmpdir());
        assert_eq!(e.prefs(), json!({ "notify": true, "notifyPlug": true, "notifyAdvice": true, "advice": true, "wifiDetails": false, "keyboardAlert": true, "shortcut": null, "names": {}, "muted": [], "dismissed": [], "outputs": {} }));
        assert_eq!(e.set_pref("notifyPlug", &json!(false)).unwrap()["notifyPlug"], false);
        assert_eq!(e.set_pref("shortcut", &json!("CommandOrControl+Alt+P")).unwrap()["shortcut"], "CommandOrControl+Alt+P");
        assert_eq!(e.set_pref("shortcut", &json!("Ctrl+Alt+Delete")), Err("invalid-pref"));
        assert_eq!(e.set_pref("notify", &json!("oui")), Err("invalid-pref"));
        assert_eq!(e.set_pref("__proto__", &json!(true)), Err("invalid-pref"));
        assert_eq!(e.set_name("X", &"a".repeat(61)), Err("invalid-name"));
        assert_eq!(e.set_muted("", true), Err("invalid-id"));
        assert_eq!(e.set_charger(Some(1000.0)), Err("charger-range"));
        assert_eq!(e.set_charger(Some(f64::NAN)), Err("charger-range"));
        assert_eq!(e.set_charger(Some(65.0)), Ok(Some(65.0)));
        assert!(e.set_lang("de").is_err());
        e.set_muted("D", true).unwrap();
        e.dismiss_advice("speed:D").unwrap();
        assert_eq!(e.prefs()["muted"], json!(["D"]));
        assert_eq!(e.restore_advice()["dismissed"], json!([]));
    }

    #[test]
    fn reglages_abimes_remplaces_par_des_valeurs_sures() {
        let dir = tmpdir();
        fs::write(dir.join("settings.json"), r#"{"notify":"yes","shortcut":"Alt+F4","names":{"X":42,"Y":" Clé "},"muted":"X","dismissed":[1,"speed:Y"],"futur":{"a":1}}"#).unwrap();
        let e = Engine::open(&dir);
        let p = e.prefs();
        assert_eq!((p["notify"].clone(), p["shortcut"].clone()), (json!(true), Value::Null));
        assert_eq!(p["names"], json!({ "Y": " Clé " }));
        assert_eq!((p["muted"].clone(), p["dismissed"].clone()), (json!([]), json!(["speed:Y"])));
        assert_eq!(e.settings.to_value()["futur"], json!({ "a": 1 }), "clé inconnue conservée");
        // Fichier tronqué : repli sur la copie temporaire
        let dir = tmpdir();
        fs::write(dir.join("history.json"), "[{\"id\":").unwrap();
        fs::write(dir.join("history.json.tmp"), "[{\"id\":\"a\",\"type\":\"added\"}]").unwrap();
        fs::write(dir.join("settings.json"), "null").unwrap();
        let e = Engine::open(&dir);
        assert_eq!(e.history[0]["id"], "a");
        assert_eq!(e.settings.lang, "auto");
    }

    #[test]
    fn consommation_sur_batterie_retenue_toutes_les_2_minutes() {
        let mut e = Engine::open(tmpdir());
        for _ in 0..3 {
            let mut s = snap(vec![]);
            s.power = Power { on_ac: false, draw_w: Some(12.5), ..Default::default() };
            e.apply(s);
        }
        assert_eq!(e.settings.draws.len(), 1);
        assert_eq!(e.snapshot.as_ref().unwrap().power.pc_estimate_w, Some(12.5));
    }

    #[test]
    fn chargeur_a_peine_branche_n_est_pas_trop_faible() {
        let mut e = Engine::open(tmpdir());
        let mut read = |on_ac: bool, out: f64| {
            let mut s = snap(vec![]);
            s.power = if on_ac { Power { on_ac, drain_w: Some(out), ..Default::default() } } else { Power { on_ac, draw_w: Some(out), ..Default::default() } };
            e.apply(s);
            e.snapshot.as_ref().unwrap().power.drain_w
        };
        assert_eq!(read(true, 6.0), Some(6.0), "déjà branché au lancement");
        read(false, 14.0);
        assert_eq!(read(true, 14.0), None, "la batterie se vide encore un instant");
        assert_eq!(read(true, 5.0), Some(5.0), "et si cela dure, on le dit");
    }

    #[test]
    fn ejection_seulement_pour_un_disque_usb_de_l_instantane() {
        let mut e = Engine::open(tmpdir());
        let mut disk = dev("USBSTOR\\DISK\\1");
        disk.category = "storage".into();
        disk.eject = Some("USB\\VID_0781&PID_5581\\4C53".into());
        let mut mouse = dev("M");
        mouse.eject = Some("USB\\VID_046D".into());
        e.apply(snap(vec![disk, mouse]));
        assert_eq!(e.eject_target("USBSTOR\\DISK\\1").as_deref(), Ok("USB\\VID_0781&PID_5581\\4C53"));
        assert_eq!(e.eject_target("M"), Err("eject-unknown"), "une souris ne s'éjecte pas");
        assert_eq!(e.eject_target("INVENTE"), Err("eject-unknown"));
    }

    fn on_port(id: &str) -> Device {
        Device { port_type: Some("usb-a".into()), ..dev(id) }
    }

    #[test]
    fn appareil_instable_une_seule_alerte_et_un_journal_lisible() {
        let dir = tmpdir();
        let mut e = Engine::open(&dir);
        let mut t = 1_800_000_000_000;
        e.apply_at(snap(vec![on_port("M"), on_port("D")]), t);
        let (mut alerts, mut loud) = (0, 0);
        let mut shake = |e: &mut Engine, times: usize| {
            for present in std::iter::repeat_n([false, true], times).flatten() {
                t += 3_000;
                let ev = e.apply_at(snap(if present { vec![on_port("M"), on_port("D")] } else { vec![on_port("M")] }), t);
                assert_eq!(ev.len(), 1);
                loud += (ev[0]["quiet"] != true) as i32;
                alerts += e.alerts.len();
            }
            t
        };
        let mut now = shake(&mut e, 20);
        let mine: Vec<&str> = e.history.iter().filter_map(|h| h["type"].as_str()).collect();
        assert_eq!(mine, ["added", "loose", "removed", "added", "removed", "added", "removed"], "dernier état, constat, puis ce qui l'a précédé");
        assert!(e.history_rewritten);
        // Sur le disque : à jour à la minute près tant que cela dure, et à la fermeture
        let saved = |dir: &Path| Engine::open(dir).history;
        assert_eq!(saved(&dir).len(), 7);
        let before = saved(&dir)[0]["time"].clone();
        now += 3_000;
        e.apply_at(snap(vec![on_port("M")]), now);
        assert_eq!((e.history[0]["type"].clone(), saved(&dir)[0]["time"].clone()), (json!("removed"), before));
        e.close();
        assert_eq!(saved(&dir)[0]["type"], "removed");
        now += 61_000;
        e.apply_at(snap(vec![on_port("M"), on_port("D")]), now);
        assert_eq!(saved(&dir)[0]["type"], "added");
        // Masqué : jusqu'à la fin de l'épisode seulement, et jamais écrit dans les réglages
        let a = e.snapshot.as_ref().unwrap().advice[0].clone();
        assert_eq!((a.kind.as_str(), a.count), ("loose", Some(20)));
        assert!(e.shown(&a));
        assert_eq!(e.dismiss_advice(&a.key).unwrap()["dismissed"], json!([a.key]));
        assert!(!e.shown(&a) && e.settings.dismissed.is_empty());
        now += 11 * 60_000;
        e.apply_at(snap(vec![on_port("M"), on_port("D")]), now);
        assert!(e.snapshot.as_ref().unwrap().advice.is_empty() && e.shown(&a) && !e.history_rewritten);
        assert_eq!((alerts, loud), (1, 5));
        // De nouveau calme : un débranchement se note et se notifie comme avant
        let ev = e.apply_at(snap(vec![on_port("M")]), now + 60_000);
        assert!(ev[0].get("quiet").is_none() && ev[0].get("flap").is_none());
        assert_eq!(e.history.len(), 8);
        e.dismiss_advice("loose:INCONNU").unwrap();
        assert_eq!(e.prefs()["dismissed"], json!([]));
    }

    #[test]
    fn disque_ejecte_a_la_demande_sans_seconde_notification() {
        let disk = |id: &str, target: &str, letter: &str| {
            let mut d = Device { category: "storage".into(), eject: Some(target.into()), ..on_port(id) };
            d.add_info("volume", json!({ "letter": letter }));
            d
        };
        // Lecteur de cartes : deux disques, un seul appareil USB, éjectés ensemble
        let all = || vec![disk("CARTE1", "USB\\VID_05E3\\1", "E:"), disk("CARTE2", "USB\\VID_05E3\\1", "F:"), Device { name: "Bang & Co".into(), ..disk("CLE", "USB\\VID_0781\\2", "G:") }];
        let mut e = Engine::open(tmpdir());
        e.apply(snap(all()));
        let fr = crate::text::Text::new(crate::text::Lang::Fr);
        assert_eq!(fr.eject_items(&e), [("CARTE1".to_string(), "Éjecter CARTE1 (E: F:)".to_string()), ("CLE".into(), "Éjecter Bang & Co (G:)".into())]);
        assert_eq!(e.start_ejecting("CARTE1").as_deref(), Ok("USB\\VID_05E3\\1"));
        let ev = e.apply(snap(vec![all().remove(2)]));
        assert_eq!(ev.iter().map(|x| x["quiet"].clone()).collect::<Vec<_>>(), [json!(true), json!(true)]);
        assert_eq!(e.history.len(), 2, "l'activité, elle, le note");
        // Deux clés éjectées coup sur coup, avant la collecte suivante : aucune n'est annoncée « débranchée »
        let mut two = Engine::open(tmpdir());
        two.apply(snap(all()));
        two.start_ejecting("CARTE1").unwrap();
        two.start_ejecting("CLE").unwrap();
        assert!(two.apply(snap(vec![])).iter().all(|x| x["quiet"] == true));
        // Collecte en pleine éjection : le disque est parti, l'appareil USB pas encore
        two.apply(snap(all()));
        two.start_ejecting("CLE").unwrap();
        assert!(two.apply(snap(vec![all().remove(0), all().remove(1), Device { eject: None, ..all().remove(2) }])).is_empty());
        let ev = two.apply(snap(vec![all().remove(0), all().remove(1)]));
        assert_eq!((ev.len(), ev[0]["quiet"] == true), (1, true));
        // Éjection refusée (un programme s'en sert), puis clé arrachée : à signaler
        two.apply(snap(all()));
        two.start_ejecting("CLE").unwrap();
        two.ejection_refused("USB\\VID_0781\\2");
        assert!(two.apply(snap(vec![all().remove(0), all().remove(1)]))[0].get("quiet").is_none());
        // Rebranchés puis arrachés : cette fois, c'est à signaler
        assert!(e.apply(snap(all())).iter().all(|x| x.get("quiet").is_none()));
        assert!(e.apply(snap(vec![])).iter().all(|x| x.get("quiet").is_none()));
        assert!(fr.eject_items(&e).is_empty());
    }

    #[test]
    fn nouveau_clavier_retenu_d_un_lancement_a_l_autre() {
        use crate::model::Keyboard;
        let dir = tmpdir();
        let with = |ids: &[&str]| Snapshot { keyboards: ids.iter().map(|i| Keyboard { id: i.to_string(), name: "Clavier".into() }).collect(), ..snap(ids.iter().map(|i| dev(i)).collect()) };
        const MINE: &str = "USB\\VID_046D&PID_C31C\\ABC";
        const DUCK: &str = "USB\\VID_03EB&PID_2401\\123";
        let mut e = Engine::open(&dir);
        e.apply(with(&[MINE]));
        assert!(e.alerts.is_empty(), "le clavier déjà là au premier lancement est le bon");
        // Branché pendant que RustPorts était fermé : signalé au lancement suivant
        let mut e = Engine::open(&dir);
        e.apply(with(&[MINE, DUCK]));
        assert_eq!(e.alerts.iter().map(|a| a.key.clone()).collect::<Vec<_>>(), [format!("keyboard:{DUCK}")]);
        let a = e.alerts[0].clone();
        e.set_pref("advice", &json!(false)).unwrap();
        assert!(e.shown(&a), "la sécurité ne dépend pas du réglage des conseils");
        e.set_pref("keyboardAlert", &json!(false)).unwrap();
        assert!(!e.shown(&a));
        let mut e = Engine::open(&dir);
        e.apply(with(&[MINE, DUCK]));
        assert!(e.alerts.is_empty() && e.snapshot.as_ref().unwrap().advice.is_empty(), "une seule fois");
        // Liste abîmée ou modifiée à la main
        let s = Settings::from_value(json!({ "keyboards": { "A": 2, "B": "x", "C": 0, "D": 5000, "E": 1.5 } }));
        assert_eq!(s.keyboards, Some(BTreeMap::from([("A".to_string(), 2), ("D".to_string(), 100)])));
        assert_eq!(Settings::from_value(json!({ "keyboards": [1] })).keyboards, None);
    }

    #[test]
    fn wifi_et_reseau_mobile_sans_evenement() {
        let mut wifi = dev("NET:{W}");
        wifi.connection = "wifi".into();
        let mut cell = dev("NET:{C}");
        cell.connection = "cellular".into();
        let mut tether = dev("NET:{T}");
        tether.connection = "usb-tether".into();
        let ev = diff(&snap(vec![]), &snap(vec![wifi, cell, tether]));
        assert_eq!(ev.len(), 1, "seul le partage de connexion par câble est un branchement");
        assert_eq!(ev[0]["id"], "NET:{T}");
    }

    #[test]
    fn sorties_video_apprises_et_choix_de_l_utilisateur() {
        let dir = tmpdir();
        let mut e = Engine::open(&dir);
        e.learn(vec![("a1b2c3".into(), "port:HUB|1".into()), ("bad key".into(), "port:X".into()), ("ffff".into(), "nulle part".into())]);
        assert_eq!(e.settings.outputs.len(), 1);
        assert_eq!(e.prefs()["outputs"], json!({}), "appris : pas un choix de l'utilisateur");
        // Choix de l'utilisateur : jamais remplacé par ce que l'application apprend
        assert_eq!(e.set_output("a1b2c3", Some("other")).unwrap()["outputs"]["a1b2c3"], "other");
        e.learn(vec![("a1b2c3".into(), "port:HUB|2".into())]);
        assert_eq!(e.settings.outputs["a1b2c3"], ("other".to_string(), true));
        assert_eq!(e.set_output("a1b2c3", Some("ailleurs")), Err("invalid-output"));
        assert_eq!(e.set_measured("DELA1B2", Some(6.44)).map(|_| ()), Ok(()));
        assert_eq!(e.set_measured("DELA1B2", Some(1000.0)), Err("invalid-measure"));
        let e2 = Engine::open(&dir);
        assert_eq!(e2.settings.outputs["a1b2c3"], ("other".to_string(), true));
        assert_eq!(e2.settings.measured["DELA1B2"].0, 6.4);
        let mut e3 = Engine::open(&dir);
        e3.set_output("a1b2c3", None).unwrap();
        assert!(e3.settings.outputs.is_empty());
    }
}
