'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { enrich } = require('../app/ports');

const port = (id, type, link = null, deviceId = null) => ({ id, type, usb3: true, n: null, deviceId, link });
const hub = (vid, extra = {}) => ({ vid, pid: '0001', hub: true, billboard: false, name: 'USB Hub', vendor: null, selfPowered: true, milliamps: 0, ...extra });
const display = (id, vendor, connection = 'dp') => ({
  id, category: 'display', name: 'Écran ' + vendor, connection, vendor, portType: connection, portRef: null,
  info: [['model', vendor + '1234'], ['note', 'usbc-dp']],
});
const usbDev = (id, portRef, extra = {}) => ({ id, category: 'usb', name: id, connection: 'usb', portType: 'usb-c', portRef, watts: 0.5, info: [], ...extra });
const snap = (ports, devices) => ({ ports, devices, power: { usbW: 99 } });

test('écran Dell sur USB‑C : relié à la prise où est branché son hub Dell', () => {
  const s = enrich(snap(
    [port('a1', 'usb-a'), port('c1', 'usb-c'), port('c2', 'usb-c', hub('413C'))],
    [display('DISPLAY\\DELA1B2\\1', 'DEL')],
  ));
  const d = s.devices[0];
  assert.equal(d.portRef, 'c2');
  assert.equal(d.portType, 'usb-c');
  assert.equal(s.ports[2].deviceId, d.id);
  assert.equal(s.ports[2].display, d.id);
  assert.ok(d.info.some(([k, v]) => k === 'note' && v === 'usbc-dp-alt'));
  assert.ok(!d.info.some(([, v]) => v === 'usbc-dp'), "l'ancienne remarque « USB‑C ou DisplayPort » disparaît");
  assert.ok(d.info.some(([k]) => k === 'supply'));
});

test('appareil « Billboard » (mode alternatif DisplayPort) : relié même sans hub ni fabricant connu', () => {
  const s = enrich(snap(
    [port('c1', 'usb-c', { vid: '2109', pid: '8888', hub: false, billboard: true, name: 'USB Billboard Device', selfPowered: true, milliamps: 0 })],
    [display('D1', 'XYZ')],
  ));
  assert.equal(s.devices[0].portRef, 'c1');
});

test('un seul écran et un seul hub sur USB‑C : relié comme « très probable »', () => {
  const s = enrich(snap([port('c1', 'usb-c', hub('05E3'))], [display('D1', 'XYZ')]));
  assert.equal(s.devices[0].portRef, 'c1');
  assert.ok(s.devices[0].info.some(([, v]) => v === 'usbc-dp-probable'));
});

test("deux écrans pour un seul hub anonyme : pas de devinette, l'écran reste en DisplayPort", () => {
  const s = enrich(snap([port('c1', 'usb-c', hub('05E3'))], [display('D1', 'XYZ'), display('D2', 'ABC')]));
  assert.equal(s.devices[0].portRef, null);
  assert.equal(s.devices[1].portRef, null);
  assert.equal(s.ports[0].display, undefined);
});

test('prise USB‑C occupée par une clé USB : jamais confondue avec un écran', () => {
  const key = usbDev('USB\\KEY', 'c1');
  const s = enrich(snap([port('c1', 'usb-c', { vid: '0781', pid: '5581', hub: false, billboard: false, name: 'Ultra', selfPowered: false, milliamps: 224 }, key.id)], [display('D1', 'XYZ'), key]));
  assert.equal(s.devices[0].portRef, null);
  assert.equal(s.ports[0].deviceId, key.id);
});

test("appareils derrière le hub de l'écran : rattachés à la prise, sans compter dans la consommation du PC", () => {
  const webcam = usbDev('USB\\CAM', 'c1', { watts: 2.5, poweredByHub: true, info: [['via', 'Dell hub']] });
  const s = enrich(snap([port('c1', 'usb-c', hub('413C'), webcam.id)], [display('D1', 'DEL'), webcam]));
  assert.equal(s.ports[0].deviceId, 'D1', "l'écran devient l'appareil principal de la prise");
  assert.equal(webcam.portRef, 'c1');
  assert.equal(s.ports[0].watts, null);
  assert.equal(s.power.usbW, 0);
});

test('puissance par prise : appareils directs et hub alimenté par le PC', () => {
  const mouse = usbDev('USB\\MOUSE', 'a1', { portType: 'usb-a', watts: 0.1 });
  const disk = usbDev('USB\\DISK', 'c1', { watts: 4.5, info: [['via', 'Hub']] });
  const s = enrich(snap(
    [port('a1', 'usb-a', null, mouse.id), port('c1', 'usb-c', hub('05E3', { selfPowered: false, milliamps: 100 }), disk.id), port('a2', 'usb-a')],
    [mouse, disk],
  ));
  assert.equal(s.ports[0].watts, 0.1);
  assert.equal(s.ports[1].watts, 5);          // 4,5 W du disque + 0,5 W du hub
  assert.equal(s.ports[2].watts, null);
  assert.equal(s.power.usbW, 5.1);
  assert.equal(s.devices.length, 2, 'aucun écran ajouté ni relié');
});

test('USB4 / Thunderbolt : relié à la prise USB‑C occupée', () => {
  const s = enrich(snap([port('a1', 'usb-a'), port('c1', 'usb-c', hub('8087'))], [display('D1', 'XYZ', 'dp-usb4')]));
  assert.equal(s.devices[0].portRef, 'c1');
  assert.ok(s.devices[0].info.some(([, v]) => v === 'usbc-usb4'));
});

test("DisplayLink : l'écran est rattaché à la prise de l'adaptateur USB", () => {
  const adapter = usbDev('USB\\DL', 'a1', { portType: 'usb-a', name: 'Dell D3100', info: [['usbId', 'VID 17E9 · PID 436E']] });
  const s = enrich(snap([port('a1', 'usb-a', null, adapter.id)], [display('D1', 'XYZ', 'usb-display'), adapter]));
  assert.equal(s.devices[0].portRef, 'a1');
  assert.equal(s.ports[0].deviceId, adapter.id);
});

// ---------------------------------------------------------------- conseils
const { computeAdvice } = require('../app/ports');

test('conseil vitesse : appareil USB 3 sur une prise USB 2, une prise USB 3 libre est proposée', () => {
  const ssd = usbDev('USB\\SSD', 'a2', { portType: 'usb-a', speedMbps: 480, capableMbps: 5000 });
  const s = enrich(snap([{ ...port('a2', 'usb-a', null, ssd.id), usb3: false }, port('a3', 'usb-a'), port('c1', 'usb-c')], [ssd]));
  const [a] = s.advice;
  assert.equal(a.kind, 'speed');
  assert.equal(a.cause, 'usb2-port');
  assert.equal(a.better, 'a3', 'même forme de prise de préférence');
  assert.equal(a.key, 'speed:USB\\SSD');
});

test('conseil vitesse : hub ou câble en cause, et rien quand tout va bien', () => {
  const viaHubDev = usbDev('USB\\A', 'a1', { portType: 'usb-a', speedMbps: 480, capableMbps: 5000, info: [['via', 'Hub USB 2']] });
  const direct = usbDev('USB\\B', 'c1', { speedMbps: 480, capableMbps: 10000 });
  const fine = usbDev('USB\\C', 'c2', { speedMbps: 5000, capableMbps: 5000 });
  const s = enrich(snap([port('a1', 'usb-a', null, viaHubDev.id), port('c1', 'usb-c', null, direct.id), port('c2', 'usb-c', null, fine.id)], [viaHubDev, direct, fine]));
  assert.deepEqual(s.advice.map(a => [a.deviceId, a.cause, a.better]), [['USB\\A', 'hub', null], ['USB\\B', 'cable', null]]);
});

test('conseil vitesse : 10 Gbit/s possible, 5 Gbit/s obtenus ; une prise USB‑C libre est proposée', () => {
  const ssd = usbDev('USB\\SSD', 'a1', { portType: 'usb-a', speedMbps: 5000, capableMbps: 10000 });
  const s = enrich(snap([port('a1', 'usb-a', null, ssd.id), port('a2', 'usb-a'), port('c1', 'usb-c')], [ssd]));
  assert.equal(s.advice[0].cause, 'gen1');
  assert.equal(s.advice[0].better, 'c1');
});

test('conseil puissance : hub non alimenté qui dépasse ce que garantit la prise', () => {
  const d1 = usbDev('USB\\D1', 'a1', { portType: 'usb-a', watts: 4.5, info: [['via', 'Hub']] });
  const d2 = usbDev('USB\\D2', 'a1', { portType: 'usb-a', watts: 4.5, info: [['via', 'Hub']] });
  const mouse = usbDev('USB\\M', 'c1', { watts: 0.1 });
  const s = enrich(snap([
    port('a1', 'usb-a', hub('05E3', { selfPowered: false, milliamps: 100 }), d1.id),
    port('c1', 'usb-c', null, mouse.id),
  ], [d1, d2, mouse]));
  assert.deepEqual(s.advice.map(a => [a.kind, a.portRef, a.watts, a.budgetW]), [['power', 'a1', 9.5, 4.5]]);
});

test('aucun conseil sur un instantané sans prise ni appareil', () => {
  const s = { ports: [], devices: [] };
  computeAdvice(s);
  assert.deepEqual(s.advice, []);
});

// ------------------------------------------------------------------ stations d'accueil
const behind = (d, portRef) => ({ ...d, portRef, portType: 'usb-c', poweredByHub: true, info: [...(d.info || []), ['via', 'USB Hub']] });
const nic = (id, portRef) => behind({ id, category: 'network', name: 'Realtek USB GbE Family Controller', connection: 'ethernet-usb', vendor: 'Realtek' }, portRef);
const docksOf = s => s.devices.filter(d => d.category === 'dock');
const hasNote = (d, v) => d.info.some(([k, x]) => k === 'note' && x === v);

test("station USB‑C : deux écrans, Ethernet et clavier rattachés à la station", () => {
  const s = enrich(snap(
    [port('a1', 'usb-a'), port('c1', 'usb-c', hub('2109', { billboard: true }), 'KB')],
    [display('D1', 'DEL'), display('D2', 'SAM'), nic('NET', 'c1'), behind(usbDev('KB', 'c1'), 'c1')],
  ));
  const [dock, ...more] = docksOf(s);
  assert.equal(more.length, 0);
  assert.equal(dock.id, 'DOCK:2109:0001');
  assert.equal(dock.nameKey, 'dock');
  assert.equal(dock.vendor, 'Realtek', 'fabricant du hub inconnu : celui de la carte réseau');
  assert.equal(s.ports[1].deviceId, dock.id, "la station est l'appareil principal de sa prise");
  for (const id of ['NET', 'KB']) {
    const d = s.devices.find(x => x.id === id);
    assert.equal(d.dock, dock.id, `${id} rattaché à la station`);
    assert.equal(d.portRef, 'c1');
  }
  // Rien ne dit si les écrans sont sur la station ou sur une autre sortie du PC : ils ne lui sont pas attribués
  for (const id of ['D1', 'D2']) {
    const d = s.devices.find(x => x.id === id);
    assert.equal(d.dock, undefined);
    assert.equal(d.portRef, null);
    assert.ok(hasNote(d, 'usbc-or-dock') && !hasNote(d, 'usbc-dp'));
  }
  assert.equal(s.ports[1].watts, null, 'la station alimente ses appareils');
  assert.equal(s.power.usbW, 0);
});

test('station Lenovo nommée par son hub, même avec un écran Lenovo', () => {
  const s = enrich(snap([port('c1', 'usb-c', hub('17EF', { billboard: true, name: 'ThinkPad USB-C Dock Gen2 USB Hub', vendor: 'Lenovo' }))], [display('D', 'LEN')]));
  const [dock] = docksOf(s);
  assert.equal(dock.name, 'ThinkPad USB-C Dock Gen2');
  assert.equal(dock.nameKey, undefined);
  assert.equal(dock.vendor, 'Lenovo');
  assert.equal(s.devices.find(d => d.id === 'D').dock, dock.id);
});

test("hub d'un écran : pas une station, ses appareils sont branchés sur l'écran", () => {
  const s = enrich(snap(
    [port('c1', 'usb-c', hub('413C', { billboard: true }), 'M')],
    [display('D', 'DEL'), nic('NET', 'c1'), behind(usbDev('M', 'c1'), 'c1')],
  ));
  assert.equal(docksOf(s).length, 0);
  assert.equal(s.devices.find(d => d.id === 'M').dock, 'D');
  assert.equal(s.devices.find(d => d.id === 'NET').dock, 'D');
  assert.equal(s.ports[0].deviceId, 'D');
});

test('simple hub, adaptateur multiport, station DisplayLink', () => {
  let s = enrich(snap([port('c1', 'usb-c', hub('05E3'), 'KB')], [behind(usbDev('KB', 'c1'), 'c1')]));
  assert.equal(docksOf(s).length, 0);
  assert.equal(s.devices[0].dock, undefined);
  s = enrich(snap([port('c1', 'usb-c', hub('2109', { selfPowered: false, milliamps: 100 }))], [nic('NET', 'c1')]));
  assert.equal(docksOf(s)[0].nameKey, 'adapter');
  const screen = { ...display('U', 'DEL', 'usb-display') };
  s = enrich(snap([port('a1', 'usb-a', hub('17EF'))], [behind(usbDev('DL', 'a1', { watts: 0, info: [['usbId', 'VID 17E9 · PID 4301']] }), 'a1'), screen]));
  const [dock] = docksOf(s);
  assert.equal(dock.nameKey, 'dockUsb');
  assert.equal(s.devices.find(d => d.id === 'U').dock, dock.id);
  assert.equal(s.devices.find(d => d.id === 'U').portRef, 'a1');
});

test('station Thunderbolt 3 : écran par Thunderbolt rattaché, conseil « la station le limite »', () => {
  const tb = { id: 'DOCK:PCI\\VEN_1B21', category: 'dock', name: '', nameKey: 'dockTb', connection: 'thunderbolt', portType: 'thunderbolt', portRef: null, info: [] };
  const disk = { id: 'SSD', category: 'storage', name: 'SSD', connection: 'usb', dock: tb.id, speedMbps: 480, capableMbps: 5000, info: [] };
  const s = enrich(snap([port('c1', 'usb-c')], [tb, display('D', 'DEL', 'dp-usb4'), display('E', 'SAM'), disk]));
  const d = s.devices.find(x => x.id === 'D');
  assert.equal(d.dock, tb.id, 'image par Thunderbolt et aucune prise USB‑C occupée : la station');
  assert.ok(hasNote(d, 'dock-tb') && !hasNote(d, 'usbc-dp'));
  const e = s.devices.find(x => x.id === 'E');
  assert.equal(e.dock, undefined, 'DisplayPort ordinaire : peut-être un port du PC');
  assert.ok(hasNote(e, 'usbc-or-dock'));
  assert.equal(s.advice[0].cause, 'dock');
});

test('enrichi deux fois : une seule station', () => {
  const s = enrich(snap([port('c1', 'usb-c', hub('2109', { billboard: true }))], [display('D', 'DEL'), nic('NET', 'c1')]));
  enrich(s);
  assert.equal(docksOf(s).length, 1);
});

test('écran branché directement sur une autre prise USB‑C, à côté d\'une station', () => {
  // Aucune trace USB sur c2 : l'écran ne va pas dans la station
  let s = enrich(snap([port('c1', 'usb-c', hub('2109', { billboard: true })), port('c2', 'usb-c')], [display('D', 'AOC'), nic('NET', 'c1')]));
  assert.equal(docksOf(s).length, 1);
  let d = s.devices.find(x => x.id === 'D');
  assert.equal(d.dock, undefined);
  assert.equal(d.portRef, null);
  assert.ok(hasNote(d, 'usbc-or-dock'));
  // Il présente un Billboard sur c2 : il est sur c2
  const bb = { vid: '1D5C', pid: '0001', hub: false, billboard: true, name: 'USB Billboard Device', selfPowered: true, milliamps: 0 };
  s = enrich(snap([port('c1', 'usb-c', hub('2109', { billboard: true })), port('c2', 'usb-c', bb)], [display('D', 'AOC'), nic('NET', 'c1')]));
  d = s.devices.find(x => x.id === 'D');
  assert.equal(d.dock, undefined);
  assert.equal(d.portRef, 'c2');
  assert.ok(hasNote(d, 'usbc-dp-alt'));
});

test("hub générique d'un écran reconnu par ses appareils ou son nom de modèle", () => {
  let s = enrich(snap([port('c1', 'usb-c', hub('05E3', { billboard: true, vids: ['05E3', '0BDA', '413C'] }))], [display('D', 'DEL'), nic('NET', 'c1')]));
  assert.equal(docksOf(s).length, 0);
  assert.equal(s.devices.find(x => x.id === 'D').portRef, 'c1');
  assert.equal(s.devices.find(x => x.id === 'NET').dock, 'D', "Ethernet de l'écran");
  const screen = { ...display('D', 'XYZ'), name: 'Moniteur P27Q-20' };
  s = enrich(snap([port('c1', 'usb-c', hub('05E3', { billboard: true, parts: ['P27Q-20 Billboard'] }))], [screen, nic('NET', 'c1')]));
  assert.equal(docksOf(s).length, 0);
  assert.equal(s.devices.find(x => x.id === 'NET').dock, 'D');
});

test('station nommée par une de ses parties ; écran USB derrière elle ignoré', () => {
  const s = enrich(snap([port('c1', 'usb-c', hub('2109', { billboard: true, vids: ['2109', '0BDA'], parts: ['USB-C Dock Audio'] }))], [display('D', 'DEL'), nic('NET', 'c1')]));
  assert.equal(docksOf(s)[0].name, 'USB-C Dock');
});

// ---------------------------------------------------------------- sorties vidéo apprises, PC portable, consommation
const laptop = (ports, devices, memory = {}) => { const s = enrich({ ports, devices, power: { usbW: 0, hasBattery: true } }, memory); return s; };
const on = (d, output) => ({ ...d, output });
const has = (d, v) => d.info.some(([k, x]) => k === 'note' && x === v);
const dev = (s, id) => s.devices.find(d => d.id === id);
const mem = (...outs) => ({ outputs: Object.fromEntries(outs.map(([k, to, user]) => [k, { to, user }])) });

test('écran en dessous de ses capacités, et entrée USB‑C annoncée par l’écran', () => {
  const at = (m, extra = []) => {
    const d = display('D', 'AOC');
    d.info = [...(d.info || []), ['mode', { w: 2560, h: 1440, hz: 60, maxHz: 144, nativeW: 2560, nativeH: 1440, ...m }], ...extra];
    return enrich({ ports: [port('c1', 'usb-c')], devices: [d], power: { usbW: 0 } });
  };
  const tip = m => { const a = at(m).advice[0]; return a ? [a.key, a.cause, a.now, a.best] : null; };
  assert.deepEqual(tip({}), ['screen:D', 'hz', '60 Hz', '144 Hz']);
  assert.deepEqual(tip({ w: 1920, h: 1080 }), ['screen:D', 'size', '1920 × 1080', '2560 × 1440']);
  assert.equal(tip({ w: 1440, h: 2560, hz: 144 }), null, 'écran pivoté');
  assert.equal(tip({ hz: 59, maxHz: 60 }), null);
  const d = dev(at({ hz: 144 }, [['input', 'USB\u2011C']]), 'D');
  assert.deepEqual([d.portType, d.portRef ?? null, has(d, 'usbc-input')], ['usb-c', null, true]);
});

test('PC fixe avec un onduleur USB (vu comme une batterie) : son écran reste en DisplayPort', () => {
  const make = power => dev(enrich({ ports: [port('c1', 'usb-c')], devices: [display('D', 'AOC')], power: { usbW: 0, ...power } }), 'D');
  const fixe = make({ hasBattery: true, laptop: false });
  assert.deepEqual([fixe.portType, fixe.portRef ?? null], ['dp', null]);
  assert.equal(make({ hasBattery: true, laptop: true }).portRef, 'c1');
  assert.equal(make({ hasBattery: false, laptop: true }).portRef ?? null, null, 'PC fixe qui déclare à tort un écran rabattable');
});

test('écran portable sans trace USB sur un PC portable : prise USB‑C devinée, choisie ou « une prise DisplayPort »', () => {
  let s = laptop([port('a1', 'usb-a'), port('c1', 'usb-c')], [on(display('D', 'AOC'), 'o1')]);
  assert.deepEqual([dev(s, 'D').portRef, dev(s, 'D').portType], ['c1', 'usb-c']);
  assert.ok(has(dev(s, 'D'), 'usbc-dp-probable'));
  assert.deepEqual(s.learned, [], 'une supposition ne s\'apprend pas');
  const ports = () => [port('c1', 'usb-c'), port('c2', 'usb-c'), port('c3', 'usb-c', null, 'K')];
  const key = () => usbDev('K', 'c3', { category: 'storage' });
  s = laptop(ports(), [on(display('D', 'AOC'), 'o1'), key()]);
  assert.deepEqual([dev(s, 'D').portRef, dev(s, 'D').portType], [null, 'usb-c']);
  assert.ok(has(dev(s, 'D'), 'usbc-which') && !has(dev(s, 'D'), 'usbc-dp'));
  s = laptop(ports(), [on(display('D', 'AOC'), 'o1'), key()], mem(['o1', 'port:c2', true]));
  assert.equal(dev(s, 'D').portRef, 'c2');
  assert.ok(has(dev(s, 'D'), 'usbc-dp-user'));
  s = laptop(ports(), [on(display('D', 'AOC'), 'o1'), key()], mem(['o1', 'other', true]));
  assert.deepEqual([dev(s, 'D').portRef, dev(s, 'D').portType], [null, 'dp']);
  assert.ok(has(dev(s, 'D'), 'pc-port'));
  s = laptop(ports(), [on(display('D', 'AOC'), 'o1'), key()], mem(['o1', 'port:c3', false]));
  assert.equal(dev(s, 'D').portRef, null, 'une clé est branchée directement sur c3 : l\'écran n\'y est plus');
  // PC fixe : pas de supposition
  s = enrich(snap([port('c1', 'usb-c')], [display('D', 'AOC')]));
  assert.ok(has(dev(s, 'D'), 'usbc-dp'));
});

test('sortie vidéo apprise sur un indice sûr, puis reconnue pour un écran sans trace USB', () => {
  let s = laptop([port('c1', 'usb-c', hub('2109', { billboard: true })), port('c2', 'usb-c', hub('413C', { billboard: true }))], [on(display('D', 'DEL'), 'o2'), nic('NET', 'c1')]);
  assert.deepEqual(s.learned, [['o2', 'port:c2']]);
  const ports = () => [port('c1', 'usb-c', hub('2109', { billboard: true })), port('c2', 'usb-c')];
  s = laptop(ports(), [on(display('P', 'AOC'), 'o2'), nic('NET', 'c1')], mem(['o2', 'port:c2', false]));
  assert.deepEqual([dev(s, 'P').portRef, dev(s, 'P').dock || null], ['c2', null]);
  assert.ok(has(dev(s, 'P'), 'usbc-dp-known'));
  s = laptop(ports(), [on(display('P', 'AOC'), 'o2'), nic('NET', 'c1')]);
  assert.deepEqual([dev(s, 'P').portRef, dev(s, 'P').portType], [null, 'usb-c']);
  assert.ok(has(dev(s, 'P'), 'usbc-or-dock'));
  // La station est sur c2 cette fois : la sortie o2 mène à la station
  s = laptop([port('c1', 'usb-c'), port('c2', 'usb-c', hub('2109', { billboard: true }))], [on(display('P', 'AOC'), 'o2'), nic('NET', 'c2')], mem(['o2', 'port:c2', false]));
  assert.equal(dev(s, 'P').dock, s.devices.find(d => d.category === 'dock').id);
});

test("hub générique d'un écran désigné par l'utilisateur : ce n'est plus une station", () => {
  const l = () => hub('05E3', { billboard: true });
  let s = laptop([port('c1', 'usb-c', l())], [on(display('D', 'XYZ'), 'o1'), nic('NET', 'c1')]);
  assert.equal(s.devices.filter(d => d.category === 'dock').length, 1);
  s = laptop([port('c1', 'usb-c', l())], [on(display('D', 'XYZ'), 'o1'), nic('NET', 'c1')], mem(['o1', 'port:c1', true]));
  assert.equal(s.devices.filter(d => d.category === 'dock').length, 0);
  assert.equal(dev(s, 'D').portRef, 'c1');
  assert.equal(dev(s, 'NET').dock, 'D', "Ethernet de l'écran");
});

test("consommation mesurée d'un écran : affichée et comptée dans la puissance USB", () => {
  const measured = { AOC1234: { w: 6.5, at: '2026-12-04T10:00:00Z' } };
  let s = laptop([port('c1', 'usb-c')], [on(display('D', 'AOC'), 'o1')], { measured });
  assert.deepEqual(dev(s, 'D').info.find(([k]) => k === 'measured')[1], { w: 6.5, at: '2026-12-04T10:00:00Z' });
  assert.equal(s.ports[0].watts, 6.5);
  assert.equal(s.power.usbW, 6.5);
  s = laptop([port('c1', 'usb-c', null, 'M')], [on(display('D', 'AOC'), 'o1'), usbDev('M', 'c1')], { measured });
  assert.deepEqual([dev(s, 'D').portRef, s.power.usbW], [null, 7], 'écran sans prise connue : compté quand même');
});
