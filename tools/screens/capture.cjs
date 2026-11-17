#!/usr/bin/env node
/*
 * Captures de référence des écrans de l'app (docs/DESIGN.md §3, étape 2) : accueil, choix
 * d'itinéraire, liste ouverte, guidage, en jour et en nuit, au format téléphone (390 × 844, ×2).
 *
 *   npm run screens                     → build/test-output/screens/{jour,nuit}-*.png
 *   node tools/screens/capture.cjs out/  → autre dossier
 *
 * Lance son propre aperçu (tools/preview/serve.cjs, pont natif simulé, trajets de fixture) sur un
 * port libre. Jour et nuit tournent en parallèle (deux onglets Chrome sans affichage) ; chaque écran
 * attend que la carte soit dessinée (tuiles chargées) au lieu de pauses fixes. Chrome : HC_CHROME
 * ou /usr/bin/google-chrome. Les tuiles viennent d'OpenFreeMap : réseau requis.
 */
'use strict';
const { spawn } = require('child_process');
const fs = require('fs');
const net = require('net');
const path = require('path');
const { chromium } = require('playwright');

const root = path.resolve(__dirname, '../..');
const out = path.resolve(process.argv[2] || path.join(root, 'build/test-output/screens'));
const chrome = process.env.HC_CHROME || '/usr/bin/google-chrome';

function freePort() {
  return new Promise((resolve) => {
    const s = net.createServer().listen(0, '127.0.0.1', () => {
      const { port } = s.address();
      s.close(() => resolve(port));
    });
  });
}

// La carte est prête quand MapLibre a fini de charger les tuiles visibles (plafond de 20 s). En guidage la
// caméra bouge à chaque position : `loaded()` ne redevient jamais vrai, seules les tuiles comptent.
async function mapIdle(page, moving = false) {
  await page.waitForFunction((still) => typeof map !== 'undefined' && (!still || map.m?.loaded?.()) && map.m?.areTilesLoaded(), !moving, {
    timeout: 20000,
    polling: 200,
  });
  await page.waitForTimeout(300); // une image de plus pour les fondus
}

async function screens(browser, base, theme) {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2 });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript((t) => localStorage.setItem('hc.appearance', JSON.stringify(t)), theme === 'nuit' ? 'night' : 'day');
  await page.goto(base);
  await page.waitForFunction(() => typeof window.calculate === 'function');
  await mapIdle(page);
  const shot = (name) => page.screenshot({ path: path.join(out, `${theme}-${name}.png`) });
  await shot('1-accueil');
  await page.evaluate(async () => {
    endpoints.origin = { lat: 43.318236, lon: -0.356401, label: 'Pau · Place Royale' };
    endpoints.destination = { lat: 43.4929, lon: -1.4748, label: 'Bayonne · Centre' };
    await calculate();
  });
  await mapIdle(page);
  await shot('2-choix');
  await page.evaluate(() => window.setRouteSheetState?.(true));
  await page.waitForTimeout(500); // animation du panneau
  await shot('3-choix-ouvert');
  await page.evaluate(() => document.getElementById('demo').click());
  // Quelques positions simulées pour que la caméra de guidage se place.
  await page.waitForFunction(() => typeof trace !== 'undefined' && trace?.points?.length >= 4, null, { timeout: 20000 });
  await mapIdle(page, true);
  await shot('4-guidage');
  await page.close();
  return errors;
}

(async () => {
  fs.mkdirSync(out, { recursive: true });
  const port = await freePort();
  const server = spawn(process.execPath, [path.join(root, 'tools/preview/serve.cjs'), String(port)], {
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  await new Promise((resolve) => server.stdout.on('data', (d) => /Aperçu/.test(d) && resolve()));
  const browser = await chromium.launch({
    executablePath: chrome,
    args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
  });
  const started = Date.now();
  try {
    const results = await Promise.all(['jour', 'nuit'].map((t) => screens(browser, `http://127.0.0.1:${port}/`, t)));
    const errors = results.flat();
    console.log(`Captures dans ${path.relative(root, out)} (${((Date.now() - started) / 1000).toFixed(0)} s)`);
    if (errors.length) {
      console.error('Erreurs JavaScript :\n' + errors.join('\n'));
      process.exitCode = 1;
    }
  } finally {
    await browser.close();
    server.kill();
  }
})().catch((e) => {
  console.error(e.message);
  process.exit(1);
});
