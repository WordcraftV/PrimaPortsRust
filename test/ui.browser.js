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
const TAURI = fs.existsSync(path.join(UI, 'bridge.js'));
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
  const T = window.__test = { calls: [], saved: [], net: 0, asked: false, screen: true, drawW: 20, onAC: false, emit: {} };
  const snapshot = () => ({
    generatedAt: new Date().toISOString(), computer: { name: 'PC-DE-JEAN', maker: 'ACME', model: 'X1', os: 'Windows 11' },
    ports: [{ id: 'HUB|1', type: 'usb-c', usb3: true, seenMbps: 20000 }, { id: 'HUB|2', type: 'usb-a', usb3: true, deviceId: 'TEL', link: { name: 'Galaxy de Jean' } }],
    devices: [
      ...(T.screen ? [{ id: 'DISPLAY\\AOC\\1', category: 'display', name: 'Écran AOC', connection: 'dp', portType: 'dp', output: 'abc123', tags: [],
        info: [['model', 'AOC1'], ['mode', { w: 2560, h: 1440, hz: 60, maxHz: 144, nativeW: 2560, nativeH: 1440 }], ['input', 'USB‑C']] }] : []),
      { id: 'NET:{W}', category: 'network', name: 'Intel Wi-Fi', connection: 'wifi', portType: 'wifi', speedMbps: 800, tags: [], info: [['wifiAccess', T.asked ? 'denied' : 'ask']] },
      { id: 'TEL', category: 'phone', name: 'Galaxy de Jean', connection: 'usb', portRef: 'HUB|2', portType: 'usb-a', tags: [], info: [] },
    ],
    power: { onAC: T.onAC, hasBattery: true, laptop: true, batteryPercent: 80, usbW: 0 },
    advice: T.screen ? [{ key: 'screen:DISPLAY\\AOC\\1', kind: 'screen', deviceId: 'DISPLAY\\AOC\\1', cause: 'hz', now: '60 Hz', best: '144 Hz' }] : [],
  });
  const prefs = { notify: true, notifyPlug: true, notifyAdvice: true, advice: true, wifiDetails: false, shortcut: 'CommandOrControl+Alt+P', names: {}, muted: [], dismissed: [], outputs: { abc123: 'port:DISPARUE|9' } };
  const history = [
    { time: day(0), type: 'added', id: 'S', name: 'Souris', category: 'mouse', connection: 'usb', port: { type: 'usb-a', usb3: true } },
    { time: day(3), type: 'removed', id: 'TEL', name: 'Galaxy de Jean', alias: 'Tel de Jean', category: 'phone', connection: 'usb', port: { type: 'usb-c' } },
    { time: day(400), type: 'added', id: 'F', name: '=FORMULE()', category: 'storage', connection: 'usb', port: { type: 'usb-c' } },
  ];
  const engine = async (cmd, a) => {
    T.calls.push(cmd);
    switch (cmd) {
      case 'get_state': return out({ snapshot: snapshot(), history, prefs, openAtLogin: false, langPref: 'fr', lang: 'fr', version: '9.9.9' });
      case 'refresh': T.push(); return snapshot();
      case 'net_stats': T.net += 125000; return [{ id: 'NET:{W}', rx: T.net, tx: 0, linkMbps: 800 }];
      case 'power_now': return { onAC: T.onAC, hasBattery: true, drawW: T.drawW };
      case 'set_pref':
        if (a.key === 'shortcut' && a.value === 'Alt+Shift+P') throw new Error('shortcut-taken');
        if (a.key === 'wifiDetails') T.asked = true;
        prefs[a.key] = a.value;
        return { ...prefs };
      case 'save_file': T.saved.push(a); return 'C:\\' + a.name;
      case 'diagnostic_log': return '2026-01-01T00:00:00.000Z démarrage';
      default: return null;
    }
  };
  T.push = (events = []) => T.emit.snapshot(out({ snapshot: snapshot(), events }));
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
  assert.match(name, /^primaports-diagnostic-.*\.txt$/);
  assert.match(content, /Diagnostic de PrimaPorts 9\.9\.9/);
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
    await page.evaluate(() => window.__test.push([{ time: new Date().toISOString(), type: 'added', id: 'TEL', name: 'Galaxy', category: 'phone', connection: 'usb', port: { type: 'usb-c' } }]));
    await check('bulle de branchement');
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
