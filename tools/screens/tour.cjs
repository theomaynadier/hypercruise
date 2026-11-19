#!/usr/bin/env node
/*
 * Visite complète de l'interface, en jour et en nuit, au format téléphone (390 × 844, ×2) : tous les
 * panneaux et dialogues accessibles, pour comparer l'app à la maquette (`lab/maquettes/hc-2027/`).
 *
 *   npm run tour                     → build/test-output/tour/{jour,nuit}-NN-nom.png
 *   node tools/screens/tour.cjs out/  → autre dossier
 *
 * Même aperçu que `npm run screens` (pont natif simulé, trajets de fixture). L'historique et le bilan
 * sont remplis par quelques trajets fictifs écrits dans le stockage local de l'onglet (jamais dans l'app).
 * Les dialogues longs sont capturés en plusieurs vues (défilement). Réseau requis (tuiles).
 */
'use strict';
const { spawn } = require('child_process');
const fs = require('fs');
const net = require('net');
const path = require('path');
const { chromium } = require('playwright');

const root = path.resolve(__dirname, '../..');
const out = path.resolve(process.argv[2] || path.join(root, 'build/test-output/tour'));
const chrome = process.env.HC_CHROME || '/usr/bin/google-chrome';

function freePort() {
  return new Promise((resolve) => {
    const s = net.createServer().listen(0, '127.0.0.1', () => {
      const { port } = s.address();
      s.close(() => resolve(port));
    });
  });
}

async function mapIdle(page, moving = false) {
  await page
    .waitForFunction(
      (still) => typeof map !== 'undefined' && (!still || map.m?.loaded?.()) && map.m?.areTilesLoaded(),
      !moving,
      { timeout: 20000, polling: 200 },
    )
    .catch(() => {});
  await page.waitForTimeout(300);
}

// Trajets fictifs pour le bilan et l'historique (démonstration de l'interface seulement).
function sampleTrips() {
  const day = 86400000,
    now = Date.now();
  const where = {
    'Tarbes': [43.2328, 0.0781],
    'Bayonne · Centre': [43.4929, -1.4748],
    'Lourdes': [43.0947, -0.0459],
  };
  const trip = (n, label, km, saving, available = true) => ({
    id: 'tour-' + n,
    at: new Date(now - n * day).toISOString(),
    label,
    destination: {
      lat: where[label.split(' → ')[1]][0],
      lon: where[label.split(' → ')[1]][1],
      label: label.split(' → ')[1],
    },
    km,
    saving,
    savingAvailable: available,
  });
  return [
    trip(6, 'Pau → Tarbes', 42, 2.1),
    trip(3, 'Pau → Bayonne · Centre', 112, 14.9),
    trip(1, 'Pau → Lourdes', 45, 0, false),
  ];
}

async function tour(browser, base, theme) {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 }, deviceScaleFactor: 2 });
  const errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.addInitScript(
    ([t, trips]) => {
      localStorage.setItem('hc.appearance', JSON.stringify(t));
      if (!localStorage.getItem('hc.completed')) {
        localStorage.setItem('hc.completed', JSON.stringify(trips));
        localStorage.setItem(
          'hc.places',
          JSON.stringify({
            home: { lat: 43.2985, lon: -0.3637, label: 'Rue Carnot · Pau' },
            work: { lat: 43.3155, lon: -0.3655, label: 'Technopole · Pau' },
          }),
        );
        localStorage.setItem(
          'hc.destinations',
          JSON.stringify(trips.map((x) => ({ ...x.destination, at: x.at })).reverse()),
        );
      }
    },
    [theme === 'nuit' ? 'night' : 'day', sampleTrips()],
  );
  await page.goto(base);
  await page.waitForFunction(() => typeof window.calculate === 'function');
  await mapIdle(page);
  let n = 0;
  const shot = async (name) => {
    n++;
    await page.screenshot({ path: path.join(out, `${theme}-${String(n).padStart(2, '0')}-${name}.png`) });
  };
  const click = async (id, wait = 450) => {
    await page.evaluate((i) => document.getElementById(i)?.click(), id);
    await page.waitForTimeout(wait);
  };
  const closeAll = () => page.evaluate(() => document.querySelectorAll('dialog[open]').forEach((d) => d.close()));
  // Dialogue ouvert : une vue par écran de hauteur, jusqu'à 4.
  const dialogShots = async (name) => {
    await page.waitForTimeout(350);
    await shot(name);
    for (let i = 2; i <= 4; i++) {
      const moved = await page.evaluate(() => {
        const d = document.querySelector('dialog[open]');
        if (!d) return false;
        const before = d.scrollTop;
        d.scrollTop += d.clientHeight * 0.85;
        return d.scrollTop > before;
      });
      if (!moved) break;
      await page.waitForTimeout(200);
      await shot(name + '-' + i);
    }
  };

  await shot('accueil');
  for (const state of ['mini', 'open']) {
    await page.evaluate((st) => window.setHomeState?.(st), state);
    await page.waitForTimeout(400);
    await shot('accueil-' + (state === 'mini' ? 'reduit' : 'deplie'));
  }
  await page.evaluate(() => window.setHomeState?.('rest'));
  await click('menuButton');
  await dialogShots('menu');
  await click('menuBilan');
  await dialogShots('bilan');
  await click('editGoal');
  await dialogShots('objectif');
  await closeAll();
  await click('menuHistory');
  await dialogShots('destinations');
  await closeAll();
  await click('bilanButton');
  await click('bilanTrips');
  await dialogShots('trajets');
  await closeAll();
  await page.evaluate(() => editPlace('home'));
  await dialogShots('maison');
  await closeAll();
  await click('settingsButton');
  await dialogShots('reglages');
  await closeAll();
  await click('menuAbout');
  await dialogShots('moteur');
  await closeAll();

  await click('openSearch', 600);
  await page.locator('#destination').fill('').catch(() => {});
  await page.waitForTimeout(500);
  await shot('recherche-vide');
  await page.locator('#destination').fill('Bayon').catch(() => {});
  await page.waitForTimeout(1200);
  await shot('recherche');
  await page.evaluate(() => {
    endpoints.destination = { lat: 43.4929, lon: -1.4748, label: 'Bayonne · Centre' };
    document.getElementById('destination').value = 'Bayonne · Centre';
    document.activeElement?.blur();
    closeSearch();
    document.body.classList.remove('editing-trip');
    updateTripSummary();
  });
  await page.waitForTimeout(500);
  await shot('recherche-prete');
  await page.evaluate(async () => {
    endpoints.origin = { lat: 43.318236, lon: -0.356401, label: 'Pau · Place Royale' };
    endpoints.destination = { lat: 43.4929, lon: -1.4748, label: 'Bayonne · Centre' };
    await calculate();
  });
  await mapIdle(page);
  await shot('choix');
  await page.evaluate(() => window.setRouteSheetState?.(true));
  await page.waitForTimeout(500);
  await shot('choix-ouvert');
  await page.evaluate(() => {
    const s = document.getElementById('routeSheetContent');
    if (s) s.scrollTop = s.scrollHeight;
  });
  await page.waitForTimeout(300);
  await shot('choix-bas');
  await page.evaluate(() => document.querySelector('.compromise-explorer > .compromise-more, .compromise-group > .route-card')?.click());
  await page.waitForTimeout(2500);
  await page.evaluate(() => document.getElementById('compromiseChoices')?.scrollIntoView({ block: 'center' }));
  await page.waitForTimeout(300);
  await shot('compromis');
  await click('routeDetails');
  await dialogShots('detail');
  await closeAll();
  await click('moreRoute');
  await dialogShots('options-trajet');
  await closeAll();
  await click('elevationButton', 800);
  await dialogShots('altitude');
  await closeAll();

  await click('demo', 300);
  await page.waitForFunction(() => typeof trace !== 'undefined' && trace?.points?.length >= 4, null, {
    timeout: 20000,
  });
  await mapIdle(page, true);
  await shot('guidage');
  await click('navMore');
  await dialogShots('options-guidage');
  await closeAll();
  await page.evaluate(() => document.getElementById('navRoutesButton').click());
  await dialogShots('itineraires-guidage');
  await closeAll();
  await click('stepsButton');
  await dialogShots('feuille-de-route');
  await closeAll();
  await click('navTollDetails');
  await dialogShots('peages');
  await closeAll();
  await click('navDiagnostic');
  await dialogShots('diagnostic');
  await closeAll();
  await page.close();
  return errors;
}

(async () => {
  fs.rmSync(out, { recursive: true, force: true });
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
    const only = process.env.HC_TOUR_THEME;
    const themes = only ? [only] : ['jour', 'nuit'];
    const results = await Promise.all(themes.map((t) => tour(browser, `http://127.0.0.1:${port}/`, t)));
    const errors = results.flat();
    const count = fs.readdirSync(out).length;
    console.log(`${count} captures dans ${path.relative(root, out)} (${((Date.now() - started) / 1000).toFixed(0)} s)`);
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
