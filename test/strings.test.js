'use strict';
// Les textes du menu de l'icône et des notifications (écrits en Rust) restent identiques à ceux de l'interface.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');
const I18N = require('../ui/i18n');

test('textes Rust identiques à ui/i18n.js', () => {
  const src = fs.readFileSync(path.join(__dirname, '..', 'crates', 'core', 'src', 'text.rs'), 'utf8');
  const table = src.slice(src.indexOf('pub const STRINGS'), src.indexOf('];'));
  const rows = [...table.matchAll(/\("([^"]+)",\s*("(?:[^"\\]|\\.)*"),\s*("(?:[^"\\]|\\.)*")\)/g)];
  assert.ok(rows.length >= 25, `${rows.length} textes trouvés`);
  for (const [, key, f, e] of rows) {
    const [base, os = 'windows'] = key.split('@');
    const named = s => JSON.parse(s).replaceAll('{product}', I18N.product).replaceAll('{os}', { linux: 'Linux', macos: 'macOS' }[os] || 'Windows').replace(os === 'macos' ? /\bPC\b/g : /$^/, 'Mac');
    assert.equal(named(f), I18N.create('fr', os).t(base), `fr : ${key}`);
    assert.equal(named(e), I18N.create('en', os).t(base), `en : ${key}`);
  }
  // Un texte propre à Linux ou au Mac dans l'interface l'est aussi dans le menu et les notifications
  const rust = new Set(rows.map(r => r[1]));
  for (const key of I18N.keys('fr').filter(k => /@(linux|macos)$/.test(k) && rust.has(k.split('@')[0]))) assert.ok(rust.has(key), `${key} manque dans text.rs`);
});

test('aucun texte ne parle de Windows sous Linux', () => {
  for (const lang of I18N.languages) {
    const L = I18N.create(lang, 'linux');
    assert.deepEqual(I18N.keys(lang).filter(k => /Windows/.test(String(L.t(k)))), [], lang);
    for (const k of I18N.keys(lang).filter(k => k.endsWith('@linux'))) assert.ok(I18N.keys(lang).includes(k.split('@')[0]), `${k} : texte de base absent`);
  }
});

test('sur Mac, aucun texte ne parle de Windows ni de PC', () => {
  for (const lang of I18N.languages) {
    const L = I18N.create(lang, 'macos');
    // Textes qui n'y sont jamais affichés : dossier et ancienne version de Windows, bureaux Linux sans icône, boutons dessinés
    const elsewhere = ['start.former', 'win.close', 'notif.stillRunningNoTray', 'set.shortcut.none'];
    const wrong = I18N.keys(lang).filter(k => !k.includes('@') && !elsewhere.includes(k) && /Windows|\bPC\b|horloge|zone de notification|barre des tâches|notification area|taskbar|system tray|next to the clock|Paramètres →/.test(String(L.t(k))));
    assert.deepEqual(wrong, [], lang);
    for (const k of I18N.keys(lang).filter(k => k.endsWith('@macos'))) assert.ok(I18N.keys(lang).includes(k.split('@')[0]), `${k} : texte de base absent`);
  }
  assert.equal(I18N.create('fr', 'macos').portLabel({ type: 'usb-c', n: 1, place: 'left-back' }), 'USB‑C à gauche, vers l’écran');
  assert.equal(I18N.create('fr', 'macos').portLabel({ type: 'usb-c', n: 2, place: 'inconnu' }), 'USB‑C n°2');
  assert.equal(I18N.create('fr', 'macos').portLabel({ type: 'usb-c', n: 3, place: 'back-left' }), 'USB‑C à l’arrière, à gauche');
});

test('le nom de l’application est le même partout', () => {
  const read = (...p) => fs.readFileSync(path.join(__dirname, '..', ...p), 'utf8');
  const name = I18N.product, conf = JSON.parse(read('src-tauri', 'tauri.conf.json'));
  assert.equal(conf.productName, name);
  assert.ok(conf.identifier.endsWith('.' + name.toLowerCase()), conf.identifier);
  assert.equal(JSON.parse(read('package.json')).productName, name);
  assert.ok(read('crates', 'core', 'src', 'lib.rs').includes(`PRODUCT: &str = "${name}"`));
  assert.match(read('src-tauri', 'Cargo.toml'), new RegExp(`\\[\\[bin\\]\\]\\s+name = "${name}"`));   // \s : fins de ligne de Windows comprises
  const html = read('ui', 'index.html');
  assert.ok(html.includes(`<title>${name}</title>`) && html.includes(`<strong>${name}</strong>`));
  // Dans les textes affichés, seul le nom de l’ancienne version reste écrit en toutes lettres
  for (const lang of I18N.languages) {
    const L = I18N.create(lang);
    for (const k of I18N.keys(lang).filter(k => k !== 'start.former')) assert.doesNotMatch(String(L.t(k)), /PrimaPorts|\{product\}/, `${lang} : ${k}`);
  }
});
