// Tests du moteur avec un faux PowerShell (aucun Windows requis), plus un test réel sous Windows.
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { EventEmitter } = require('events');
const { PassThrough, Writable } = require('stream');
const { Core, POWERSHELL } = require('../app/core');
const { Log, scrub } = require('../app/log');
const limiter = require('../app/limiter');

const COLLECTOR = path.join(__dirname, '..', 'collector');
const tmp = () => fs.mkdtempSync(path.join(os.tmpdir(), 'primaports-test-'));
const wait = ms => new Promise(r => setTimeout(r, ms));
// Attend qu'une condition devienne vraie (écriture sur disque…) : pas de délai fixe, trop court sur une machine chargée
async function until(ok, what) {
  for (let i = 0; i < 500; i++) { try { if (ok()) return; } catch { /* fichier pas encore là */ } await wait(10); }
  assert.fail('jamais arrivé : ' + what);
}

// Faux processus PowerShell. `answer(proc, line)` décide de la réponse à chaque ligne reçue sur stdin.
function fakePowerShell(answer = () => {}) {
  const procs = [];
  const spawn = (cmd, args, opts) => {
    const p = new EventEmitter();
    Object.assign(p, { cmd, args, opts, exitCode: null, killed: false, lines: [] });
    p.script = path.basename(args[args.length - 1]);
    p.stdout = new PassThrough();
    let pending = '';
    p.stdin = new Writable({
      write(chunk, _enc, cb) {
        pending += chunk;
        let i;
        while ((i = pending.indexOf('\n')) !== -1) {
          const line = pending.slice(0, i); pending = pending.slice(i + 1);
          p.lines.push(line);
          answer(p, line);
        }
        cb();
      },
    });
    p.kill = () => {
      if (p.exitCode != null) return;
      p.killed = true; p.exitCode = 1;
      setImmediate(() => p.emit('exit', 1));
    };
    p.reply = obj => p.stdout.write(JSON.stringify(obj) + '\r\n<<<END>>>\r\n');
    procs.push(p);
    return p;
  };
  return { spawn, procs, workers: () => procs.filter(p => p.script === 'worker.ps1') };
}

const snap = (devices, extra = {}) => ({
  generatedAt: new Date().toISOString(),
  computer: { name: 'TEST', model: 'X' },
  devices, ports: [], power: { onAC: true }, ...extra,
});
const mouse = { id: 'USB\\VID_046D&PID_C52B\\1', name: 'Souris', category: 'mouse', connection: 'usb', tags: [], info: [] };
const disk = { id: 'USBSTOR\\DISK\\SERIAL123', name: 'Clé', category: 'storage', connection: 'usb', tags: [], info: [] };

function makeCore(opts = {}) {
  const dataDir = opts.dataDir || tmp();
  const core = new Core({ collectorDir: COLLECTOR, dataDir, timeoutMs: 300, ...opts });
  core.errors = [];
  core.on('error', e => core.errors.push(e));
  return core;
}

test('lance PowerShell par son chemin complet, sans lire stderr, et lui envoie le code du collecteur', async () => {
  const sequence = [snap([mouse])];
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(sequence.shift() || snap([mouse])); });
  const core = makeCore({ spawn: ps.spawn });
  core.start();
  await wait(20);
  const [w] = ps.workers();
  assert.ok(path.win32.isAbsolute(w.cmd) && /WindowsPowerShell[\\/]v1\.0[\\/]powershell\.exe$/i.test(w.cmd), w.cmd);
  assert.equal(w.cmd, POWERSHELL);
  assert.deepEqual(w.opts.stdio, ['pipe', 'pipe', 'ignore']);
  // Trois sources en base64, dans l'ordre attendu par worker.ps1, puis la demande de collecte
  const decoded = w.lines.slice(0, 3).map(l => Buffer.from(l, 'base64').toString('utf8'));
  assert.match(decoded[0], /class Devices/);
  assert.match(decoded[1], /class UsbTopology/);
  assert.match(decoded[2], /collecteur des appareils/);
  assert.ok(!decoded[2].startsWith('﻿'), 'BOM retiré');
  assert.equal(w.lines[3], 'collect');
  core.stop();
});

test('détecte les branchements et débranchements, et enregistre le journal de façon atomique', async () => {
  const sequence = [snap([mouse]), snap([mouse, disk]), snap([disk])];
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(sequence.shift()); });
  const core = makeCore({ spawn: ps.spawn });
  core.start();
  await wait(20);
  const events = [];
  core.on('snapshot', ({ events: e }) => events.push(...e));
  await core.refresh();
  await core.refresh();
  assert.deepEqual(events.map(e => [e.type, e.id]), [['added', disk.id], ['removed', mouse.id]]);
  core.stop();
  // Une écriture éventuellement en cours se termine, sans laisser de copie temporaire
  await until(() => !fs.existsSync(core.historyFile + '.tmp'), 'écriture terminée');
  const saved = JSON.parse(fs.readFileSync(core.historyFile, 'utf8'));
  assert.equal(saved.length, 2);
});

test('une collecte bloquée échoue au bout du délai et le collecteur est relancé', async () => {
  const ps = fakePowerShell(); // ne répond jamais
  const core = makeCore({ spawn: ps.spawn, timeoutMs: 100 });
  core.start();
  await assert.rejects(core.refresh(), /collector-timeout/);
  assert.equal(ps.workers()[0].killed, true);
  await wait(1200);
  assert.equal(ps.workers().length, 2, 'nouveau worker lancé');
  // Le moteur n'est pas resté bloqué : le nouveau worker reçoit aussitôt une demande de collecte
  assert.equal(ps.workers()[1].lines.filter(l => l === 'collect').length, 1);
  // Ce worker-là ne répond pas non plus : la demande échoue encore, mais ne bloque jamais
  await assert.rejects(core.refresh(), /collector-(timeout|unavailable)/);
  core.stop();
});

test('un worker qui meurt rejette la demande en cours, sans planter, et une demande pendant la relance échoue proprement', async () => {
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.kill(); });
  const core = makeCore({ spawn: ps.spawn });
  core.start();
  await assert.rejects(core.refresh(), /collector-stopped/);
  await wait(5);
  await assert.rejects(core.refresh(), /collector-unavailable/);
  core.stop();
});

test('PowerShell introuvable : erreur signalée, pas de plantage', async () => {
  const spawn = (cmd, args) => {
    const p = new EventEmitter();
    Object.assign(p, { exitCode: null, killed: false, kill() {}, stdout: new PassThrough() });
    p.stdin = new Writable({ write(_c, _e, cb) { cb(new Error('EPIPE')); } });
    setImmediate(() => p.emit('error', Object.assign(new Error('spawn ENOENT'), { code: 'ENOENT' })));
    return p;
  };
  const core = makeCore({ spawn });
  core.start();
  await wait(30);
  assert.ok(core.errors.some(e => e.code === 'ENOENT'));
  core.stop();
});

test('un script modifié sur le disque bloque toute exécution', async () => {
  const scriptDir = tmp();
  fs.copyFileSync(path.join(COLLECTOR, 'watcher.ps1'), path.join(scriptDir, 'watcher.ps1'));
  fs.writeFileSync(path.join(scriptDir, 'worker.ps1'), 'Start-Process calc.exe');
  const ps = fakePowerShell();
  const core = makeCore({ spawn: ps.spawn, scriptDir });
  core.start();
  await wait(20);
  assert.equal(ps.workers().length, 0, 'aucun worker lancé');
  await assert.rejects(core.refresh(), /collector-tampered/);
  assert.ok(core.errors.some(e => e.code === 'collector-tampered'));
  core.stop();
});

test('une copie identique sur le disque est acceptée', async () => {
  const scriptDir = tmp();
  for (const f of ['worker.ps1', 'watcher.ps1']) fs.copyFileSync(path.join(COLLECTOR, f), path.join(scriptDir, f));
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(snap([])); });
  const core = makeCore({ spawn: ps.spawn, scriptDir });
  core.start();
  await core.refresh();
  assert.equal(ps.workers()[0].args.at(-1), path.join(scriptDir, 'worker.ps1'));
  core.stop();
});

test('sur batterie, une mesure de consommation au plus toutes les 2 minutes', async () => {
  const battery = () => snap([], { power: { onAC: false, drawW: 12.5 } });
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(battery()); });
  const core = makeCore({ spawn: ps.spawn });
  core.start();
  await core.refresh();
  await core.refresh();
  await core.refresh();
  assert.equal(core.settings.draws.length, 1);
  assert.equal(core.snapshot.power.pcEstimateW, 12.5);
  core.stop();
});

test('fichiers de données corrompus : repli sur la copie temporaire, sinon valeurs par défaut', () => {
  const dataDir = tmp();
  fs.writeFileSync(path.join(dataDir, 'history.json'), '[{"id":');   // tronqué
  fs.writeFileSync(path.join(dataDir, 'history.json.tmp'), '[{"id":"a","type":"added"}]');
  fs.writeFileSync(path.join(dataDir, 'settings.json'), 'null');
  const core = makeCore({ dataDir, spawn: fakePowerShell().spawn });
  assert.deepEqual(core.history.map(e => e.id), ['a']);
  assert.deepEqual(core.settings.draws, []);
  assert.equal(core.settings.lang, 'auto');
});

test('réglages validés', () => {
  const core = makeCore({ spawn: fakePowerShell().spawn });
  assert.throws(() => core.setChargerW(1000), /charger-range/);
  assert.throws(() => core.setChargerW(NaN), /charger-range/);
  assert.equal(core.setChargerW(65), 65);
  assert.throws(() => core.setLang('de'));
  core.stop();
  assert.equal(JSON.parse(fs.readFileSync(core.settingsFile, 'utf8')).chargerW, 65);
});

test('préférences : valeurs par défaut, validation, raccourci désactivé par défaut', () => {
  const core = makeCore({ spawn: fakePowerShell().spawn });
  assert.deepEqual(core.prefs, { notify: true, notifyPlug: true, notifyAdvice: true, advice: true, wifiDetails: false, keyboardAlert: true, shortcut: null, names: {}, muted: [], dismissed: [], outputs: {} });
  assert.equal(core.setPref('notifyPlug', false).notifyPlug, false);
  assert.equal(core.setPref('shortcut', 'CommandOrControl+Alt+P').shortcut, 'CommandOrControl+Alt+P');
  assert.throws(() => core.setPref('shortcut', 'Ctrl+Alt+Delete'), /invalid-pref/);
  assert.throws(() => core.setPref('notify', 'oui'), /invalid-pref/);
  assert.throws(() => core.setPref('__proto__', true), /invalid-pref/);
  assert.throws(() => core.setName('X', 'a'.repeat(61)), /invalid-name/);
  assert.throws(() => core.setMuted('', true), /invalid-id/);
  core.stop();
});

test('réglages abîmés ou modifiés à la main : remplacés par des valeurs sûres', () => {
  const dataDir = tmp();
  fs.writeFileSync(path.join(dataDir, 'settings.json'), JSON.stringify({ notify: 'yes', shortcut: 'Alt+F4', names: { X: 42, Y: ' Clé ' }, muted: 'X', dismissed: [1, 'speed:Y'] }));
  const core = makeCore({ dataDir, spawn: fakePowerShell().spawn });
  assert.equal(core.prefs.notify, true);
  assert.equal(core.prefs.shortcut, null);
  assert.deepEqual(core.prefs.names, { Y: ' Clé ' });
  assert.deepEqual(core.prefs.muted, []);
  assert.deepEqual(core.prefs.dismissed, ['speed:Y']);
  core.stop();
});

test('surnoms : appliqués aux appareils et aux événements, retirés avec un nom vide, enregistrés', async () => {
  const sequence = [snap([mouse]), snap([mouse, disk])];
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(sequence.shift() || snap([mouse, disk])); });
  const core = makeCore({ spawn: ps.spawn });
  core.start();
  await wait(30);   // première collecte (lancée par start) terminée
  const published = [];
  core.on('snapshot', x => published.push(x));
  core.setName(disk.id, '  Clé\nrouge ');
  core.setName(mouse.id, 'Souris du bureau');
  assert.equal(published.at(-1).snapshot.devices[0].alias, 'Souris du bureau', "l'affichage est mis à jour tout de suite");
  const s = await core.refresh();
  assert.equal(s.devices.find(d => d.id === disk.id).alias, 'Clé rouge');
  assert.equal(published.at(-1).events[0].alias, 'Clé rouge', 'le journal garde le surnom');
  core.setName(mouse.id, '');
  assert.equal(core.snapshot.devices[0].alias, undefined);
  core.setMuted(disk.id, true);
  core.dismissAdvice('speed:' + disk.id);
  core.stop();
  const saved = JSON.parse(fs.readFileSync(core.settingsFile, 'utf8'));
  assert.deepEqual(saved.names, { [disk.id]: 'Clé rouge' });
  assert.deepEqual(saved.muted, [disk.id]);
  assert.deepEqual(saved.dismissed, ['speed:' + disk.id]);
});

test("éjection : seul un disque USB de l'instantané peut être éjecté, par l'identifiant venu du collecteur", async () => {
  const usbDisk = { ...disk, eject: 'USB\\VID_0781&PID_5581\\4C530001' };
  const ps = fakePowerShell((p, line) => {
    if (line === 'collect') p.reply(snap([mouse, usbDisk]));
    else if (line.startsWith('eject ')) p.reply({ code: 23, veto: 3, vetoName: 'C:\\Program Files\\App\\photos.exe' });
  });
  const core = makeCore({ spawn: ps.spawn });
  core.start();
  await core.refresh();
  await assert.rejects(core.eject(mouse.id), /eject-unknown/, "une souris ne s'éjecte pas");
  await assert.rejects(core.eject('USB\\VID_0000&PID_0000\\INVENTE'), /eject-unknown/, 'identifiant inconnu refusé');
  const r = await core.eject(disk.id);
  assert.deepEqual(r, { ok: false, code: 23, veto: 3, vetoName: 'C:\\Program Files\\App\\photos.exe' });
  const sent = ps.workers()[0].lines.find(l => l.startsWith('eject '));
  assert.equal(Buffer.from(sent.slice(6), 'base64').toString('utf8'), usbDisk.eject);
  core.stop();
});

// Moteur qui répond, à chaque collecte, l'instantané suivant ; `step` attend l'instantané publié
function scripted(opts) {
  const queue = [];
  const ps = fakePowerShell((p, line) => {
    if (line === 'collect') p.reply(queue.shift() || snap([]));
    else if (line.startsWith('eject ')) p.reply({ code: 0, veto: 0, vetoName: '' });
  });
  const core = makeCore({ spawn: ps.spawn, timeoutMs: 2000, ...opts });
  let last;
  core.on('snapshot', x => { last = x; });
  return { core, async step(s) {
    queue.push(s);
    if (!core.worker) core.start(); else await core.refresh();
    if (core.inflight) await core.inflight;
    return last;
  } };
}
const onPort = (id, more) => ({ id, name: id, category: 'usb', connection: 'usb', portType: 'usb-a', tags: [], info: [], ...more });

test('appareil instable : une seule alerte, et un journal lisible', async () => {
  const { core, step } = scripted();
  const both = () => snap([onPort('M'), onPort('D')]), alone = () => snap([onPort('M')]);
  await step(both());
  let alerts = 0, loud = 0, rewritten;
  for (let i = 0; i < 8; i++) for (const s of [alone(), both()]) {
    const r = await step(s);
    assert.equal(r.events.length, 1);
    alerts += r.alerts.length; loud += r.events[0].quiet ? 0 : 1; rewritten = r.history;
  }
  assert.deepEqual([alerts, loud], [1, 5]);
  assert.deepEqual(core.history.map(h => h.type), ['added', 'loose', 'removed', 'added', 'removed', 'added', 'removed'], 'dernier état, constat, puis ce qui l’a précédé');
  assert.equal(rewritten, core.history, 'l’interface reçoit le journal réécrit');
  // Sur le disque : une fois par minute au plus tant que cela dure, et à la fermeture
  await until(() => JSON.parse(fs.readFileSync(core.historyFile, 'utf8')).length === 7, 'constat enregistré');
  const saved = core.historySaved;
  await step(alone()); await step(both());
  assert.equal(core.historySaved, saved);
  core.historySaved -= 61e3;
  await step(alone()); await step(both());
  assert.ok(core.historySaved >= saved);
  // Masqué : jusqu'à la fin de l'épisode seulement, et jamais écrit dans les réglages
  const a = core.snapshot.advice[0];
  assert.deepEqual([a.kind, a.count, core.shown(a)], ['loose', 10, true]);
  assert.deepEqual(core.dismissAdvice(a.key).dismissed, [a.key]);
  assert.deepEqual([core.shown(a), core.settings.dismissed.length], [false, 0]);
  core.watch.contacts.map.clear();   // dix minutes de calme
  const calm = await step(both());
  assert.deepEqual([calm.snapshot.advice.length, core.shown(a), calm.history], [0, true, undefined]);
  assert.equal((await step(alone())).events[0].quiet, undefined, 'de nouveau noté et notifié comme avant');
  assert.match(core.log.read(), /alerte : loose cable/);
  core.stop();
});

test('chargeur à peine branché : pas « trop faible »', async () => {
  const { core, step } = scripted();
  const read = async power => (await step(snap([], { power }))).snapshot.power.drainW;
  assert.equal(await read({ onAC: true, drainW: 6 }), 6, 'déjà branché au lancement');
  await read({ onAC: false, drawW: 14 });
  assert.equal(await read({ onAC: true, drainW: 14 }), null, 'la batterie se vide encore un instant');
  assert.equal(await read({ onAC: true, drainW: 5 }), 5, 'et si cela dure, on le dit');
  core.stop();
});

test('disque éjecté à la demande : une entrée par appareil USB, et pas de seconde notification', async () => {
  const drive = (id, eject, letter) => onPort(id, { category: 'storage', eject, info: [['volume', { letter }]] });
  // Lecteur de cartes : deux disques, un seul appareil USB, éjectés ensemble
  const all = () => [drive('CARTE1', 'USB\\VID_05E3\\1', 'E:'), drive('CARTE2', 'USB\\VID_05E3\\1', 'F:'), drive('CLE', 'USB\\VID_0781\\2', 'G:'), onPort('M', { eject: 'USB\\VID_046D\\3' })];
  const { core, step } = scripted();
  await step(snap(all()));
  assert.deepEqual(core.drives().map(x => [x.device.id, x.letters]), [['CARTE1', ['E:', 'F:']], ['CLE', ['G:']]]);
  assert.equal((await core.eject('CARTE1')).ok, true);
  const r = await step(snap(all().slice(2)));
  assert.deepEqual(r.events.map(e => [e.id, e.quiet]), [['CARTE1', true], ['CARTE2', true]]);
  assert.equal(core.history.length, 2, 'l’activité, elle, le note');
  assert.ok((await step(snap(all()))).events.every(e => !e.quiet), 'rebranchés');
  await core.eject('CARTE1');
  await core.eject('CLE');
  assert.deepEqual((await step(snap(all().slice(3)))).events.map(e => e.quiet), [true, true, true], 'éjectés coup sur coup : aucun n’est annoncé « débranché »');
  await step(snap(all()));
  assert.ok((await step(snap([]))).events.every(e => !e.quiet), 'arrachés : cette fois, c’est à signaler');
  assert.deepEqual(core.drives(), []);
  core.stop();
});

test('nouveau clavier : retenu d’un lancement à l’autre, identifiants gardés pour le moteur', async () => {
  const dataDir = tmp(), MINE = 'USB\\VID_046D&PID_C31C\\ABC', DUCK = 'USB\\VID_03EB&PID_2401\\123';
  const withKeys = ids => snap(ids.map(i => onPort(i)), { keyboards: ids.map(id => ({ id, name: 'Clavier' })), power: { onAC: true, hasBattery: true, wear: [{ full: 87, design: 100, cycles: 312 }] } });
  const run = async (ids, f) => { const { core, step } = scripted({ dataDir }); const r = await step(withKeys(ids)); await f(r, core); core.stop(); };
  await run([MINE], r => assert.deepEqual(r.alerts, [], 'le clavier déjà là au premier lancement est le bon'));
  await run([MINE, DUCK], (r, core) => {
    assert.deepEqual(r.alerts.map(a => a.key), ['keyboard:' + DUCK], 'branché pendant que PrimaPorts était fermé');
    assert.equal('keyboards' in r.snapshot, false);
    assert.deepEqual([r.snapshot.power.healthPercent, r.snapshot.power.cycles, r.snapshot.power.wear], [87, 312, undefined]);
    core.setPref('advice', false);
    assert.equal(core.shown(r.alerts[0]), true, 'la sécurité ne dépend pas du réglage des conseils');
    core.setPref('keyboardAlert', false);
    assert.equal(core.shown(r.alerts[0]), false);
  });
  await run([MINE, DUCK], r => assert.deepEqual([r.alerts, r.snapshot.advice], [[], []], 'une seule fois'));
  // Liste abîmée ou modifiée à la main
  const damaged = keyboards => { const d = tmp(); fs.writeFileSync(path.join(d, 'settings.json'), JSON.stringify({ keyboards })); const c = makeCore({ dataDir: d, spawn: fakePowerShell().spawn }); c.stop(); return c.settings.keyboards; };
  assert.deepEqual(damaged({ A: 2, B: 'x', C: 0, D: 5000, E: 1.5 }), { A: 2, D: 100 });
  assert.equal(damaged([1]), null);
});

test('Wi‑Fi et réseau mobile : ni événement ni journal ; partage de connexion USB : un branchement', async () => {
  const net = (id, connection) => ({ id, category: 'network', name: id, connection, info: [] });
  const wifi = net('NET:{W}', 'wifi'), cell = net('NET:{C}', 'cellular'), tether = net('NET:{T}', 'usb-tether');
  const sequence = [snap([mouse]), snap([mouse]), snap([mouse, wifi, cell, tether]), snap([mouse])];
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(sequence.shift()); });
  const core = makeCore({ spawn: ps.spawn });
  core.start();
  await wait(20);
  const events = [];
  core.on('snapshot', ({ events: e }) => events.push(...e));
  await core.refresh(); await core.refresh(); await core.refresh();
  assert.deepEqual(events.map(e => [e.type, e.id]), [['added', tether.id], ['removed', tether.id]]);
  core.stop();
});

test('débit en direct : compteurs demandés au worker, réponse nettoyée', async () => {
  const ps = fakePowerShell((p, line) => {
    if (line === 'collect') p.reply(snap([mouse]));
    else if (line === 'netstats') p.reply([{ id: 'NET:{W}', rx: 1200, tx: 300, linkMbps: 866, signal: 71 }, { id: 'NET:{E}', rx: '5', tx: null, linkMbps: 1000 }, { rx: 1 }]);
  });
  const core = makeCore({ spawn: ps.spawn });
  core.start();
  await core.refresh();
  assert.deepEqual(await core.netStats(), [
    { id: 'NET:{W}', rx: 1200, tx: 300, linkMbps: 866, signal: 71 },
    { id: 'NET:{E}', rx: 5, tx: 0, linkMbps: 1000 },
  ]);
  core.stop();
});

test("sorties vidéo apprises, choix de l'utilisateur et consommation des écrans : validés et enregistrés", async () => {
  const dataDir = tmp();
  const screen = { id: 'DISPLAY\\AOC1601\\5&1_0', name: 'AOC', category: 'display', connection: 'dp', vendor: 'AOC', output: 'a1b2c3', tags: [], info: [['model', 'AOC1601']] };
  const hubbed = { ...screen, id: 'DISPLAY\\DEL1\\1_0', vendor: 'DEL', output: 'dd01' };
  const ports = [{ id: 'C1', type: 'usb-c', usb3: true, link: { vid: '413C', pid: '1', hub: true, billboard: true, selfPowered: true } }];
  const ps = fakePowerShell((p, line) => {
    if (line === 'collect') p.reply(snap([screen, hubbed], { ports }));
    else if (line === 'power') p.reply({ onAC: false, hasBattery: true, drawW: '12.34' });
  });
  const core = makeCore({ spawn: ps.spawn, dataDir });
  core.start();
  await core.refresh();
  assert.deepEqual(core.settings.outputs, { dd01: { to: 'port:C1', user: false } }, 'écran Dell reconnu par son hub : sortie apprise');
  assert.deepEqual(core.prefs.outputs, {}, "appris : pas un choix de l'utilisateur");
  assert.deepEqual(core.setOutput('a1b2c3', 'other').outputs, { a1b2c3: 'other' });
  assert.throws(() => core.setOutput('a1b2c3', 'ailleurs'), { code: 'invalid-output' });
  assert.throws(() => core.setOutput('pas une clé', 'other'), { code: 'invalid-output' });
  core.setMeasured('AOC1601', 6.44);
  assert.throws(() => core.setMeasured('AOC1601', 1000), { code: 'invalid-measure' });
  const s = await core.refresh();
  const d = s.devices.find(x => x.output === 'a1b2c3');
  assert.ok(d.info.some(([k, v]) => k === 'note' && v === 'pc-port'));
  assert.deepEqual(d.info.find(([k]) => k === 'measured')[1].w, 6.4);
  assert.deepEqual(await core.powerNow(), { onAC: false, hasBattery: true, drawW: 12.3 });
  core.stop();
  const again = makeCore({ dataDir });
  assert.deepEqual(again.settings.outputs.a1b2c3, { to: 'other', user: true });
  assert.equal(again.settings.measured.AOC1601.w, 6.4);
  again.setOutput('a1b2c3', null);
  assert.ok(!('a1b2c3' in again.settings.outputs));
});

test('réglages retrouvés après une coupure de courant, journal effacé pour de bon', async () => {
  const dataDir = tmp(), file = path.join(dataDir, 'settings.json'), log = path.join(dataDir, 'history.json');
  const open = () => makeCore({ dataDir, spawn: fakePowerShell().spawn });
  let core = open();
  const saved = text => until(() => fs.readFileSync(file, 'utf8').includes(text), text);
  core.setName('A', 'Disque photos'); await saved('Disque photos');
  core.setName('B', 'Souris'); await saved('Souris');
  // Fichier rempli de zéros : la version précédente est relue, et jamais remplacée par le fichier abîmé
  fs.writeFileSync(file, Buffer.alloc(300));
  core = open();
  assert.equal(core.settings.names.A, 'Disque photos');
  core.setMuted('C', true); await saved('"C"');
  fs.writeFileSync(file, '');
  assert.equal(open().settings.names.A, 'Disque photos');
  // Effacer le journal efface aussi sa copie de secours, même quand une écriture est déjà en cours
  let now = [mouse];
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(snap(now)); });
  core = makeCore({ dataDir, spawn: ps.spawn });
  core.start();
  await core.refresh();
  for (const [i, list] of [[mouse, disk], [mouse]].entries()) {
    now = list;
    core.refresh();
    await until(() => JSON.parse(fs.readFileSync(log, 'utf8')).length === i + 1, `${i + 1} événement(s) enregistré(s)`);
  }
  assert.ok(fs.existsSync(log + '.bak'));
  now = [mouse, disk];
  await core.refresh();
  core.clearHistory();
  await until(() => !fs.existsSync(log + '.bak') && fs.readFileSync(log, 'utf8') === '[]', 'journal effacé');
  core.stop();
  assert.ok(!fs.existsSync(log + '.bak'));
  assert.deepEqual(JSON.parse(fs.readFileSync(log, 'utf8')), []);
});

test('surnom et silence suivent un appareil sans numéro de série sur une autre prise', async () => {
  const at = id => ({ ...mouse, id });
  const A = 'USB\\VID_046D&PID_C52B\\6&1A2B3C&0&2', B = 'USB\\VID_046D&PID_C52B\\6&1A2B3C&0&3';
  const X = 'USB\\VID_0781&PID_5581\\4C530001', Y = 'USB\\VID_0781&PID_5581\\4C530002';
  let now = [at(A)];
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(snap(now)); });
  const core = makeCore({ spawn: ps.spawn });
  const sent = [];
  core.on('snapshot', p => sent.push(p));
  core.start();
  await core.refresh();
  core.setName(A, 'Ma souris'); core.setMuted(A, true); core.setName(X, 'Clé rouge');
  now = [at(B)];
  const s = await core.refresh();
  assert.equal(s.devices[0].alias, 'Ma souris');
  assert.deepEqual(sent.at(-1).prefs.muted, [B], "l'interface reçoit les préférences à jour");
  assert.deepEqual(core.prefs.names, { [B]: 'Ma souris', [X]: 'Clé rouge' });
  // Deux souris identiques : impossible de savoir laquelle ; un numéro de série désigne un appareil précis
  now = [at(A), at(B), at(Y)];
  const s2 = await core.refresh();
  assert.deepEqual(s2.devices.map(d => d.alias), [undefined, 'Ma souris', undefined]);
  assert.equal('prefs' in sent.at(-1), false);
  core.stop();
});

test('détails du Wi‑Fi : lus fenêtre ouverte, demandés à Windows seulement si l’utilisateur le veut', async () => {
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(snap([mouse])); });
  const core = makeCore({ spawn: ps.spawn });
  assert.equal(core.prefs.wifiDetails, false);
  core.setWindowOpen(false);
  core.start();
  await core.refresh();
  core.setWindowOpen(true);
  core.setPref('wifiDetails', true);
  core.setWindowOpen(false);
  await wait(30);
  const lines = ps.workers()[0].lines.slice(3);
  assert.deepEqual(lines.filter(l => l.startsWith('wifi')), ['wifi off', 'wifi allowed', 'wifi asked', 'wifi off']);
  assert.equal(lines[0], 'wifi off', 'réglé avant la première collecte');
  assert.throws(() => core.setPref('wifiDetails', 'oui'), { code: 'invalid-pref' });
  core.stop();
});

test("journal de diagnostic : nom de l'utilisateur et du PC masqués sous toutes leurs formes", () => {
  const names = ['Jean%20Dupont', 'Jean Dupont', 'PC-DE-JEAN'];
  for (const [line, expected] of [
    ['open C:\\Users\\Jean Dupont\\AppData\\x', 'open C:\\Users\\~\\AppData\\x'],
    ['at C:\\Users\\JEANDU~1\\AppData\\Local\\Temp\\2x\\app.asar\\app\\main.js:3:1', 'at C:\\Users\\~\\AppData\\Local\\Temp\\2x\\app.asar\\app\\main.js:3:1'],
    ['D:\\Profils\\JEANDU~1.DOM\\x', 'D:\\Profils\\~\\x'],
    ['D:\\Profils\\jean dupont\\x', 'D:\\Profils\\~\\x'],
    ["loading 'file:///C:/Users/Jean%20Dupont/AppData/index.html'", "loading 'file:///C:/Users/~/AppData/index.html'"],
    ['file:///D:/Profils/Jean%20Dupont/x', 'file:///D:/Profils/~/x'],
    ['"C:\\\\Users\\\\Jean Dupont\\\\x"', '"C:\\\\Users\\\\~\\\\x"'],
    ['C:\\Users\\Élodie: accès refusé', 'C:\\Users\\~: accès refusé'],
    ['serveur \\\\pc-de-jean\\partage', 'serveur \\\\~\\partage'],
    ['collecte : 4 appareils, 0 prises, 22 ms', 'collecte : 4 appareils, 0 prises, 22 ms'],
    ['src/core.js:12 à ~3 s, jeannette', 'src/core.js:12 à ~3 s, jeannette'],
  ]) assert.equal(scrub(line, names), expected);
});

test('interface qui s’arrête en boucle : rechargée trois fois au plus par période', () => {
  let now = 0;
  const may = limiter(3, 1000, () => now);
  assert.deepEqual([may(), may(), may(), may()], [true, true, true, false]);
  now = 999;
  assert.equal(may(), false);
  now = 1000;
  assert.deepEqual([may(), may(), may(), may()], [true, true, true, false], 'période suivante');
});

test('journal de diagnostic : plantages, collectes, taille bornée, rien de personnel', async () => {
  const dir = tmp(), log = new Log(dir);
  assert.equal(log.clean, true, 'première session');
  log.write(`échec dans ${path.join(os.homedir(), 'x')}\nsuite`);
  assert.match(log.read(), /^\S+Z échec dans .*~.x suite\n$/);
  assert.ok(!log.read().includes(os.homedir()));
  // Ligne écrite par une version qui masquait moins bien : nettoyée à la lecture
  fs.appendFileSync(path.join(dir, 'diagnostic.log'), '2026 C:\\Users\\JEANDU~1\\x\n');
  assert.ok(log.read().includes('C:\\Users\\~\\x') && !log.read().includes('JEANDU'));
  assert.equal(new Log(dir).clean, false, "pas d'arrêt normal");
  log.stop();
  assert.equal(new Log(dir).clean, true);
  for (let i = 0; i < 4000; i++) log.write('x'.repeat(100));
  assert.ok(log.read().length < 2 * 128 * 1024 + 1000);
  // Le moteur y note ses collectes : des nombres, aucun nom d'appareil
  const ps = fakePowerShell((p, line) => { if (line === 'collect') p.reply(snap([mouse, disk])); });
  const core = makeCore({ spawn: ps.spawn });
  core.start();
  await core.refresh();
  core.stop();
  assert.match(core.log.read(), /collecte : 2 appareils, 0 prises/);
  assert.ok(!core.log.read().includes('Souris'));
});

// Test réel : le vrai collecteur, lancé par le vrai PowerShell (CI Windows)
test('Windows : collecte réelle par worker.ps1', { skip: process.platform !== 'win32', timeout: 120000 }, async () => {
  const core = makeCore({ timeoutMs: 90000 });
  core.start();
  try {
    const s = await core.refresh();
    assert.ok(s.computer && s.computer.name, 'nom du PC');
    assert.ok(Array.isArray(s.devices) && Array.isArray(s.ports));
    assert.equal(typeof s.power.onAC, 'boolean');
    assert.equal(typeof s.power.laptop, 'boolean', 'portable ou PC fixe');
    // Deuxième collecte sur le même worker (types C# déjà compilés)
    const s2 = await core.refresh();
    assert.ok(s2.generatedAt);
    assert.ok(Array.isArray(s2.advice));
    assert.equal('keyboards' in s2 || 'wear' in s2.power, false, 'valeurs brutes gardées pour le moteur');
    assert.ok(core.settings.keyboards && typeof core.settings.keyboards === 'object', 'claviers présents retenus');
    // Éjection d'un appareil qui n'existe pas : Windows répond « introuvable » (CR_NO_SUCH_DEVNODE), sans rien éjecter
    core.snapshot = { ...s2, devices: [{ id: 'TEST', category: 'storage', eject: 'USB\\VID_0000&PID_0000\\PRIMAPORTS-TEST' }] };
    const r = await core.eject('TEST');
    assert.equal(r.ok, false);
    assert.equal(r.code, 13);
    // Débit en direct : le module réseau C# répond (toutes les connexions actives, compteurs croissants)
    const n1 = await core.netStats();
    assert.ok(Array.isArray(n1));
    for (const x of n1) assert.match(x.id, /^NET:\{[0-9A-F-]+\}$/);
    const n2 = await core.netStats();
    for (const x of n2) { const a = n1.find(y => y.id === x.id); if (a) assert.ok(x.rx >= a.rx && x.tx >= a.tx); }
    // Alimentation à l'instant (mesure de la consommation d'un écran) et sorties vidéo des écrans
    const pw = await core.powerNow();
    assert.equal(typeof pw.onAC, 'boolean');
    assert.equal(typeof pw.hasBattery, 'boolean');
    for (const d of s2.devices.filter(x => x.category === 'display' && x.output)) assert.match(d.output, /^[0-9a-f]{12}$/);
    for (const m of (s2.diagnostic.displays || []).map(x => x.mode).filter(Boolean)) assert.ok(m.w > 0 && m.maxHz >= m.hz, JSON.stringify(m));
    assert.match(core.log.read(), /collecte : \d+ appareils, \d+ prises/);
  } finally { core.stop(); }
});
