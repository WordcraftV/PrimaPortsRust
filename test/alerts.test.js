// Ce qui demande plusieurs relevés : chargeur trop faible, déconnexions à répétition, nouveau clavier, usure de la batterie.
// Mêmes situations que dans la version Rust (crates/core/src/alerts.rs).
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { Watch, Drain, Contacts, strangers, wear, KNOWN_MAX } = require('../app/alerts');

const MINUTE = 60e3, T = 1.8e12;
const power = (drainW, remainingWh, more = {}) => ({ onAC: true, hasBattery: true, drainW, capacityWh: 50, remainingWh, ...more });

test('santé de la batterie', () => {
  const b = (full, design, more) => ({ full, design, cycles: 0, ...more });
  assert.deepEqual(wear([b(43500, 50000, { cycles: 312 })]), { healthPercent: 87, cycles: 312 });
  assert.deepEqual(wear([b(51200, 50000)]), { healthPercent: 100 }, 'neuve : un peu au-dessus de la capacité annoncée');
  for (const [full, design] of [[50000, 0], [0, 50000], [50000, 5000], [400, 50000], [0, 0], [0xFFFFFFFF, 50000], [50000, 0xFFFFFFFF]]) assert.deepEqual(wear([b(full, design)]), {}, `${full} / ${design}`);
  for (const bad of [undefined, null, [], [null], 'x', [{}]]) assert.deepEqual(wear(bad), {});
  assert.deepEqual(wear([b(0, 0, { cycles: 65535 })]), {});
  // Deux batteries : l'usure se calcule sur leurs capacités réunies ; celle qui ne dit pas la sienne ne compte pas
  assert.deepEqual(wear([b(20000, 24000, { cycles: 120 }), b(28000, 48000, { cycles: 480 }), b(20000, 0)]), { healthPercent: 67, cycles: 480 });
  // Onduleur : seulement s'il n'y a pas d'autre batterie
  const ups = b(80, 100, { backup: true });
  assert.deepEqual(wear([ups, b(45000, 50000)]), { healthPercent: 90 });
  assert.deepEqual(wear([ups]), { healthPercent: 80 });
});

test('chargeur trop faible après plusieurs minutes', () => {
  const d = new Drain();
  assert.equal(d.step(power(6, 40), T), false);
  assert.equal(d.step(power(6, 39.6), T + 3 * MINUTE), false);
  assert.equal(d.step(power(6, 39), T + 4 * MINUTE), false, 'assez perdu, mais trop tôt');
  assert.equal(d.step(power(6, 38.9), T + 6 * MINUTE), true);
  // Un relevé sans décharge ne l'efface pas, deux si
  assert.equal(d.step(power(null, 38.9), T + 7 * MINUTE), true);
  assert.equal(d.step(power(5, 38.8), T + 8 * MINUTE), true);
  assert.equal(d.step(power(null, 38.8), T + 9 * MINUTE), true);
  assert.equal(d.step(power(null, 38.8), T + 10 * MINUTE), false);
});

test('chargeur suffisant malgré les apparences', () => {
  let d = new Drain();
  for (let i = 0; i < 20; i++) assert.equal(d.step(power(1.5, 40 - 0.01 * i), T + i * 30e3), false, 'perte trop petite');
  d = new Drain();
  for (let i = 0; i < 20; i++) assert.equal(d.step(power(20, 40 - i, { onAC: false }), T + i * MINUTE), false, 'sur batterie');
  d = new Drain();
  for (let i = 0; i < 20; i++) assert.equal(d.step(power(0.4, 40 - 0.1 * i), T + i * MINUTE), false, 'autodécharge');
  // Le PC a dormi entre deux relevés : ce qu'il a perdu en veille, débranché, ne compte pas
  d = new Drain();
  d.step(power(6, 40), T); d.step(power(6, 39.9), T + MINUTE);
  assert.equal(d.step(power(6, 20), T + 480 * MINUTE), false);
  assert.equal(d.step(power(6, 19.9), T + 481 * MINUTE), false);
});

const A1 = { type: 'usb-a', usb3: true, n: 1 };
const event = (type, id, port, more) => ({ type, id, name: id, nameKey: null, category: 'usb', connection: 'usb', port, ...more });
// Débranché puis rebranché `back` ms plus tard
function blip(c, ids, port, at, back, more) {
  const fresh = c.step(ids.map(i => event('removed', i, port, more)), at);
  const e = ids.map(i => event('added', i, port, more));
  return { fresh: fresh.concat(c.step(e, at + back)), e };
}

test('déconnexions à répétition, puis le calme', () => {
  const c = new Contacts(), snap = { devices: [] };
  assert.deepEqual(blip(c, ['M'], A1, T, 2000).fresh, []);
  let r = blip(c, ['M'], A1, T + MINUTE, 2000);
  assert.deepEqual([r.fresh, r.e[0].quiet], [[], undefined], 'deux fois : encore rien');
  r = blip(c, ['M'], A1, T + 2 * MINUTE, 2000);
  assert.deepEqual([r.fresh, r.e[0].quiet, r.e[0].flap], [['M'], true, T + 2 * MINUTE + 2000]);
  r = blip(c, ['M'], A1, T + 3 * MINUTE, 2000);
  assert.deepEqual([r.fresh, r.e[0].flap], [[], T + 2 * MINUTE + 2000], 'une seule alerte par épisode');
  const { advice } = c.advice(snap)[0];
  assert.deepEqual([advice.kind, advice.cause, advice.count, advice.others, advice.device.name], ['loose', 'cable', 4, undefined, 'M']);
  c.step([], T + 14 * MINUTE);
  assert.equal(c.advice(snap).length + c.map.size, 0, 'dix minutes sans déconnexion : terminé');
  for (let i = 0; i < 3; i++) blip(c, ['M'], A1, T + (20 + i) * MINUTE, 2000);
  assert.equal(c.advice(snap).length, 1);
  c.step([], T - 600 * MINUTE);
  assert.equal(c.advice(snap).length, 0, 'horloge du PC reculée : l’épisode s’arrête');
});

test('débranchements voulus : jamais pris pour un faux contact', () => {
  let c = new Contacts();
  for (let i = 0; i < 6; i++) assert.deepEqual(blip(c, ['CLE'], A1, T + i * MINUTE, 45e3).fresh, [], 'remis tranquillement');
  c = new Contacts();
  for (let i = 0; i < 6; i++) {
    c.step([event('removed', 'CLE', { ...A1, n: i })], T + i * 20e3);
    assert.deepEqual(c.step([event('added', 'CLE', { ...A1, n: i + 1 })], T + i * 20e3 + 5e3), [], 'essayé sur plusieurs prises');
  }
  c = new Contacts();
  for (let i = 0; i < 6; i++) {
    c.step([event('removed', 'CLE', A1, { quiet: true })], T + i * MINUTE);
    assert.deepEqual(c.step([event('added', 'CLE', A1)], T + i * MINUTE + 5e3), [], 'éjecté par l’utilisateur à chaque fois');
  }
  c = new Contacts();
  for (let i = 0; i < 4; i++) assert.deepEqual(blip(c, ['M'], A1, T + i * 15 * MINUTE, 2000).fresh, [], 'étalées sur une heure');
});

test('un hub qui se déconnecte ne donne qu’un conseil', () => {
  const snap = { devices: [] };
  let c = new Contacts();
  for (let i = 0; i < 3; i++) blip(c, ['CLAVIER', 'SOURIS', 'CLE'], A1, T + i * MINUTE, 3000);
  let list = c.advice(snap);
  assert.deepEqual([list.length, list[0].advice.others, list[0].ids.length], [1, 2, 3]);
  // Deux casques Bluetooth : chacun le sien, et la cause n'est pas un câble
  c = new Contacts();
  for (let i = 0; i < 3; i++) blip(c, ['B1', 'B2'], { type: 'bluetooth' }, T + i * MINUTE, 5000, { connection: 'bluetooth-le' });
  assert.deepEqual(c.advice(snap).map(x => x.advice.cause), ['radio', 'radio']);
  c = new Contacts();
  for (let i = 0; i < 3; i++) blip(c, ['POWER:AC'], { type: 'power' }, T + i * MINUTE, 5000, { category: 'power', connection: 'ac' });
  assert.equal(c.advice(snap)[0].advice.cause, 'charger');
  // Station d'accueil : c'est elle qui parle
  c = new Contacts();
  const C1 = { type: 'usb-c', usb3: true, n: null };
  for (let i = 0; i < 3; i++) for (const type of ['removed', 'added']) {
    c.step([event(type, 'CLAVIER', C1, { dock: 'DOCK:1' }), event(type, 'DOCK:1', C1, { category: 'dock' })], T + i * MINUTE + (type === 'added' ? 5000 : 0));
  }
  list = c.advice(snap);
  assert.deepEqual([list.length, list[0].advice.deviceId, list[0].advice.others], [1, 'DOCK:1', 1]);
});

const kb = id => ({ id, name: 'Clavier' });
test('nouveau clavier signalé une seule fois', () => {
  const A2 = 'USB\\VID_046D&PID_C52B\\6&1A2B3C&0&2', A3 = 'USB\\VID_046D&PID_C52B\\6&1A2B3C&0&3', DUCK = 'USB\\VID_03EB&PID_2401\\123456';
  let known = null;
  const see = (present, before = []) => { const r = strangers(present.map(kb), known, before.map(kb)); if (r.known) known = r.known; return [r.fresh.map(k => k.id), !!r.known]; };
  assert.deepEqual(see([A2]), [[], true], 'premier passage : les claviers déjà là sont ceux de l’utilisateur');
  assert.deepEqual(see([A2], [A2]), [[], false]);
  assert.deepEqual(see([A3]), [[], false], 'le même, sur une autre prise');
  assert.deepEqual(see([A2, DUCK], [A2]), [[DUCK], true]);
  assert.deepEqual(see([A2, DUCK]), [[], false], 'connu, même après un redémarrage');
  assert.deepEqual(see([A2, A3], [A2]), [[A3], true], 'clé piégée qui copie le modèle d’un clavier encore branché');
  assert.equal(see(['USB\\VID_03EB&PID_2401\\999'])[0].length, 1, 'même modèle, autre numéro de série');
  known = null; see([]);
  assert.equal(see([DUCK])[0].length, 1, 'aucun clavier au premier passage : le premier branché ensuite est nouveau');
  known = Object.fromEntries(Array.from({ length: KNOWN_MAX }, (_, i) => ['K' + i, 1])); see([DUCK]);
  assert.equal(Object.keys(known).length, KNOWN_MAX, 'la liste reste bornée');
});

test('conseils en tête, alertes une seule fois', () => {
  const w = new Watch(), ID = 'USB\\VID_03EB&PID_2401\\1';
  const snap = more => ({ devices: [{ id: ID, name: 'Souris gravée', category: 'mouse', connection: 'usb', portRef: 'a1' }], keyboards: [kb(ID)], advice: [{ kind: 'speed' }], power: power(null, 40), ...more });
  let s = snap();
  const r = w.step(s, [], {}, T);
  assert.deepEqual([r.alerts.map(a => a.kind), Object.keys(r.known)], [['keyboard'], [ID]]);
  assert.deepEqual(s.advice.map(a => a.kind), ['keyboard', 'speed'], 'le plus important d’abord');
  assert.deepEqual([s.advice[0].portRef, s.advice[0].device.name], ['a1', 'Souris gravée']);
  s = snap();
  assert.deepEqual(w.step(s, [], r.known, T + MINUTE), { alerts: [], known: null });
  assert.equal(s.advice.length, 2, 'le conseil reste tant que l’appareil est là');
  s = snap({ keyboards: [] });
  w.step(s, [], r.known, T + 2 * MINUTE);
  assert.equal(s.advice.length, 1, 'débranché : plus rien à dire');
  assert.deepEqual(w.step({ devices: [], keyboards: 'abîmé' }, [], {}, T + 3 * MINUTE).alerts, []);
});
