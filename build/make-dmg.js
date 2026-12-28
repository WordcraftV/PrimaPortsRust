// Dessine le fond de la fenêtre du .dmg : node build/make-dmg.js (demande Chromium : PRIMAPORTS_BROWSER, ou celui de Playwright)
'use strict';
const path = require('path');
const { pathToFileURL } = require('url');
const zlib = require('zlib');
const fs = require('fs');

(async () => {
  const exe = process.env.PRIMAPORTS_BROWSER;
  const { chromium } = require('playwright-core');
  const browser = await chromium.launch(exe ? { executablePath: exe } : { channel: 'msedge' });
  const page = await browser.newPage({ viewport: { width: 660, height: 420 }, deviceScaleFactor: 2 });
  await page.goto(pathToFileURL(path.join(__dirname, 'dmg.html')).href);
  await page.evaluate(() => document.fonts.ready);
  const png = await page.screenshot();
  await browser.close();
  // 144 points par pouce : le Finder l'affiche alors à sa taille, en double définition
  const density = Buffer.alloc(13);
  density.write('pHYs', 0, 'latin1'); density.writeUInt32BE(5669, 4); density.writeUInt32BE(5669, 8); density[12] = 1;
  const chunk = Buffer.concat([Buffer.from([0, 0, 0, 9]), density, Buffer.alloc(4)]);
  chunk.writeUInt32BE(zlib.crc32(density), 17);
  fs.writeFileSync(path.join(__dirname, '..', 'src-tauri', 'macos', 'dmg.png'), Buffer.concat([png.subarray(0, 33), chunk, png.subarray(33)]));
})();
