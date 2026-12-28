'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const { anonymize, eventName } = require('../ui/privacy');

const snap = {
  generatedAt: '2026-12-03T10:00:00.000Z',
  computer: { name: 'PC-DE-JEAN', maker: 'Lenovo', model: 'T14', os: 'Windows 11' },
  ports: [{ id: 'USB\\ROOT_HUB30\\4&1A2B&0|1+5', type: 'usb-a', usb3: true, n: 1, deviceId: 'USBSTOR\\DISK&VEN_SANDISK\\4C530001' }],
  devices: [
    {
      id: 'USBSTOR\\DISK&VEN_SANDISK\\4C530001', portRef: 'USB\\ROOT_HUB30\\4&1A2B&0|1+5', name: 'SanDisk Ultra', category: 'storage',
      connection: 'usb', tags: [], info: [['serial', '4C530001'], ['capacity', 64e9], ['volume', { letter: 'E:', label: 'Photos Jean', fs: 'exFAT', size: 64e9, free: 1e9 }]],
    },
    {
      id: 'BTHENUM\\DEV_A1B2C3D4E5F6', name: 'AirPods de Jean', category: 'audio', connection: 'bluetooth', tags: ['bluetooth'],
      info: [['btAddress', 'a1:b2:c3:d4:e5:f6'], ['audio', 'Casque (AirPods de Jean)']],
    },
    { id: 'NET:1', name: 'Realtek USB GbE', category: 'network', connection: 'ethernet-usb', tags: [], info: [['iface', 'Ethernet 2'], ['mac', '00:11:22:33:44:55']] },
    { id: 'POWER:AC', name: '', nameKey: 'charger', category: 'power', connection: 'ac', tags: [], info: [] },
  ],
  power: { onAC: true },
};

test("retire tout ce qui identifie le PC ou son propriétaire", () => {
  const a = anonymize(snap, d => `${d.category} Bluetooth`);
  const text = JSON.stringify(a);
  for (const secret of ['PC-DE-JEAN', '4C530001', 'Photos Jean', 'Jean', 'a1:b2', '00:11:22', '1A2B']) {
    assert.ok(!text.includes(secret), `« ${secret} » ne doit plus apparaître`);
  }
  assert.equal(a.computer.name, 'PC');
  assert.equal(a.computer.model, 'T14', 'le modèle reste utile au diagnostic');
  assert.equal(a.devices[1].name, 'audio Bluetooth');
  assert.equal(a.devices[3].nameKey, 'charger');
  assert.deepEqual(a.devices[2].info, [], 'nom de connexion (modifiable, donc personnel) et adresse MAC retirés');
});

test('garde les liens entre prises et appareils', () => {
  const a = anonymize(snap);
  assert.equal(a.ports[0].deviceId, a.devices[0].id);
  assert.equal(a.devices[0].portRef, a.ports[0].id);
  assert.equal(a.devices[0].id, 'device-1');
  assert.equal(a.ports[0].id, 'port-1');
});

test("ne modifie pas l'instantané d'origine", () => {
  const before = JSON.stringify(snap);
  anonymize(snap);
  assert.equal(JSON.stringify(snap), before);
});

test('surnoms, identifiants à éjecter, diagnostic et conseils anonymisés', () => {
  const s = JSON.parse(JSON.stringify(snap));
  s.devices[0].alias = 'Disque de Jean';
  s.devices[0].eject = 'USB\\VID_0781&PID_5581\\4C530001';
  s.diagnostic = { lanes: [{ hub: 'USB\\ROOT_HUB30\\4&1A2B&0', port: 1 }], displays: [{ instance: 'DISPLAY\\DELA1B2\\5&1A2B&0_UID1', tech: 10 }] };
  s.advice = [{ key: 'speed:' + s.devices[0].id, kind: 'speed', deviceId: s.devices[0].id, portRef: s.ports[0].id, better: null },
    // Appareils absents de l'instantané, nommés par le conseil lui‑même
    { key: 'loose:TEL\\4C530001', kind: 'loose', deviceId: 'TEL\\4C530001', count: 3, cause: 'cable', device: { name: 'iPhone de Jean', nameKey: null, category: 'phone', connection: 'usb' } },
    { key: 'loose:X', kind: 'loose', deviceId: 'X', count: 3, cause: 'cable', device: { name: 'Ultra USB 3.0', alias: 'Clé de Jean', nameKey: null, category: 'storage', connection: 'usb' } }];
  const a = anonymize(s);
  const text = JSON.stringify(a);
  for (const secret of ['Jean', '4C530001', '1A2B']) assert.ok(!text.includes(secret), `« ${secret} » ne doit plus apparaître`);
  assert.equal(a.devices[0].alias, undefined);
  assert.equal(a.advice[0].deviceId, a.devices[0].id, 'le conseil vise toujours le même appareil');
  assert.equal(a.diagnostic.lanes[0].hub, 'hub-1');
});

test("station d'accueil : le lien appareil → station garde le même alias", () => {
  const s = {
    ...snap,
    devices: [
      { id: 'DOCK:PCI\\VEN_1B21&DEV_2142\\5&3B1F&0&00E4', name: '', nameKey: 'dockTb', category: 'dock', connection: 'thunderbolt', tags: [], info: [] },
      { id: 'USB\\VID_046D&PID_C52B\\7&ABCD', name: 'Souris', category: 'mouse', connection: 'usb', dock: 'DOCK:PCI\\VEN_1B21&DEV_2142\\5&3B1F&0&00E4', tags: [], info: [] },
    ],
  };
  const a = anonymize(s);
  assert.ok(!JSON.stringify(a).includes('3B1F'));
  assert.equal(a.devices[1].dock, a.devices[0].id);
  assert.equal('dock' in anonymize(snap).devices[0], false, 'pas de champ dock ajouté aux autres appareils');
});

test('noms vus derrière un hub retirés, fabricants gardés', () => {
  const snap = { ports: [{ id: 'P', type: 'usb-c', link: { vid: '05E3', hub: true, vids: ['05E3', '05AC'], parts: ['iPhone de Jean'] } }], devices: [] };
  const a = anonymize(snap);
  assert.equal(a.ports[0].link.parts, undefined);
  assert.deepEqual(a.ports[0].link.vids, ['05E3', '05AC']);
  assert.equal(anonymize({ ports: [{ id: 'P', type: 'usb-a' }], devices: [] }).ports[0].link, undefined);
});

test('téléphone branché en USB : son nom ne reste nulle part', () => {
  const s = {
    ports: [{ id: 'P', type: 'usb-c', deviceId: 'T', link: { vid: '04E8', name: 'Galaxy de Jean', parts: ['Galaxy de Jean'] } }, { id: 'Q', type: 'usb-a', deviceId: 'S', link: { name: 'Souris' } }],
    devices: [
      { id: 'T', category: 'phone', connection: 'usb', name: 'Galaxy de Jean', portRef: 'P', tags: [], info: [['functions', 'Galaxy de Jean, ADB'], ['driver', 'WUDFWpdMtp']] },
      { id: 'S', category: 'mouse', connection: 'usb', name: 'Souris', portRef: 'Q', tags: [], info: [] },
    ],
  };
  const a = anonymize(s);
  assert.ok(!JSON.stringify(a).includes('Jean'));
  assert.deepEqual(a.devices[0].info, [['driver', 'WUDFWpdMtp']]);
  assert.equal(a.devices[1].name, 'Souris', 'les autres appareils gardent leur nom');
  assert.equal(a.ports[1].link.name, 'Souris');
});

test('écran sans fil, sortie audio, clé Bluetooth, téléphone en partage de connexion : aucun nom personnel', () => {
  const s = {
    ports: [{ id: 'P', type: 'usb-c', deviceId: 'NET:1', link: { vid: '04E8', name: 'Galaxy de Jean' } }, { id: 'H', type: 'usb-a', deviceId: 'T', link: { hub: true, name: 'USB3.0 Hub' } }],
    devices: [
      { id: 'D', category: 'display', connection: 'wireless-display', name: 'TV de Jean', info: [['model', 'SAM1']] },
      { id: 'J', category: 'audio', connection: 'jack', name: 'Casque de Jean (Realtek)', info: [['role', 'out']] },
      { id: 'B', category: 'network', connection: 'usb', name: 'Generic Bluetooth Radio', info: [['functions', 'Microsoft Bluetooth Enumerator, iPhone de Jean'], ['driver', 'BTHUSB']] },
      { id: 'C', category: 'audio', connection: 'usb', name: 'Jabra Link 370', info: [['audio', 'Casque de Jean (Jabra Link 370)']] },
      { id: 'NET:1', category: 'network', connection: 'usb-tether', nameKey: 'usbTether', name: 'Remote NDIS', portRef: 'P', info: [] },
      { id: 'T', category: 'phone', connection: 'usb', name: 'Pixel de Jean', portRef: 'H', info: [] },
    ],
  };
  const a = anonymize(s, d => 'nom ' + d.category);
  assert.ok(!JSON.stringify(a).includes('Jean'), JSON.stringify(a));
  assert.deepEqual(a.devices.map(d => d.name), ['nom display', 'nom audio', 'Generic Bluetooth Radio', 'Jabra Link 370', 'Remote NDIS', 'nom phone']);
  assert.deepEqual(a.devices[2].info, [['driver', 'BTHUSB']]);
  assert.equal(a.ports[1].link.name, 'USB3.0 Hub', 'le nom du hub reste utile');
  for (const [category, connection] of [['display', 'wireless-display'], ['audio', 'jack'], ['phone', 'usb'], ['mouse', 'bluetooth-le']]) {
    assert.equal(eventName({ category, connection, name: 'à Jean', alias: 'Jean' }, () => 'générique').name, 'générique', connection);
  }
  assert.deepEqual(eventName({ category: 'storage', connection: 'usb', name: 'SanDisk', alias: 'Clé de Jean' }), { category: 'storage', connection: 'usb', name: 'SanDisk' });
});

test('nom du réseau Wi‑Fi retiré des exports anonymes', () => {
  const snap = { ports: [], devices: [{ id: 'NET:{W}', category: 'network', connection: 'wifi', info: [['ssid', 'Livebox-Dupont'], ['signal', 80], ['mac', 'AA:BB']] }] };
  assert.deepEqual(anonymize(snap).devices[0].info, [['signal', 80]]);
});

test('sous Linux : noms de volumes, prises et interfaces réseau ne trahissent rien', () => {
  const a = anonymize({
    computer: { name: 'pc-de-jean' }, power: { onAC: true, chargerPort: '0000:00:14.0|h2' },
    ports: [{ id: '0000:00:14.0|h2', type: 'usb-c', deviceId: 'POWER:AC' }],
    devices: [
      { id: 'USB\\VID_0781&PID_5588\\4C530001', name: 'SanDisk', category: 'storage', connection: 'usb', tags: [], info: [['volume', { letter: 'Photos de Jean', label: null, fs: 'exFAT', size: 1, free: 1 }]] },
      { id: 'NET:abc', name: 'Realtek', category: 'network', connection: 'ethernet-usb', tags: [], info: [['iface', 'enx3c18a0112233']] },
    ],
    diagnostic: { lanes: [{ hub: '0000:00:14.0 usb1', port: 2 }], displays: [], typec: [{ name: 'port0', partner: true }], outputs: ['card1-DP-1 connected'], jacks: ['Headphone Jack on'], secret: 'Jean' },
  });
  assert.ok(!/jean|4C530001|3c18a0/i.test(JSON.stringify(a)), JSON.stringify(a));
  assert.equal(a.power.chargerPort, a.ports[0].id);
  assert.deepEqual([a.diagnostic.typec[0].name, a.diagnostic.outputs[0], a.diagnostic.jacks[0]], ['port0', 'card1-DP-1 connected', 'Headphone Jack on']);
});

test('sur Mac : prises, volumes et diagnostic ne trahissent rien, et le nécessaire reste', () => {
  const a = anonymize({
    computer: { name: 'MacBook Air de Jean', maker: 'Apple', model: 'MacBook Air (13-inch, M3, 2024)', os: 'macOS 26.1' },
    ports: [{ id: 'mac|USB-C@2', type: 'usb-c', place: 'left-front', thunderbolt: true, deviceId: 'USB\\VID_0781&PID_558C\\32303437' }, { id: 'mac|MagSafe 3@1', type: 'magsafe', deviceId: 'POWER:AC' }],
    devices: [
      { id: 'USB\\VID_0781&PID_558C\\32303437', category: 'storage', name: 'SanDisk Extreme SSD', connection: 'usb', portRef: 'mac|USB-C@2', eject: 'disk4|4294', tags: [], info: [['serial', '32303437'], ['volume', { letter: 'Photos de Jean', label: null, fs: 'APFS', size: 1e12, free: 5e11 }]] },
      { id: 'BTHENUM\\DEV_AABBCC001122', category: 'mouse', name: 'Souris de Jean', connection: 'bluetooth', tags: ['bluetooth'], info: [['btAddress', 'AA:BB:CC:00:11:22']] },
      { id: 'JACK:out', category: 'audio', name: 'Écouteurs de Jean', nameKey: 'jackOut', connection: 'jack', tags: [], info: [] },
    ],
    power: { onAC: true, chargerPort: 'mac|MagSafe 3@1' }, advice: [],
    diagnostic: { sockets: [{ name: 'USB-C@2', place: 'left-front' }], lanes: [], usb: [{ vid: '0781' }], displays: [], thunderbolt: [], sounds: ['bltn out'], powerOut: [], registry: [{ class: 'AppleHPMInterfaceType10' }], secret: 'Jean' },
  });
  const text = JSON.stringify(a);
  for (const secret of ['32303437', 'Photos', 'AA:BB:CC', 'AABBCC', 'disk4', 'Souris']) assert.ok(!text.includes(secret), secret);
  assert.ok(!/"name":"[^"]*Jean/.test(JSON.stringify(a.devices.filter(d => !d.nameKey))));
  assert.deepEqual([a.ports[0].place, a.ports[0].thunderbolt, a.power.chargerPort, a.diagnostic.registry[0].class, a.diagnostic.secret], ['left-front', true, a.ports[1].id, 'AppleHPMInterfaceType10', undefined]);
});
