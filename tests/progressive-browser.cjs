/*
 * Affichage progressif : la carte Rapide apparaît avant la fin du calcul, puis la liste complète la
 * remplace ; si le guidage démarre sur l'affichage partiel, le résultat final ne l'écrase pas.
 * Faux pont natif de tools/preview/serve.cjs, recherches non-Rapide ralenties (PREVIEW_SLOW).
 */
'use strict';
const { chromium } = require('playwright');
const { spawn } = require('child_process');
const assert = require('assert/strict');
const path = require('path');

const port = 8700 + Math.floor(Math.random() * 90);
const server = spawn(process.execPath, [path.resolve('tools/preview/serve.cjs'), String(port)], {
  env: { ...process.env, PREVIEW_SLOW: '700' },
  stdio: ['ignore', 'pipe', 'inherit'],
});

(async () => {
  await new Promise((resolve) => server.stdout.once('data', resolve));
  const browser = await chromium.launch({
    executablePath: process.env.HC_CHROME || chromium.executablePath(),
    args: ['--no-sandbox', '--use-angle=swiftshader', '--enable-unsafe-swiftshader'],
  });
  const errors = [];
  try {
    const page = await browser.newPage({ viewport: { width: 393, height: 852 } });
    page.on('pageerror', (e) => errors.push(e.message));
    page.setDefaultTimeout(90000);
    const open = async () => {
      await page.goto('http://127.0.0.1:' + port, { waitUntil: 'domcontentloaded' });
      await page.waitForFunction(() => typeof map !== 'undefined' && map.ready);
      await page.evaluate(() => {
        // Départ propre : pas de plan restauré d'un essai précédent.
        routes = [];
        reference = null;
        calculate();
      });
    };

    // 1. Rapide seul d'abord, puis la liste complète.
    await open();
    await page.waitForFunction(() => routes.length === 1 && routes[0].partial);
    assert.equal(await page.evaluate(() => routes[0].label), 'Le plus rapide');
    assert.equal(await page.evaluate(() => $('navigate').disabled), false, 'on peut partir sur Rapide');
    assert(await page.evaluate(() => document.body.classList.contains('calculating')), 'calcul toujours en cours');
    await page.waitForFunction(() => !document.body.classList.contains('calculating'));
    const final = await page.evaluate(() => routes.map((r) => r.label));
    assert(final.length > 1 && !final.includes(undefined), 'liste complète affichée : ' + final.join(', '));
    assert(await page.evaluate(() => routes.every((r) => !r.partial)), 'plus de carte partielle');

    // 2. Guidage lancé sur l'affichage partiel : le résultat final ne remplace pas le trajet suivi.
    await open();
    await page.waitForFunction(() => routes.length === 1 && routes[0].partial);
    await page.evaluate(() => $('navigate').click());
    await page.waitForFunction(() => !!nav);
    await page.waitForFunction(() => !document.body.classList.contains('calculating'));
    assert.equal(await page.evaluate(() => nav.route.label), 'Le plus rapide');
    assert.equal(await page.evaluate(() => routes.length), 1, 'le calcul terminé n’a pas changé la liste');
    assert(await page.evaluate(() => document.body.classList.contains('navigation')), 'toujours en guidage');

    assert.deepEqual(errors, []);
    console.log('PASS affichage progressif : Rapide avant la fin du calcul, remplacement final, guidage préservé');
  } finally {
    await browser.close();
    server.kill();
  }
})().catch((e) => {
  console.error(e);
  server.kill();
  process.exit(1);
});
