// PrimaPorts — rapprochement des écrans et des prises, puissance par prise.
// Le collecteur remonte des faits bruts (ce qui est branché directement sur chaque prise, écrans et leur type
// de liaison) ; ce module en déduit quelle prise USB‑C porte un écran DisplayPort et ce que chaque prise
// fournit comme courant. Fonctions pures, testées sans Windows.
'use strict';

// Fabricant d'un écran (code EDID à 3 lettres) → identifiant USB du même fabricant (hub intégré à l'écran)
const EDID_TO_USB = {
  DEL: '413C', LEN: '17EF', HWP: '03F0', HPN: '03F0', SAM: '04E8', SEC: '04E8', GSM: '043E', AUS: '0B05',
  APP: '05AC', PHL: '0471', ACR: '0502', BNQ: '04A5', MSI: '1462', HUW: '12D1', HKC: '2C7C', VSC: '0543',
};
const DISPLAYLINK_VID = '17E9';

const viaHub = d => (d.info || []).some(([k]) => k === 'via');
const vidOf = d => {
  const id = (d.info || []).find(([k]) => k === 'usbId');
  const m = id && /^VID ([0-9A-F]{4})/i.exec(String(id[1]));
  return m ? m[1].toUpperCase() : null;
};
const round = v => Math.round(v * 100) / 100;
const hubWatts = link => link && link.hub && !link.selfPowered && link.milliamps > 0 ? round(link.milliamps * 5 / 1000) : 0;

/**
 * Prises USB‑C qui peuvent porter un écran : quelque chose y est branché directement, et ce n'est pas un appareil
 * ordinaire (clé, souris…). C'est un hub (celui de l'écran ou d'une station), un appareil « Billboard » (annonce du
 * mode alternatif DisplayPort), ou un appareil que l'application ne liste pas.
 * Une station d'accueil peut porter plusieurs écrans ; une autre prise, un seul.
 */
function usbCCandidates(snapshot, docks = []) {
  const byId = new Map(snapshot.devices.map(d => [d.id, d]));
  return snapshot.ports.filter(p => {
    if (p.type !== 'usb-c' || !p.link || (p.display && !docks.includes(p.id))) return false;
    const occupant = p.deviceId && byId.get(p.deviceId);
    if (occupant && !viaHub(occupant) && occupant.category !== 'display') return false;   // appareil ordinaire branché directement
    return p.link.hub || p.link.billboard || !occupant;
  });
}

// Un appareil ordinaire (clé, souris…) est branché directement sur la prise : aucun écran ne peut y passer
function ordinaryOccupant(snapshot, p) {
  const o = p.deviceId && snapshot.devices.find(d => d.id === p.deviceId);
  return !!o && !viaHub(o) && o.category !== 'display' && o.category !== 'dock';
}
const infoOf = (d, key) => { const x = (d.info || []).find(([k]) => k === key); return x ? x[1] : null; };
const noteOf = d => infoOf(d, 'note');
/** Consommation mesurée d'un écran (watts), s'il en a une */
const measuredW = d => { const x = (d.info || []).find(([k]) => k === 'measured'); return x && typeof x[1].w === 'number' ? x[1].w : null; };

/**
 * Ce que PrimaPorts retient d'une collecte à l'autre (réglages) :
 * - outputs : sortie vidéo du PC (carte graphique + connecteur) → { to, user }. `to` vaut « port:<prise> » (écran
 *   directement sur la prise), « dock:<prise> » (sur la station de cette prise) ou « other » (prise DisplayPort / HDMI
 *   du PC) ; `user` : indiqué par l'utilisateur plutôt qu'appris. Une sortie mène toujours à la même prise physique ;
 * - measured : modèle d'écran → { w, at }, consommation mesurée sur batterie.
 */
const outputOf = (memory, d) => d.output && memory.outputs && Object.prototype.hasOwnProperty.call(memory.outputs, d.output) ? memory.outputs[d.output] : null;

function attachDisplay(snapshot, display, port, note) {
  display.portRef = port.id;
  display.portType = port.type;
  display.info = (display.info || []).filter(([k, v]) => !(k === 'note' && v === 'usbc-dp'));
  display.info.push(['note', note], ['supply', 'usbc-pd']);
  // L'écran devient l'appareil principal de la prise (une station d'accueil le redeviendra ensuite) ;
  // ceux de son hub y restent rattachés
  if (!port.display) {
    port.display = display.id;
    port.deviceId = display.id;
  }
}

/**
 * L'écran `d` est-il celui dont le hub occupe cette prise ? Un appareil USB de son fabricant y est branché
 * (le hub, son Billboard, les commandes de l'écran…), ou l'un d'eux porte son nom de modèle.
 */
function monitorOwns(d, l) {
  if (!d || !l || d.category !== 'display' || !(d.connection === 'dp' || d.connection === 'dp-usb4')) return false;
  const vid = EDID_TO_USB[String(d.vendor || '').toUpperCase()];
  if (vid && [l.vid, ...(l.vids || [])].some(x => String(x || '').toUpperCase() === vid)) return true;
  const tokens = modelTokens(d.name);
  return tokens.length > 0 && [l.name, ...(l.parts || [])].some(p => modelTokens(p).some(t => tokens.includes(t)));
}
// Références de modèle dans un nom (« DELL P2722HE » → « p2722he ») : au moins 4 caractères, lettres et chiffres
const modelTokens = name => String(name || '').toLowerCase().split(/[^\p{L}\p{N}]+/u)
  .filter(t => [...t].length >= 4 && /[0-9]/.test(t) && /\p{L}/u.test(t));

/**
 * Relie les écrans DisplayPort / USB4 à la prise USB‑C qui les porte (ou à la station d'accueil), et les écrans
 * DisplayLink à leur adaptateur. Seulement sur un indice sûr : Windows ne dit pas par quelle prise passe l'image,
 * et un écran branché directement sur une autre prise USB‑C (ou un port DisplayPort) ne laisse souvent aucune trace USB.
 */
function linkDisplays(snapshot, docks = [], memory = {}) {
  const displays = snapshot.devices.filter(d => d.category === 'display' && !d.portRef && !d.dock);
  const isDock = p => docks.includes(p.id);
  const video = d => (d.connection === 'dp' || d.connection === 'dp-usb4') && !d.portRef && !d.dock;
  const plain = (d, dp) => d.connection === 'dp-usb4' ? 'usbc-usb4' : dp;

  // 1. Le hub de l'écran (ou un appareil à son nom) est sur une prise USB‑C : c'est la sienne
  for (const d of displays.filter(video)) {
    const p = usbCCandidates(snapshot, docks).find(c => monitorOwns(d, c.link));
    if (p) attachDisplay(snapshot, d, p, isDock(p) ? 'usbc-dock' : plain(d, 'usbc-dp-alt'));
  }
  // 2. Écran USB‑C sans hub : son Billboard est seul sur la prise (il annonce le mode DisplayPort). Un écran par prise
  for (const d of displays.filter(video)) {
    const p = usbCCandidates(snapshot, docks).find(c => !isDock(c) && !c.link.hub && c.link.billboard && !c.display);
    if (p) attachDisplay(snapshot, d, p, plain(d, 'usbc-dp-alt'));
  }
  // Sorties reconnues sur un indice sûr : mémorisées, elles serviront quand l'écran n'en laissera aucun
  const learned = [];
  for (const d of displays) if (d.output && d.portRef) learned.push([d.output, `${isDock({ id: d.portRef }) ? 'dock' : 'port'}:${d.portRef}`]);
  // Sortie déjà connue : apprise plus tôt, ou indiquée par l'utilisateur dans la fiche de l'écran
  for (const d of displays.filter(video)) {
    const known = outputOf(memory, d);
    if (!known) continue;
    if (known.to === 'other') {
      d.info = (d.info || []).filter(([k]) => k !== 'note');
      d.info.push(['note', 'pc-port']);
      continue;
    }
    const pid = String(known.to).replace(/^(port|dock):/, '');
    const p = snapshot.ports.find(x => x.id === pid && x.type === 'usb-c');
    if (!p || ordinaryOccupant(snapshot, p)) continue;   // une clé y est branchée directement : l'écran n'est plus là
    attachDisplay(snapshot, d, p, isDock(p) ? 'usbc-dock' : known.user ? 'usbc-dp-user' : plain(d, 'usbc-dp-known'));
  }
  let left = displays.filter(d => video(d) && noteOf(d) !== 'pc-port');
  const tb = snapshot.devices.filter(d => d.category === 'dock' && d.connection === 'thunderbolt');
  // Une station sur une prise USB‑A (DisplayLink) ne transporte pas d'image DisplayPort
  const anyDock = docks.some(id => snapshot.ports.some(p => p.id === id && p.type === 'usb-c')) || tb.length > 0;
  // 3. Sans station : un seul écran restant et une seule prise USB‑C tenue par un hub, très probablement lui
  const hubs = usbCCandidates(snapshot, docks).filter(c => c.link.hub && !c.display);
  if (!anyDock && left.length === 1 && hubs.length === 1) attachDisplay(snapshot, left[0], hubs[0], plain(left[0], 'usbc-dp-probable'));
  // 4. Image transportée par USB4 / Thunderbolt : elle passe forcément par une prise USB‑C ou une station Thunderbolt.
  //    Une seule possibilité : c'est elle
  for (const d of left.filter(x => x.connection === 'dp-usb4' && !x.portRef)) {
    const free = usbCCandidates(snapshot, docks);
    if (free.length === 1 && tb.length === 0) attachDisplay(snapshot, d, free[0], isDock(free[0]) ? 'usbc-dock' : 'usbc-usb4');
    else if (free.length === 0 && tb.length === 1) {
      d.dock = tb[0].id;
      d.info = (d.info || []).filter(([k, v]) => !(k === 'note' && v === 'usbc-dp'));
      d.info.push(['note', 'dock-tb']);
    }
  }
  // 5. PC portable : il n'a presque jamais de prise DisplayPort, l'image passe par une prise USB‑C (mode alternatif).
  //    Une seule prise USB‑C libre et pas de station : c'est elle. Sinon l'écran est « en USB‑C » sans prise précise
  left = left.filter(d => !d.portRef && !d.dock);
  // (un PC fixe avec un onduleur USB a aussi une « batterie » : Windows dit si c'est un portable)
  if (snapshot.power && snapshot.power.hasBattery && snapshot.power.laptop !== false) {
    const free = snapshot.ports.filter(p => p.type === 'usb-c' && !isDock(p) && !p.display && !ordinaryOccupant(snapshot, p));
    for (const d of left.filter(x => x.connection === 'dp')) {
      if (!anyDock && free.length === 1 && !free[0].display) attachDisplay(snapshot, d, free[0], 'usbc-dp-probable');
      else if (anyDock || free.length) {
        d.portType = 'usb-c';
        d.info = (d.info || []).filter(([k]) => k !== 'note');
        d.info.push(['note', anyDock ? 'usbc-or-dock' : 'usbc-which'], ['supply', 'usbc-pd']);
      }
    }
  }
  //    PC fixe dont l'écran dit recevoir l'image par son entrée USB‑C : le câble part sans doute d'une prise USB‑C du PC.
  //    Simple indication : l'écran peut aussi être sur un autre PC, ou le câble partir d'une prise DisplayPort
  if (!anyDock && snapshot.ports.some(p => p.type === 'usb-c')) {
    for (const d of left.filter(x => !x.portRef && !x.dock && x.connection === 'dp' && x.portType !== 'usb-c' && infoOf(x, 'input') === 'USB\u2011C')) {
      d.portType = 'usb-c';
      d.info = d.info.filter(([k]) => k !== 'note');
      d.info.push(['note', 'usbc-input']);
    }
  }
  // 6. Avec une station, un écran DisplayPort sans autre indice peut être sur la station comme sur une prise du PC
  if (anyDock) {
    for (const d of left.filter(x => !x.portRef && !x.dock && !['usbc-or-dock', 'usbc-which'].includes(noteOf(x)))) {
      d.info = (d.info || []).filter(([k]) => k !== 'note');
      d.info.push(['note', 'usbc-or-dock']);
    }
  }

  // DisplayLink : l'écran est piloté par un adaptateur USB (souvent dans une station d'accueil)
  const adapters = snapshot.devices.filter(d => vidOf(d) === DISPLAYLINK_VID && (d.portRef || d.dock));
  for (const d of displays.filter(x => x.connection === 'usb-display' && !x.portRef)) {
    const a = adapters.shift();
    if (!a) break;
    if (a.portRef) d.portType = a.portType;
    d.portRef = a.portRef || null;
    if (a.dock) d.dock = a.dock;
    d.info = [...(d.info || []), ['via', a.name]];
  }
  return learned;
}

/**
 * Nom de modèle d'une station quand son hub (ou une de ses parties) le donne :
 * « ThinkPad USB-C Dock Gen2 USB Hub » → « ThinkPad USB-C Dock Gen2 », « Dell Dock WD19 Audio » → « Dell Dock WD19 »
 */
function dockModel(name) {
  const words = String(name || '').trim().split(/\s+/).filter(Boolean);
  const isDock = w => /^dock/i.test(w) || /^station$/i.test(w);
  const i = words.findIndex(isDock);
  if (i < 0) return '';
  let end = i + 1;
  while (end < words.length && (isDock(words[end]) || (/[0-9]/.test(words[end]) && !/^usb/i.test(words[end])))) end++;
  return words.slice(0, end).join(' ');
}

/**
 * Station d'accueil (ou adaptateur multiport) : un hub branché directement sur une prise du PC, avec au moins un
 * élément qu'un simple hub n'a pas : appareil « Billboard » (sortie vidéo USB‑C), carte réseau, adaptateur
 * DisplayLink. Le hub d'un écran (un appareil de son fabricant ou à son nom y est branché) n'est pas une station : il appartient à l'écran,
 * sauf si le hub se dit station (« ThinkPad Dock » avec un écran ThinkVision).
 * La station devient un appareil de la liste ; renvoie les prises qui en portent une.
 */
function detectDocks(snapshot, memory = {}) {
  // Prises où l'utilisateur a dit qu'un écran est branché directement : le hub qui s'y trouve est celui de l'écran
  const screenPorts = snapshot.devices.map(d => outputOf(memory, d)).filter(o => o && o.user && /^port:/.test(o.to)).map(o => o.to.slice(5));
  const found = [], created = [];
  for (const p of snapshot.ports) {
    const l = p.link;
    if (!l || !l.hub) continue;
    const monitor = snapshot.devices.some(d => monitorOwns(d, l));
    const named = dockModel(l.name) || (l.parts || []).map(dockModel).find(Boolean) || '';
    if ((monitor || screenPorts.includes(p.id)) && !named) continue;
    const members = snapshot.devices.filter(d => d.portRef === p.id && viaHub(d));
    const ethernet = members.find(d => d.connection === 'ethernet-usb');
    const displayLink = members.some(d => vidOf(d) === DISPLAYLINK_VID);
    if (!(l.billboard || ethernet || displayLink)) continue;
    found.push(p.id);
    // Identifiant stable d'une prise à l'autre : celui du hub de la station
    const base = `DOCK:${l.vid}:${l.pid}`;
    let id = base;
    for (let n = 2; created.some(d => d.id === id) || snapshot.devices.some(d => d.id === id && d.portRef !== p.id); n++) id = `${base}#${n}`;
    if (snapshot.devices.some(d => d.id === id)) continue;   // déjà détectée (instantané enrichi deux fois)
    const d = { id, category: 'dock', name: named, connection: p.type === 'usb-c' ? 'usb-c' : 'usb', status: 'connected',
      vendor: l.vendor || (ethernet && ethernet.vendor) || null, tags: [], portType: p.type, portRef: p.id,
      selfPowered: !!l.selfPowered, poweredByHub: false, info: [['usbId', `VID ${l.vid} · PID ${l.pid}`]] };
    if (!named) d.nameKey = p.type !== 'usb-c' ? 'dockUsb' : l.selfPowered ? 'dock' : 'adapter';
    created.push(d);
  }
  snapshot.devices.push(...created);
  return found;
}

/**
 * Rattache à leur station (ou à l'écran dont le hub les porte) les appareils branchés dessus.
 * La station devient l'appareil principal de sa prise.
 */
function attachToDocks(snapshot, docks) {
  for (const portId of docks) {
    const dock = snapshot.devices.find(d => d.category === 'dock' && d.portRef === portId);
    if (!dock) continue;
    for (const d of snapshot.devices) if (d !== dock && d.portRef === portId) d.dock = dock.id;
    const p = snapshot.ports.find(x => x.id === portId);
    if (p) p.deviceId = dock.id;
  }
  // Hub intégré à un écran : ses appareils sont « branchés sur l'écran »
  for (const p of snapshot.ports) {
    if (!p.display || !p.link || !p.link.hub || docks.includes(p.id)) continue;
    const screen = snapshot.devices.find(d => d.id === p.display);
    if (!monitorOwns(screen, p.link) && !(screen && noteOf(screen) === 'usbc-dp-user')) continue;
    for (const d of snapshot.devices) if (d !== screen && d.portRef === p.id && viaHub(d)) d.dock = screen.id;
  }
}

/**
 * Puissance que chaque prise fournit (maximum déclaré par les appareils USB) et total USB du PC.
 * Un appareil branché derrière un hub qui a sa propre alimentation (écran, station) ne compte pas : c'est le hub
 * qui le fournit. Un hub alimenté par le PC compte pour sa propre consommation.
 */
function computePower(snapshot) {
  let total = 0;
  for (const p of snapshot.ports) {
    let w = hubWatts(p.link);
    for (const d of snapshot.devices) {
      if (d.portRef === p.id && d.watts != null && !d.poweredByHub && d.category !== 'display') w += d.watts;
      // Écran alimenté par le PC (consommation mesurée sur batterie) ; sur une station, c'est elle qui l'alimente
      if (d.portRef === p.id && d.category === 'display' && !d.dock) w += measuredW(d) || 0;
    }
    p.watts = w > 0 ? round(w) : null;
    total += w;
  }
  // Appareils USB sans prise connue (derrière un contrôleur non accessible…) : comptés comme avant
  for (const d of snapshot.devices) {
    if (!d.portRef && d.watts != null && !d.poweredByHub && d.connection === 'usb') total += d.watts;
    if (!d.portRef && !d.dock && d.category === 'display') total += measuredW(d) || 0;
  }
  if (snapshot.power) snapshot.power.usbW = Math.round(total * 10) / 10;
}

// Puissance qu'une prise garantit sans négociation : 500 mA en USB 2, 900 mA en USB 3, 1,5 A en USB‑C
// (la plupart des prises USB‑C donnent au moins 1,5 A ; Windows ne dit pas si elles vont jusqu'à 3 A).
const budgetW = p => p.type === 'usb-c' ? 7.5 : p.usb3 ? 4.5 : 2.5;
const isFree = p => !p.deviceId && !p.link;

/** Meilleure prise libre pour un appareil qui pourrait aller plus vite (USB‑C de préférence pour 10 Gbit/s). */
function betterPort(snapshot, d) {
  const free = snapshot.ports.filter(p => isFree(p) && p.usb3 && p.id !== d.portRef);
  if (d.capableMbps >= 10000) return free.find(p => p.type === 'usb-c') || null;
  return free.find(p => p.type === d.portType) || free[0] || null;
}

/**
 * Conseils : ce qui limite un appareil ou une prise, avec une solution quand il y en a une.
 * - speed : appareil plus lent que ce dont il est capable. Cause : prise USB 2, hub, ou câble / adaptateur.
 * - power : appareils d'une prise (via un hub non alimenté) qui déclarent plus que ce qu'elle garantit.
 * Chaque conseil a une clé stable : l'utilisateur peut le masquer.
 */
function computeAdvice(snapshot) {
  const advice = [];
  const ports = new Map(snapshot.ports.map(p => [p.id, p]));
  for (const d of snapshot.devices) {
    if (!(d.capableMbps > 0 && d.speedMbps > 0 && d.capableMbps > d.speedMbps)) continue;
    const port = ports.get(d.portRef);
    const cause = d.speedMbps >= 5000 ? 'gen1'
      : port && !port.usb3 ? 'usb2-port'
      : String(d.dock || '').startsWith('DOCK:') ? 'dock'
      : viaHub(d) ? 'hub'
      : port ? 'cable' : 'unknown';
    const better = cause === 'cable' ? null : betterPort(snapshot, d);
    advice.push({ key: 'speed:' + d.id, kind: 'speed', deviceId: d.id, portRef: d.portRef || null,
      mbps: d.speedMbps, capableMbps: d.capableMbps, cause, better: better ? better.id : null });
  }
  for (const p of snapshot.ports) {
    if (p.watts && p.watts > budgetW(p) + 0.01) {
      advice.push({ key: 'power:' + p.id, kind: 'power', portRef: p.id, deviceId: p.deviceId || null, watts: p.watts, budgetW: budgetW(p) });
    }
  }
  // Écran réglé en dessous de ce qu'il sait faire (définition ou fréquence)
  for (const d of snapshot.devices.filter(x => x.category === 'display')) {
    const b = belowBest(infoOf(d, 'mode'));
    if (b) advice.push({ key: 'screen:' + d.id, kind: 'screen', deviceId: d.id, portRef: null, ...b });
  }
  snapshot.advice = advice;
}

/**
 * Écran en dessous de ses capacités : { cause, now, best }, ou null. La définition d'abord : elle rend l'image floue.
 * Un écran pivoté inverse largeur et hauteur : on compare le nombre de points.
 */
function belowBest(m) {
  if (!m || !(m.w > 0 && m.h > 0)) return null;
  const px = m.w * m.h, native = (m.nativeW || 0) * (m.nativeH || 0);
  if (native > px * 1.02) return { cause: 'size', now: `${m.w} × ${m.h}`, best: `${m.nativeW} × ${m.nativeH}` };
  // 59 et 60 Hz, 143 et 144 Hz : même fréquence, arrondie autrement
  if (m.hz > 1 && m.maxHz >= m.hz + 10 && m.maxHz >= m.hz * 1.2) return { cause: 'hz', now: `${m.hz} Hz`, best: `${m.maxHz} Hz` };
  return null;
}

/**
 * Complète un instantané du collecteur (modifié sur place et renvoyé), avec ce que l'application a retenu
 * (`memory` : sorties vidéo, consommation des écrans). Les sorties reconnues sur un indice sûr, à mémoriser,
 * sont dans `snapshot.learned` (retiré par l'appelant).
 */
function enrich(snapshot, memory = {}) {
  snapshot.devices = snapshot.devices || [];
  snapshot.ports = snapshot.ports || [];
  const docks = detectDocks(snapshot, memory);
  const learned = linkDisplays(snapshot, docks, memory);
  attachToDocks(snapshot, docks);
  for (const d of snapshot.devices.filter(x => x.category === 'display')) {
    const model = ((d.info || []).find(([k]) => k === 'model') || [])[1];
    const m = model && memory.measured && Object.prototype.hasOwnProperty.call(memory.measured, model) ? memory.measured[model] : null;
    if (m) d.info.push(['measured', { w: m.w, at: m.at }]);
  }
  Object.defineProperty(snapshot, 'learned', { value: learned, enumerable: false, configurable: true });
  computePower(snapshot);
  computeAdvice(snapshot);
  return snapshot;
}

module.exports = { enrich, detectDocks, linkDisplays, computePower, computeAdvice, usbCCandidates, budgetW, measuredW, EDID_TO_USB };
