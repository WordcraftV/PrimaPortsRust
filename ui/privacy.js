// RustPorts — exports anonymes : retire d'un instantané ce qui identifie le PC ou son propriétaire.
// Partagé par l'interface (window.Privacy) et les tests (require).
(function (root, factory) {
  if (typeof module === 'object' && module.exports) module.exports = factory();
  else root.Privacy = factory();
})(typeof self !== 'undefined' ? self : this, function () {
  'use strict';

  // Détails retirés : numéros de série, adresses matérielles, nom du réseau Wi‑Fi (souvent celui du foyer), de la
  // connexion Windows et des sorties audio (l'utilisateur peut les renommer), fonctions (une clé Bluetooth y donne le nom
  // de chaque appareil appairé)
  const SENSITIVE = new Set(['serial', 'mac', 'btAddress', 'ssid', 'iface', 'audio', 'functions']);
  // Nom souvent choisi par son propriétaire : « iPhone de Prénom », « TV de la chambre », sortie audio renommée
  const isPersonal = x => x.category === 'phone' || (x.tags || []).includes('bluetooth') || /^(bluetooth|wireless-display|jack)/.test(x.connection || '');

  /**
   * Copie anonymisée d'un instantané.
   * - nom du PC remplacé par « PC » ;
   * - identifiants Windows (qui contiennent souvent un numéro de série) remplacés par device-1, port-1… ;
   * - numéros de série, adresses MAC et Bluetooth, nom du réseau Wi‑Fi retirés, noms de volumes effacés ;
   * - téléphones, appareils Bluetooth, écrans sans fil et sorties audio du PC : leur nom (souvent « iPhone de Prénom »)
   *   remplacé par genericName(d) ; fonctions et noms des sorties audio retirés de tous les appareils ;
   * - prise d'un téléphone et appareils vus derrière un hub (link.parts) : noms retirés ;
   * - surnoms donnés aux appareils retirés ; données de diagnostic réduites à ce qui ne désigne pas un appareil précis.
   * @param {object} snap instantané du collecteur
   * @param {(d: object) => string} [genericName] nom de remplacement de ces appareils
   */
  function anonymize(snap, genericName = d => d.category || 'bluetooth') {
    const s = JSON.parse(JSON.stringify(snap));
    const aliases = { port: new Map(), device: new Map() };
    const alias = (kind, id) => {
      if (id == null) return id;
      const m = aliases[kind];
      if (!m.has(id)) m.set(id, `${kind}-${m.size + 1}`);
      return m.get(id);
    };

    if (s.computer) s.computer = { ...s.computer, name: 'PC' };
    if (s.power && s.power.chargerPort) s.power.chargerPort = alias('port', s.power.chargerPort);
    // Noms des appareils branchés derrière un hub (link.parts) : un téléphone peut y porter le prénom de son propriétaire
    const link = l => { if (!l) return l; const { parts: _names, ...rest } = l; return rest; };
    // Une prise porte aussi le nom de ce qui y est branché directement : un téléphone, même s'il partage sa connexion
    const phones = (s.devices || []).filter(d => d.category === 'phone' || d.connection === 'usb-tether');
    for (const p of s.ports || []) if (p.link && !p.link.hub && phones.some(d => d.id === p.deviceId || d.portRef === p.id)) p.link.name = null;
    s.ports = (s.ports || []).map(p => ({ ...p, id: alias('port', p.id), deviceId: alias('device', p.deviceId), display: alias('device', p.display), link: link(p.link) }));
    s.devices = (s.devices || []).map(d => {
      const info = (d.info || [])
        .filter(([k]) => !SENSITIVE.has(k))
        // Sous Linux et sur Mac, un volume n'a pas de lettre mais un nom, souvent choisi par son propriétaire
        .map(([k, v]) => k === 'volume' && v && typeof v === 'object' ? [k, { ...v, label: null, letter: /^[A-Z]:$/i.test(v.letter) ? v.letter : '' }] : [k, v]);
      const { alias: _nickname, eject: _ejectId, ...rest } = d;   // surnom (« Disque de Jean ») et identifiant USB avec n° de série
      return {
        ...rest,
        id: alias('device', d.id),
        portRef: alias('port', d.portRef),
        ...(d.dock ? { dock: alias('device', d.dock) } : {}),
        name: isPersonal(d) && !d.nameKey ? genericName(d) : d.name,
        info,
      };
    });
    // Mac : le moteur n'y met que des valeurs techniques (types de prises, numéros de modèle), jamais un nom ni un numéro de série
    if (s.diagnostic && s.diagnostic.sockets) {
      const { sockets, lanes, usb, displays, thunderbolt, sounds, powerOut, registry } = s.diagnostic;
      s.diagnostic = { sockets, lanes, usb, displays, thunderbolt, sounds, powerOut, registry };
    } else if (s.diagnostic) {
      const hubs = new Map();
      const hub = id => { if (!hubs.has(id)) hubs.set(id, `hub-${hubs.size + 1}`); return hubs.get(id); };
      s.diagnostic = {
        lanes: (s.diagnostic.lanes || []).map(l => ({ ...l, hub: hub(l.hub) })),
        displays: (s.diagnostic.displays || []).map(x => ({ ...x, instance: alias('device', x.instance) })),
        // Linux : prises USB‑C et sorties vidéo du PC, sans rien de ce qui y est branché
        ...(s.diagnostic.typec ? { typec: s.diagnostic.typec, outputs: s.diagnostic.outputs, jacks: s.diagnostic.jacks } : {}),
      };
    }
    // Conseils : mêmes alias que les appareils et les prises
    s.advice = (s.advice || []).map(({ device, ...a }) => ({ ...a, key: a.kind, deviceId: alias('device', a.deviceId), portRef: alias('port', a.portRef), better: alias('port', a.better),
      ...(device ? { device: eventName(device, genericName) } : {}) }));
    return s;
  }

  /** Nom d'un événement du journal sans rien de personnel : ni surnom, ni nom choisi par son propriétaire */
  function eventName(e, genericName = x => x.category || 'bluetooth') {
    const { alias: _nickname, ...rest } = e;
    return isPersonal(e) && !e.nameKey ? { ...rest, name: genericName(e) } : rest;
  }

  return { anonymize, eventName, SENSITIVE };
});
