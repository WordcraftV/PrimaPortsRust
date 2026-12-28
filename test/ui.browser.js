// L'interface dans un vrai navigateur (Edge sous Windows, le moteur de WebView2), avec un faux moteur.
// Même fichier dans les versions Rust et Electron. Lancement : npm run test:ui
// (PRIMAPORTS_BROWSER : chemin d'un autre navigateur basé sur Chromium).
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');
const { pathToFileURL } = require('url');
const { chromium } = require('playwright-core');

const UI = path.join(__dirname, '..', 'ui');
const TAURI = fs.existsSync(path.join(UI, 'bridge.js')), PRODUCT = TAURI ? 'RustPorts' : 'PrimaPorts';
let browser;
test.before(async () => {
  const exe = process.env.PRIMAPORTS_BROWSER;
  browser = await chromium.launch(exe ? { executablePath: exe } : { channel: 'msedge' });
});
test.after(() => browser?.close());

// Faux moteur, exécuté dans la page avant l'interface
function fakeEngine([tauri, hostile]) {
  // Textes hostiles : chaque texte venu d'un appareil, du journal ou des réglages devient une balise s'il n'est pas protégé.
  // « texts » : ce qui s'affiche ; « all » : aussi les catégories, connexions et types que l'interface compare
  const BAD = `"'><img class="xss" src="x" onerror="window.__xss=1">`;
  const keep = new Set(['time', 'generatedAt', 'lang', 'langPref', ...(hostile === 'all' ? [] : ['type', 'category', 'connection', 'portType', 'kind', 'cause', 'wifiAccess'])]);
  const bad = v => typeof v === 'string' ? v + BAD
    : Array.isArray(v) ? v.map((x, i) => i === 0 && v.length === 2 && typeof x === 'string' ? x : bad(x))   // [« clé », valeur]
    : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, keep.has(k) ? x : bad(x)])) : v;
  const out = v => hostile ? bad(v) : v;
  const day = n => new Date(Date.now() - n * 864e5).toISOString();
  const T = window.__test = { calls: [], saved: [], net: 0, asked: false, screen: true, state: {}, drawW: 20, onAC: false, power: {}, advice: [], emit: {} };
  const snapshot = () => ({
    generatedAt: new Date().toISOString(), computer: { name: 'PC-DE-JEAN', maker: 'ACME', model: 'X1', os: 'Windows 11' },
    ports: [{ id: 'HUB|1', type: 'usb-c', usb3: true, seenMbps: 20000 }, { id: 'HUB|2', type: 'usb-a', usb3: true, deviceId: 'TEL', link: { name: 'Galaxy de Jean' } }],
    devices: [
      ...(T.screen ? [{ id: 'DISPLAY\\AOC\\1', category: 'display', name: 'Écran AOC', connection: 'dp', portType: 'dp', output: 'abc123', tags: [],
        info: [['model', 'AOC1'], ['mode', { w: 2560, h: 1440, hz: 60, maxHz: 144, nativeW: 2560, nativeH: 1440 }], ['input', 'USB‑C']] }] : []),
      { id: 'NET:{W}', category: 'network', name: 'Intel Wi-Fi', connection: 'wifi', portType: 'wifi', speedMbps: 800, tags: [], info: [['wifiAccess', T.asked ? 'denied' : 'ask']] },
      { id: 'TEL', category: 'phone', name: 'Galaxy de Jean', connection: 'usb', portRef: 'HUB|2', portType: 'usb-a', tags: [], info: [] },
    ],
    power: { onAC: T.onAC, hasBattery: true, laptop: true, batteryPercent: 80, usbW: 0, ...T.power },
    advice: [...T.advice, ...(T.screen ? [{ key: 'screen:DISPLAY\\AOC\\1', kind: 'screen', deviceId: 'DISPLAY\\AOC\\1', cause: 'hz', now: '60 Hz', best: '144 Hz' }] : [])],
  });
  const prefs = { notify: true, notifyPlug: true, notifyAdvice: true, advice: true, wifiDetails: false, keyboardAlert: true, shortcut: 'CommandOrControl+Alt+P', names: {}, muted: [], dismissed: [], outputs: { abc123: 'port:DISPARUE|9' } };
  const history = [
    { time: day(0), type: 'added', id: 'S', name: 'Souris', category: 'mouse', connection: 'usb', port: { type: 'usb-a', usb3: true } },
    { time: day(3), type: 'removed', id: 'TEL', name: 'Galaxy de Jean', alias: 'Tel de Jean', category: 'phone', connection: 'usb', port: { type: 'usb-c' } },
    { time: day(400), type: 'added', id: 'F', name: '=FORMULE()', category: 'storage', connection: 'usb', port: { type: 'usb-c' } },
  ];
  const engine = async (cmd, a) => {
    T.calls.push(cmd);
    switch (cmd) {
      case 'get_state': return out({ snapshot: snapshot(), history, prefs, openAtLogin: false, langPref: 'fr', lang: 'fr', version: '9.9.9', ...T.state });
      case 'refresh': T.push(); return snapshot();
      case 'net_stats': T.net += 125000; return [{ id: 'NET:{W}', rx: T.net, tx: 0, linkMbps: 800 }];
      case 'power_now': return { onAC: T.onAC, hasBattery: true, drawW: T.drawW };
      case 'set_pref':
        if (a.key === 'shortcut' && a.value === 'Alt+Shift+P') throw new Error('shortcut-taken');
        if (a.key === 'wifiDetails') T.asked = true;
        prefs[a.key] = a.value;
        return { ...prefs };
      case 'dismiss_advice': prefs.dismissed.push(a.key ?? a[0]); return { ...prefs };
      case 'save_file': T.saved.push(a); return 'C:\\' + a.name;
      case 'diagnostic_log': return '2026-01-01T00:00:00.000Z démarrage';
      default: return null;
    }
  };
  T.push = (events = [], more = {}) => T.emit.snapshot(out({ snapshot: snapshot(), events, ...more }));
  if (tauri) {
    window.__TAURI__ = { core: { invoke: engine }, event: { listen: async (n, f) => { T.emit[n] = x => f({ payload: x }); } } };
    return;
  }
  const named = { setPref: (key, value) => engine('set_pref', { key, value }), saveFile: (name, content) => engine('save_file', { name, content }), onSnapshot: f => { T.emit.snapshot = f; }, reportContentHeight() {} };
  const snake = k => k.replace(/[A-Z]/g, c => '_' + c.toLowerCase());
  window.primaports = new Proxy(named, { get: (o, k) => k in o ? o[k] : k === 'onMinimized' || k === 'windowAction' || k === 'setZoom' ? undefined : (...a) => engine(snake(k), a) });
}

async function open(t, hostile = '') {
  const context = await browser.newContext({ viewport: { width: 1100, height: 1200 }, locale: 'fr-FR' });
  const page = await context.newPage(), errors = [];
  t.after(() => context.close());
  page.on('pageerror', e => errors.push(e.message));
  // L'horloge d'abord : le faux moteur date ses événements avec elle, pas avec la vraie date du jour
  await page.clock.install({ time: new Date('2026-12-22T15:00:00') });
  await page.addInitScript(fakeEngine, [TAURI, hostile]);
  await page.goto(pathToFileURL(path.join(UI, 'index.html')).href);
  await page.locator('.dev').first().waitFor();
  page.done = () => assert.deepEqual(errors, [], 'aucune erreur dans la page');
  return page;
}
const device = (page, id) => page.locator(`.dev[data-id="${id.replace(/\\/g, '\\\\')}"]`);
const SCREEN = 'DISPLAY\\AOC\\1';

test('écran : affichage, entrée, conseil, prise disparue ; le focus reste en place après une analyse', async t => {
  const page = await open(t), d = device(page, SCREEN);
  assert.match(await d.locator('.facts').innerText(), /2560 × 1440 · 60 Hz/);
  assert.match(await page.locator('#advice').innerText(), /Écran AOC tourne à 60 Hz alors qu’il peut monter à 144 Hz/);
  await d.locator('.dev-main').click();
  assert.match(await d.locator('dl').innerText(), /Entrée utilisée par l’écran\s+USB‑C/);
  const select = d.locator('select');
  assert.equal(await select.locator('option:checked').innerText(), 'Une prise que Windows ne voit plus');
  await select.focus();
  await page.evaluate(() => window.__test.push());
  assert.equal(await page.evaluate(() => document.activeElement.tagName), 'SELECT');
  page.done();
});

test('débit : chaque seconde, sans rien annoncer au lecteur d’écran ; à l’arrêt quand la fenêtre est réduite', async t => {
  const page = await open(t);
  const chip = device(page, 'NET:{W}').locator('[data-live]');
  await page.clock.runFor(3000);
  assert.match(await chip.innerText(), /Mbit\/s/);
  assert.equal(await chip.evaluate(el => !!el.closest('[aria-live]')), false);
  const calls = () => page.evaluate(() => window.__test.calls.filter(c => c === 'net_stats').length);
  if (TAURI) {
    await page.evaluate(() => window.__test.emit.minimized(true));
    const before = await calls();
    await page.clock.runFor(5000);
    assert.equal(await calls(), before, 'plus aucun relevé');
    await page.evaluate(() => window.__test.emit.minimized(false));
    await page.clock.runFor(2000);
    assert.ok(await calls() > before);
  }
  page.done();
});

test('journal : dates, recherche, filtre, export', async t => {
  const page = await open(t), rows = page.locator('#history li');
  assert.deepEqual((await page.locator('#history time').allInnerTexts()).map(x => /^\d\d:\d\d$/.test(x)), [true, false, false]);
  assert.match(await page.locator('#history time').nth(1).innerText(), /^19 déc\.?, \d\d:\d\d$/);
  await page.locator('[data-log="added"]').click();
  assert.equal(await rows.count(), 2);
  await page.locator('#lq').fill('souris usb');
  assert.equal(await rows.count(), 1);
  await page.locator('#lq').fill('introuvable');
  assert.equal(await rows.innerText(), 'Aucun événement ne correspond.');
  await page.locator('#lq').fill('');
  await page.locator('[data-log="all"]').click();
  await page.locator('[data-export="log"]').click();
  await page.locator('#moreBtn').click();
  await page.locator('[data-anonymize]').click();
  await page.locator('[data-export="log"]').click();
  const [plain, anonymous] = await page.evaluate(() => window.__test.saved.map(x => x.content));
  assert.equal(plain.split('\r\n').length, 4);
  assert.match(plain, /"Tel de Jean"|"Galaxy de Jean"/);
  assert.match(plain, /"'=FORMULE\(\)"/, 'jamais de formule dans un tableur');
  assert.ok(!anonymous.includes('Jean'));
  page.done();
});

test('fichier de diagnostic : journal technique et état du PC, sans rien de personnel', async t => {
  const page = await open(t);
  await page.locator('#moreBtn').click();
  await page.locator('[data-diagnostic]').click();
  await page.waitForFunction(() => window.__test.saved.length === 1);
  const { name, content } = await page.evaluate(() => window.__test.saved[0]);
  assert.match(name, new RegExp(`^${PRODUCT.toLowerCase()}-diagnostic-.*\\.txt$`));
  assert.match(content, new RegExp(`Diagnostic de ${PRODUCT} 9\\.9\\.9`));
  assert.match(content, /démarrage/);
  assert.match(content, /"nativeW": 2560/);
  assert.ok(!/jean/i.test(content));
  page.done();
});

test('Wi‑Fi : la localisation n’est demandée que sur un clic, et un refus est expliqué', async t => {
  const page = await open(t), d = device(page, 'NET:{W}');
  await d.locator('.dev-main').click();
  await page.clock.runFor(3000);
  assert.equal(await page.evaluate(() => window.__test.asked), false);
  await d.locator('[data-wifi]').click();
  await page.clock.runFor(7000);
  assert.match(await d.locator('dl').innerText(), /refusés par Windows/);
  assert.equal(await d.locator('[data-wifi]').count(), 0);
  page.done();
});

test('raccourci déjà pris : le précédent reste choisi', async t => {
  const page = await open(t);
  await page.keyboard.press('Control+,');
  await page.locator('[data-shortcut="Alt+Shift+P"]').click();
  await page.locator('#shortcutError:not([hidden])').waitFor();
  assert.equal(await page.locator('[data-shortcut][aria-checked="true"]').getAttribute('data-shortcut'), 'CommandOrControl+Alt+P');
  page.done();
});

// Réponses propres au Mac
if (TAURI) test('Mac : ses boutons de fenêtre, touche ⌘, prises placées d’office, MagSafe, consommation mesurée', async t => {
  const page = await open(t);
  assert.equal(await page.locator('.winctl').isVisible(), true, 'boutons dessinés par l’interface sous Windows');
  await page.evaluate(() => {
    const T = window.__test;
    Object.assign(T.state, { os: 'macos', misplaced: true });
    Object.assign(T.power, { onAC: true, charging: true, chargeW: 15.3, loadW: 9.1, chargerW: 35, chargerSeenW: 35 });
    const mac = snap => ({
      ...snap, ports: [
        { id: 'mac|USB-C@1', type: 'usb-c', usb3: true, thunderbolt: true, n: 1, place: 'left-front' }, { id: 'mac|USB-C@2', type: 'usb-c', usb3: true, thunderbolt: true, n: 2, place: 'left-back', deviceId: 'TEL' },
        { id: 'mac|MagSafe 3@1', type: 'magsafe', deviceId: 'POWER:AC' }, { id: 'mac|SD Card@1', type: 'sd' }],
      devices: [{ id: 'TEL', category: 'phone', name: 'iPhone', connection: 'usb', portRef: 'mac|USB-C@2', portType: 'usb-c', tags: [], info: [] },
        { id: 'POWER:AC', category: 'power', nameKey: 'charger', connection: 'ac', portRef: 'mac|MagSafe 3@1', portType: 'magsafe', watts: 15.3, tags: [], info: [] }], advice: [],
    });
    T.emit.snapshot2 = () => T.emit.snapshot({ snapshot: mac(state.snap), events: [] });
    return load().then(T.emit.snapshot2);
  });
  assert.equal(await page.locator('.winctl').isVisible(), false, 'le Mac a les siens');
  const bar = () => page.locator('.bar-in').evaluate(el => [parseFloat(getComputedStyle(el).paddingLeft), el.offsetHeight]);
  assert.deepEqual(await bar(), [94, 60], 'place laissée à ses boutons');
  await page.evaluate(() => noteZoom(0.8));   // interface réduite : ses boutons gardent leur taille, la barre aussi
  assert.deepEqual((await bar()).map(v => Math.round(v * 0.8)), [94, 60]);
  await page.evaluate(() => noteZoom(1));
  await page.evaluate(() => window.__test.emit.fullscreen(true));
  assert.equal(await page.locator('.bar-in').evaluate(el => getComputedStyle(el).paddingLeft), '24px', 'plein écran : le Mac les masque');
  assert.equal(await page.locator('[data-find-key]').innerText(), '⌘K');
  assert.match(await page.locator('#toasts').innerText(), /Rangez RustPorts dans Applications/);
  assert.match(await page.locator('#sockets').innerText(), /USB‑C à gauche, vers l’écran[^]*MagSafe\s+15,3 W vers la batterie/);
  assert.equal(await page.locator('#portsSummary').innerText(), '1 prise USB utilisée sur 2', 'ni MagSafe, ni la carte SD');
  assert.match(await page.locator('#power').innerText(), /^24\s*W[^]*Consommation\s+9,1 W\s+mesuré à l’instant par le Mac/);
  await page.locator('[data-view="map"]').click();
  assert.deepEqual(await page.locator('.side.left .pchip').evaluateAll(l => l.map(x => x.dataset.key)), ['mac|USB-C@2', 'mac|USB-C@1'], 'de l’écran vers l’utilisateur');
  await page.keyboard.press('Meta+k');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'q');
  await page.evaluate(() => window.__test.emit.settings());
  const settings = await page.locator('#stylePanel').innerText();
  assert.match(settings, /Lancer à l’ouverture de session/);
  assert.match(settings, /Quand la fenêtre est cachée/);
  await page.evaluate(() => window.__test.emit['notify-blocked'](true));   // notifications refusées dans macOS
  assert.match(await page.locator('#stylePanel').innerText(), /Bloquées par macOS\. Autorisez RustPorts dans Réglages Système → Notifications/);
  assert.match(settings, /⌥⌘P\s+⇧⌘P\s+⌥⇧P/);
  assert.ok(!/Windows|\bPC\b/.test(settings), settings);
  page.done();
});

// Réponses propres à Linux, données par le moteur au chargement de la page
if (TAURI) test('Linux : textes, chargeur annoncé, prises sans forme connue, raccourci Wayland, Quitter', async t => {
  const page = await open(t);
  assert.equal(await page.locator('[data-quit]').isHidden(), true, 'sous Windows, « Quitter » est dans le menu de l’icône');
  await page.evaluate(() => {
    const T = window.__test;
    Object.assign(T.state, { os: 'linux', shortcutCommand: 'RustPorts' });
    Object.assign(T.power, { onAC: true, chargerW: 65, chargerSeenW: 65 });
    return load();
  });
  const power = page.locator('#power');
  assert.match(await power.innerText(), /65 W max\s+annoncés par le chargeur/);
  assert.equal(await power.locator('[data-edit-charger]').count(), 0, 'rien à indiquer');
  await page.evaluate(() => { window.__test.power.chargerW = 45; window.__test.push(); });
  assert.equal(await power.locator('[data-edit-charger]').count(), 1, 'valeur choisie par l’utilisateur : modifiable');
  await page.evaluate(() => { Object.assign(window.__test.power, { hasBattery: false }); window.__test.push(); });
  assert.match(await power.innerText(), /pas de batterie : Linux ne peut pas mesurer/);
  await page.locator('#moreBtn').click();
  await page.locator('[data-quit]').click();
  assert.equal(await page.evaluate(() => window.__test.calls.filter(c => c === 'quit').length), 1);
  await page.keyboard.press('Escape');
  await page.keyboard.press('Control+,');
  const settings = await page.locator('#stylePanel').innerText();
  assert.match(settings, /Wayland[^]*avec cette commande : RustPorts/);
  assert.match(settings, /Lancer au démarrage du PC/);
  assert.equal(await page.locator('[data-shortcut-toggle]').count(), 0);
  assert.ok(!(await page.locator('body').innerText()).includes('Windows'));
  assert.equal(await page.evaluate(() => L.portLabel({ type: 'usb', usb3: true, n: 2 })), 'USB 3 n°2');
  page.done();
});

test('mesure d’un écran : résultat juste, et jamais bloquée si la batterie ne répond plus', async t => {
  for (const [without, expected] of [[14, /environ 6 W/], [null, /mesure impossible/]]) {
    const page = await open(t), d = device(page, SCREEN), text = page.locator('.me-text');
    const wait = async s => { for (let i = 0; i < s; i++) await page.clock.runFor(1000); };
    await d.locator('.dev-main').click();
    await d.locator('[data-measure]').click();
    await wait(45);
    assert.match(await text.innerText(), /Débranchez maintenant l’écran/);
    await page.evaluate(w => { window.__test.screen = false; window.__test.drawW = w; window.__test.push(); }, without);
    await wait(without ? 45 : 110);
    assert.match(await text.innerText(), expected);
    page.done();
  }
});

// Conseils passagers, tels que le moteur les envoie : l'appareil peut être absent de l'instantané
const LOOSE = { key: 'loose:CLE', kind: 'loose', deviceId: 'CLE', cause: 'cable', count: 3, device: { name: 'Clé de Jean', nameKey: null, category: 'storage', connection: 'usb' } };
const KEYBOARD = { key: 'keyboard:TEL', kind: 'keyboard', deviceId: 'TEL', portRef: 'HUB|2', device: { name: 'Galaxy de Jean', nameKey: null, category: 'phone', connection: 'usb' } };
const CHARGER = { key: 'charger:weak', kind: 'charger', deviceId: 'POWER:AC', watts: 6.2 };

test('alimentation : santé de la batterie, et chargeur qui ne suffit pas', async t => {
  const page = await open(t), power = page.locator('#power');
  assert.ok(!(await power.innerText()).includes('Santé'), 'rien à dire quand la batterie ne le dit pas');
  await page.evaluate(() => { Object.assign(window.__test.power, { healthPercent: 87, cycles: 312 }); window.__test.push(); });
  assert.match(await power.innerText(), /Santé\s+87 % · bonne\s+de la capacité d’origine\s+Cycles de charge\s+312/);
  await page.evaluate(() => { Object.assign(window.__test.power, { healthPercent: undefined, cycles: 1, onAC: true, drainW: 6.2, pcEstimateW: 30, chargerW: 30 }); window.__test.push(); });
  const text = await power.innerText();
  assert.ok(!text.includes('Santé') && /Cycles de charge\s+1\b/.test(text), 'chaque valeur seulement si la batterie la donne');
  assert.match(text, /≈ 24\s*W\s*sur 30 W/, 'le chargeur ne fournit que ce que la batterie ne donne pas');
  assert.match(text, /La batterie en fournit 6,2 W/);
  assert.match(text, /Recharge batterie\s+La batterie se vide de 6,2 W/);
  await page.evaluate(a => { window.__test.advice = [a]; window.__test.push([], { alerts: [a] }); }, CHARGER);
  assert.match(await page.locator('.toast').innerText(), /Chargeur trop faible\s+La batterie se vide de 6,2 W/);
  assert.match(await page.locator('#advice').innerText(), /environ 6,2 W alors que le PC est branché/);
  page.done();
});

if (TAURI) test('PC fixe : jamais question de chargeur, avec ou sans onduleur', async t => {
  const page = await open(t), power = page.locator('#power');
  const show = p => page.evaluate(p => { Object.assign(window.__test.power, p); window.__test.push(); }, p);
  await show({ laptop: false, hasBattery: false, onAC: true });
  assert.match(await power.innerText(), /Ce PC n’a pas de batterie/);
  // Onduleur USB : le système le présente comme une batterie
  await show({ hasBattery: true, batteryPercent: 100 });
  let text = await power.innerText();
  assert.match(text, /Ce PC fixe est sur onduleur[^]*Batterie\s+100 %/);
  assert.ok(!/chargeur|recharge/i.test(text), text);
  await show({ onAC: false, drawW: 142, batteryPercent: 93 });   // coupure de courant
  text = await power.innerText();
  assert.match(text, /142\s*W/);
  assert.ok(!/chargeur/i.test(text), text);
  page.done();
});

test('appareil qui se déconnecte sans arrêt : une seule bulle, un conseil, un journal lisible', async t => {
  const page = await open(t), toasts = page.locator('.toast'), advice = page.locator('#advice');
  const event = (type, more) => ({ time: new Date('2026-12-22T15:00:00').toISOString(), type, id: 'CLE', name: 'Clé de Jean', category: 'storage', connection: 'usb', port: { type: 'usb-a', usb3: true }, ...more });
  const quiet = { quiet: true, flap: 1 };
  await page.evaluate(([a, e, history]) => { window.__test.advice = [a]; window.__test.push([e], { alerts: [a], history }); },
    [LOOSE, event('added', quiet), [event('added', quiet), event('loose', { quiet: true }), event('removed')]]);
  assert.equal(await toasts.count(), 1);
  assert.match(await toasts.innerText(), /Déconnexions à répétition\s+Clé de Jean/);
  assert.match(await advice.innerText(), /Clé de Jean : 3 déconnexions en dix minutes/);
  assert.deepEqual((await page.locator('#history li').allInnerTexts()).map(x => x.split('\n').filter(Boolean)[1]), ['Branché · USB‑A 3', 'Déconnexions à répétition · USB‑A 3', 'Débranché · USB‑A 3']);
  await page.evaluate(([a, e]) => { window.__test.advice = [{ ...a, count: 4 }]; window.__test.push([e]); }, [LOOSE, event('removed', quiet)]);
  assert.equal(await toasts.count(), 1, 'ni bulle à chaque fois');
  assert.match(await advice.innerText(), /4 déconnexions/);
  await page.locator('[data-dismiss^="loose:"]').click();
  assert.ok(!(await advice.innerText()).includes('déconnexions'));
  page.done();
});

test('nouveau clavier : annoncé une fois, réglable, indépendant des conseils', async t => {
  const page = await open(t), advice = page.locator('#advice');
  const plug = { time: new Date('2026-12-22T15:00:00').toISOString(), type: 'added', id: 'TEL', name: 'Galaxy de Jean', category: 'phone', connection: 'usb', port: { type: 'usb-a', usb3: true } };
  await page.evaluate(([a, e]) => { window.__test.advice = [a]; window.__test.push([e], { alerts: [a] }); }, [KEYBOARD, plug]);
  assert.deepEqual((await page.locator('.toast').allInnerTexts()).map(x => x.replace(/\s+/g, ' ').trim()), ['Nouveau clavier Galaxy de Jean'], 'une bulle, pas deux');
  assert.match(await advice.innerText(), /Galaxy de Jean se présente comme un clavier et n’avait jamais été branché ici/);
  assert.equal(await device(page, 'TEL').locator('.facts .warn').count(), 1);
  await page.keyboard.press('Control+,');
  const toggle = page.locator('[data-pref="keyboardAlert"]');
  assert.equal(await toggle.getAttribute('aria-checked'), 'true');
  await page.locator('[data-pref="advice"]').click();
  assert.match(await advice.innerText(), /^\s*Nouveau clavier/, 'les autres conseils sont coupés, pas celui-ci');
  await toggle.click();
  assert.equal(await advice.isHidden(), true);
  page.done();
});

if (TAURI) test('fenêtre fermée puis rouverte : la croix ne reste pas allumée', async t => {
  const page = await open(t);
  const close = page.locator('[data-win="close"]');
  const look = () => close.evaluate(b => [getComputedStyle(b).backgroundColor, b.title !== '']);
  await close.hover();
  assert.deepEqual(await look(), ['rgb(196, 43, 28)', true]);
  await close.click();
  assert.deepEqual(await look(), ['rgba(0, 0, 0, 0)', false]);
  await page.waitForTimeout(600);
  // Le moteur web, qui croit la souris au même endroit, simule un mouvement sur place : la croix reste éteinte
  const { x, y, width, height } = await close.boundingBox();
  await page.mouse.move(x + width / 2, y + height / 2);
  assert.deepEqual(await look(), ['rgba(0, 0, 0, 0)', false]);
  await page.mouse.move(x + 5, y + 5);
  assert.deepEqual(await look(), ['rgb(196, 43, 28)', true], 'vrai mouvement');
  page.done();
});

test('fenêtre étroite : aucun bouton de la barre n’en recouvre un autre', async t => {
  const page = await open(t);
  for (const width of [420, 560, 561, 700]) {
    await page.setViewportSize({ width, height: 700 });
    const overlap = await page.evaluate(() => {
      const b = [...document.querySelectorAll('.bar button, #live')].filter(e => e.offsetParent && !e.closest('[hidden]') && getComputedStyle(e).visibility === 'visible').map(e => [e.id || e.dataset.win, e.getBoundingClientRect()]);
      return b.flatMap(([a, x], i) => b.slice(i + 1).filter(([, y]) => x.right > y.left + 1 && y.right > x.left + 1).map(([c]) => `${a} / ${c}`));
    });
    assert.deepEqual(overlap, [], `à ${width} px`);
    // Version Electron : Windows dessine ses boutons sur les 138 pixels de droite
    const right = await page.evaluate(() => Math.max(...[...document.querySelectorAll('.tools button')].filter(e => e.offsetParent).map(e => e.getBoundingClientRect().right)));
    assert.ok(right <= width - 110, `à ${width} px : ${right}`);
  }
  page.done();
});

test('textes hostiles (nom d’appareil, volume, Wi‑Fi, journal…) : affichés tels quels, jamais interprétés', async t => {
  for (const hostile of ['texts', 'all']) {
    const page = await open(t, hostile);
    const click = sel => page.evaluate(s => { for (const e of document.querySelectorAll(s)) e.click(); }, sel);
    const check = async where => assert.equal(await page.evaluate(() => document.querySelectorAll('.xss, [onerror]').length + (window.__xss || 0)), 0, `${hostile} : ${where}`);
    await check('liste');
    assert.ok((await page.locator('#devices').innerText()).includes('class="xss"'), 'le texte hostile est bien affiché');
    await click('.dev-main');
    await page.clock.runFor(3000);
    await check('fiches');
    await page.evaluate(list => {
      window.__test.advice = list;
      const e = { time: new Date().toISOString(), type: 'added', id: 'S', name: 'Souris', category: 'mouse', connection: 'usb', port: { type: 'usb-c' } };
      window.__test.push([e], { alerts: list, history: [e, { ...e, type: 'loose' }] });
    }, [LOOSE, KEYBOARD, CHARGER]);
    assert.ok(await page.locator('.toast').count() >= 3, 'alertes et branchement affichés');
    await check('bulles et conseils');
    await page.evaluate(() => document.querySelector('[data-rename]').click());
    await check('renommage');
    await click('[data-view="map"]');
    await click('#mapEditBtn');
    await check('schéma');
    await page.evaluate(() => document.querySelector('[data-measure]')?.click());
    await page.clock.runFor(2000);
    await check('mesure');
    await page.keyboard.press('Escape');
    await click('[data-settings]');
    await check('paramètres');
    await click('[data-log="removed"]');
    await check('journal');
    page.done();
  }
});
