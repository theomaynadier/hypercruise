/*
 * Source unique de la direction visuelle (app/assets/map-classes.js) :
 *  - les paramètres LEGACY redonnent exactement le style de carte de l'app 0.8.75 (empreintes figées) ;
 *  - chaque variante du laboratoire (lab/variants/*.json) produit un style et des variables CSS valides ;
 *  - les réglages agissent : largeur par classe, liseré, taille des libellés, points d'intérêt masqués.
 */
'use strict';
const assert = require('assert/strict');
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');
const assets = path.resolve(process.argv[2] || 'app/assets');
global.window = globalThis;
require(assets + '/hyper-map-style.js');
const M = require(assets + '/map-classes.js');
const base = globalThis.HCMapStyle;

let checks = 0;
const check = (value, message) => (assert(value, message), checks++);
const hash = (x) => crypto.createHash('sha256').update(JSON.stringify(x)).digest('hex');

// Empreintes du style de l'app au commit e30a983 (avant la source unique).
check(
  hash(M.HCClassedStyle(base, 'day')) === 'd072d3c712761ce3ca1457ab4358cbdfffdfea2df0e7d635120a2f2b846e4032',
  'ancien style classé (LEGACY) inchangé, jour',
);
check(
  hash(M.HCClassedStyle(base, 'night')) === '7f90a6233039182c327fa6ab18decab3dfc1dc15617d3a3b97d0be67ff784950',
  'ancien style classé (LEGACY) inchangé, nuit',
);

const layer = (style, id) => style.layers.find((l) => l.id === id);
const lastStop = (w) => (typeof w === 'number' ? w : w.at(-1));
{
  const wide = M.HCStyleFromParams(base, { map: { width: { motorway: 2 }, casing: 4, labelScale: 1.5, pois: false } });
  const ref = M.HCClassedStyle(base, 'day');
  const w = (s, id) => lastStop(layer(s, id).paint['line-width']);
  check(Math.abs(w(wide, 'road_motorway') - 2 * w(base, 'road_motorway')) < 1e-9, 'largeur autoroute ×2');
  check(w(wide, 'road_minor') === w(ref, 'road_minor'), 'rues inchangées');
  check(Math.abs(w(wide, 'road_minor_casing') - (w(base, 'road_minor_casing') + 4)) < 1e-9, 'liseré +4 px');
  const sized = wide.layers.find((l) => l.layout?.['text-size'] !== undefined && l['source-layer'] !== 'poi');
  const before = layer(base, sized.id).layout['text-size'];
  check(JSON.stringify(sized.layout['text-size']) !== JSON.stringify(before), 'libellés agrandis');
  check(
    wide.layers.filter((l) => l['source-layer'] === 'poi').every((l) => l.layout?.visibility === 'none'),
    'points d’intérêt masqués',
  );
}

const dir = path.resolve(assets, '../../lab/variants');
const variants = fs.existsSync(dir) ? fs.readdirSync(dir).filter((f) => f.endsWith('.json')) : [];
for (const file of variants) {
  const params = JSON.parse(fs.readFileSync(path.join(dir, file), 'utf8'));
  for (const mode of ['day', 'night']) {
    const style = M.HCStyleFromParams(base, params, mode);
    check(style.layers.length >= base.layers.length, file + ' : toutes les couches de base (' + mode + ')');
    check(
      JSON.stringify(style).match(/"#[0-9a-fA-F]{3,8}"/g).length > 50,
      file + ' : couleurs présentes (' + mode + ')',
    );
    const tokens = M.HCTokensFromParams(params, mode);
    for (const key of ['--hc-banner-bg', '--hc-banner-fg', '--hc-surface', '--hc-text', '--hc-accent', '--hc-route'])
      check(typeof tokens[key] === 'string' && tokens[key].length > 0, file + ' : ' + key + ' (' + mode + ')');
  }
}
// L'app utilise exactement une variante du labo (copiée par tools/lab/to-app.cjs).
{
  const file = path.join(assets, 'hc-params.js');
  if (fs.existsSync(file)) {
    const ctx = {};
    new Function('window', fs.readFileSync(file, 'utf8'))(ctx);
    const app = ctx.HCParams,
      lab = JSON.parse(fs.readFileSync(path.resolve(assets, '../..', app.source), 'utf8'));
    const { source, ...rest } = app;
    check(JSON.stringify(rest) === JSON.stringify(lab), 'app/assets/hc-params.js identique à ' + source);
  }
}
console.log(`PASS ${checks} contrôles : ancien style figé, réglages actifs, ${variants.length} variante(s) du labo valides`);
