// PrimaPorts — ce qu'un seul relevé ne montre pas : il faut en comparer plusieurs dans le temps.
// - chargeur trop faible : la batterie se vide alors que le PC est branché ;
// - déconnexions à répétition : faux contact, câble abîmé, pile faible ;
// - nouveau clavier : un appareil jamais vu, qui peut taper à la place de l'utilisateur (clé USB piégée).
// Rien ici n'appelle Windows ni ne lit l'heure : tout est testé. Mêmes règles dans la version Rust (crates/core/src/alerts.rs).
'use strict';

const MINUTE = 60e3;
// Moins de `span` ms écoulées. Jamais vrai pour une date à venir : l'horloge du PC a pu être reculée.
const within = (at, now, span) => now - at >= 0 && now - at <= span;

// Modèle d'un appareil sans numéro de série. Windows lui fabrique alors un identifiant qui dépend de la prise
// (« USB\\VID_046D&PID_C52B\\6&1A2B3C&0&2 » : un « & » en deuxième position), qui change donc avec elle.
function unserializedModel(id) {
  const i = String(id).lastIndexOf('\\');
  const model = String(id).slice(0, i).toUpperCase();
  return i > 0 && id[i + 2] === '&' && /^(USB|USBSTOR|DISPLAY)\\/.test(model) ? model : null;
}

// ------------------------------------------------------------------ usure de la batterie
const UNKNOWN = 0xFFFFFFFF;
/**
 * Santé et cycles, toutes batteries réunies (certains portables en ont deux ; un onduleur ne compte pas s'il y en a une autre).
 * Neuve, une batterie dépasse souvent un peu sa capacité annoncée. Au-delà, ou presque à zéro : le fabricant a mal rempli
 * ces valeurs, mieux vaut ne rien dire. Beaucoup de portables ne comptent pas les cycles et répondent zéro.
 * @param {{full: number, design: number, cycles: number, backup?: boolean}[]} list valeurs brutes de Windows
 */
function wear(list) {
  let all = (Array.isArray(list) ? list : []).filter(b => b && typeof b === 'object');
  if (all.some(b => !b.backup)) all = all.filter(b => !b.backup);
  const known = all.filter(b => b.full >= 0 && b.full < UNKNOWN && b.design > 0 && b.design < UNKNOWN);
  const sum = k => known.reduce((n, b) => n + b[k], 0);
  const p = known.length ? Math.round(100 * sum('full') / sum('design')) : 0;
  const cycles = Math.max(0, ...all.map(b => b.cycles).filter(n => n >= 1 && n <= 9999));
  return { ...(p >= 5 && p <= 130 ? { healthPercent: Math.min(100, p) } : {}), ...(cycles ? { cycles } : {}) };
}

// ------------------------------------------------------------------ chargeur trop faible
// Une pointe de consommation, ou les secondes qui suivent le branchement, ne comptent pas : il faut plusieurs relevés,
// plusieurs minutes, et que la batterie ait vraiment perdu de l'énergie.
const DRAIN_W = 1, DRAIN_MS = 5 * MINUTE, DRAIN_READINGS = 3, DRAIN_SHARE = 0.01;
const DRAIN_GAP_MS = 12 * MINUTE;   // plus aucun relevé depuis ce temps : le PC a dormi, on repart de zéro

class Drain {
  constructor() { this.#reset(); }
  #reset(last = 0) { Object.assign(this, { since: 0, last, fromWh: null, readings: 0, misses: 0, raised: false, watts: 0 }); }

  /** Relevé suivant. Vrai tant que la batterie se vide pour de bon alors que le PC est branché. */
  step(p, now) {
    if (!p.onAC || !within(this.last, now, DRAIN_GAP_MS)) this.#reset();
    this.last = now;
    if (!(p.onAC && p.drainW >= DRAIN_W)) {
      // Un relevé isolé sans décharge ne prouve pas que le chargeur suffit
      if (++this.misses > 1) this.#reset(now);
      return this.raised;
    }
    this.misses = 0;
    this.watts = p.drainW;
    if (this.readings === 0) { this.since = now; this.fromWh = p.remainingWh ?? null; }
    this.readings++;
    const lost = this.fromWh != null && p.remainingWh != null ? this.fromWh - p.remainingWh : 0;
    const enough = p.capacityWh != null ? p.capacityWh * DRAIN_SHARE : 0.5;
    if (this.readings >= DRAIN_READINGS && now - this.since >= DRAIN_MS && lost >= enough) this.raised = true;
    return this.raised;
  }
}

// ------------------------------------------------------------------ déconnexions à répétition
const BACK_MS = 30e3;               // revenu aussi vite, sur la même prise : ce n'est sans doute pas un débranchement voulu
const LOOSE_COUNT = 3, LOOSE_MS = 10 * MINUTE;
const samePort = (a, b) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
const byId = (a, b) => a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0;

// Prise d'un appareil instable, pour réunir ceux qui se déconnectent ensemble (hub, station d'accueil)
function place(id, e) {
  if (e.category === 'dock') return id;
  if (typeof e.dock === 'string') return e.dock;
  return ['usb-a', 'usb-c'].includes(e.port?.type) ? JSON.stringify(e.port) : id;
}
// De quoi nommer un appareil sans l'instantané : mêmes champs qu'un événement du journal
const about = e => ({ name: e.name, nameKey: e.nameKey ?? null, category: e.category, connection: e.connection, ...(e.alias ? { alias: e.alias } : {}) });

class Contacts {
  constructor() { this.map = new Map(); }   // id → { gone: { at, port }, blips: [ms], since, event }

  /**
   * Branchements et débranchements d'une collecte. Ceux d'un appareil instable sont marqués : `quiet` (pas de notification)
   * et `flap` (début de l'épisode : le journal ne garde que le dernier). Renvoie les appareils devenus instables à l'instant.
   */
  step(events, now) {
    for (const e of events) {
      if (!this.map.has(e.id)) this.map.set(e.id, { gone: null, blips: [], since: null, event: e });
      const c = this.map.get(e.id);
      // Départ déjà « quiet » : éjecté par l'utilisateur, ce n'est pas un faux contact
      if (e.type === 'removed') c.gone = e.quiet ? null : { at: now, port: e.port };
      else {
        if (c.gone && within(c.gone.at, now, BACK_MS) && samePort(c.gone.port, e.port)) c.blips.push(now);
        c.gone = null;
      }
      c.event = { ...e };
    }
    const fresh = [];
    for (const [id, c] of this.map) {
      c.blips = c.blips.filter(t => within(t, now, LOOSE_MS));
      if (!c.blips.length) c.since = null;   // dix minutes de calme : c'est fini
      else if (c.since == null && c.blips.length >= LOOSE_COUNT) { c.since = now; fresh.push(id); }
    }
    for (const e of events) {
      const since = this.map.get(e.id)?.since;
      if (since != null) { e.quiet = true; e.flap = since; }
    }
    for (const [id, c] of this.map) if (!c.blips.length && !(c.gone && within(c.gone.at, now, BACK_MS))) this.map.delete(id);
    return fresh;
  }

  /** Un conseil par prise, avec les appareils concernés. La station d'accueil parle pour tout ce qu'elle porte. */
  advice(snap) {
    const groups = new Map();
    for (const [id, c] of [...this.map].filter(([, c]) => c.since != null).sort(byId)) {
      const k = place(id, c.event);
      groups.set(k, [...(groups.get(k) || []), [id, c]]);
    }
    return [...groups.values()].map(list => {
      const [id, c] = list.find(([, x]) => x.event.category === 'dock') || list[0], e = c.event;
      return {
        ids: list.map(([x]) => x),
        advice: {
          key: 'loose:' + id, kind: 'loose', deviceId: id, portRef: (snap.devices || []).find(d => d.id === id)?.portRef || null,
          cause: e.category === 'power' ? 'charger' : String(e.connection).startsWith('bluetooth') ? 'radio' : 'cable',
          count: Math.max(...list.map(([, x]) => x.blips.length)), ...(list.length > 1 ? { others: list.length - 1 } : {}), device: about(e),
        },
      };
    }).sort((a, b) => byId([a.advice.key], [b.advice.key]));   // ordre fixe : la liste ne bouge pas sous les yeux
  }
}

// ------------------------------------------------------------------ nouveau clavier
const KNOWN_MAX = 500;
/**
 * Claviers jamais vus sur ce PC. `known` : ceux déjà vus → combien à la fois (null : premier passage, ceux qui sont là sont
 * ceux de l'utilisateur). Un appareil sans numéro de série est retenu par son modèle : le changer de prise n'en fait pas un
 * inconnu, mais un second du même modèle, si. `before` : claviers de la collecte précédente.
 * @returns {{ fresh: object[], known: object | null }} `known` : nouvelle liste à retenir, null si rien n'a changé
 */
function strangers(present, known, before) {
  const next = new Map(Object.entries(known || {})), models = new Map(), fresh = [];
  for (const k of present) {
    const key = unserializedModel(k.id) || String(k.id).toUpperCase();
    models.set(key, [...(models.get(key) || []), k]);
  }
  let changed = !known;
  for (const [key, list] of [...models].sort(byId)) {
    const seen = next.get(key) || 0;
    if (list.length <= seen) continue;
    changed = true;
    if (next.size >= KNOWN_MAX && !next.has(key)) next.delete(next.keys().next().value);
    next.set(key, list.length);
    if (!known) continue;
    // Le nouveau venu d'abord, pas celui qui était déjà branché
    const was = k => before.some(b => b.id === k.id) ? 1 : 0;
    fresh.push(...list.slice().sort((a, b) => was(a) - was(b)).slice(0, list.length - seen));
  }
  return { fresh, known: changed ? Object.fromEntries(next) : null };
}

function keyboardAdvice(k, snap) {
  const d = (snap.devices || []).find(x => x.id === k.id);
  return {
    key: 'keyboard:' + k.id, kind: 'keyboard', deviceId: k.id, portRef: d?.portRef || null,
    device: d ? { name: d.name, nameKey: d.nameKey ?? null, category: d.category, connection: d.connection } : { name: k.name, nameKey: null, category: 'keyboard', connection: 'usb' },
  };
}

// ------------------------------------------------------------------ ensemble
class Watch {
  constructor() { this.drain = new Drain(); this.drained = false; this.contacts = new Contacts(); this.keyboards = []; this.strangers = []; }

  /**
   * Collecte suivante : ajoute à l'instantané les conseils en cours, en tête, et marque les événements à taire.
   * @returns {{ alerts: object[], known: object | null }} conseils apparus à l'instant (à notifier une fois), et liste des
   *   claviers connus à retenir si elle a changé
   */
  step(snap, events, known, now) {
    const all = [], alerts = [];
    const present = (Array.isArray(snap.keyboards) ? snap.keyboards : []).filter(k => k && typeof k.id === 'string' && k.id);
    const seen = strangers(present, known, this.keyboards);
    this.keyboards = present;
    this.strangers = this.strangers.filter(k => present.some(p => p.id === k.id));
    for (const k of seen.fresh) {
      alerts.push(keyboardAdvice(k, snap));
      if (!this.strangers.some(x => x.id === k.id)) this.strangers.push(k);
    }
    all.push(...this.strangers.map(k => keyboardAdvice(k, snap)));

    const unstable = this.contacts.step(events, now);
    for (const { advice, ids } of this.contacts.advice(snap)) {
      // Tous nouveaux : un appareil de plus derrière un hub déjà signalé ne redonne pas l'alerte
      if (ids.every(id => unstable.includes(id))) alerts.push(advice);
      all.push(advice);
    }

    const was = this.drained;
    this.drained = this.drain.step(snap.power || {}, now);
    if (this.drained) {
      const a = { key: 'charger:weak', kind: 'charger', deviceId: 'POWER:AC', portRef: null, watts: this.drain.watts };
      if (!was) alerts.push(a);
      all.push(a);
    }
    snap.advice = [...all, ...(snap.advice || [])];
    return { alerts, known: seen.known };
  }
}

module.exports = { Watch, Drain, Contacts, strangers, wear, unserializedModel, KNOWN_MAX };
