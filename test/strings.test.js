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
  const fr = I18N.create('fr'), en = I18N.create('en'), named = s => JSON.parse(s).replaceAll('{product}', I18N.product);
  for (const [, key, f, e] of rows) {
    assert.equal(named(f), fr.t(key), `fr : ${key}`);
    assert.equal(named(e), en.t(key), `en : ${key}`);
  }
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
