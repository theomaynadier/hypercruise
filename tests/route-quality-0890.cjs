/*
 * Qualité des tracés (app/assets/route-quality.js, docs/MOTEUR-MODES.md §4.8) sur des géométries
 * construites : ligne droite propre, demi-tour, boucle, croisement à niveaux séparés (pas une boucle),
 * contournement local dominé (rejeté) et contournement de village plus rapide (gardé).
 */
'use strict';
const assert = require('assert/strict');
const path = require('path');
const assets = path.resolve(process.argv[2] || 'app/assets');
const Q = require(assets + '/route-quality.js');

const O = [43.3, -0.35],
  M_LAT = 111195,
  M_LON = M_LAT * Math.cos((O[0] * Math.PI) / 180);
const at = (x, y) => [O[0] + y / M_LAT, O[1] + x / M_LON];

/** Tracé passant par des points (x, y en mètres), densifié tous les 10 m, avec une vitesse par morceau. */
function route(points, speeds = []) {
  const coords = [at(...points[0])],
    segments = [];
  let s = 0;
  for (let k = 1; k < points.length; k++) {
    const [x0, y0] = points[k - 1],
      [x1, y1] = points[k],
      len = Math.hypot(x1 - x0, y1 - y0),
      n = Math.max(1, Math.round(len / 10)),
      v = (speeds[k - 1] || 80) / 3.6;
    for (let i = 1; i <= n; i++) coords.push(at(x0 + ((x1 - x0) * i) / n, y0 + ((y1 - y0) * i) / n));
    segments.push({ from: s, to: s + len, baseSeconds: len / v, baseLiters: (len / 1000) * 0.04, toll: false });
    s += len;
  }
  return { coordinates: coords, roads: { segments } };
}

let checks = 0;
const check = (value, message) => (assert(value, message), checks++);

const straight = route([
  [0, 0],
  [10000, 0],
]);
{
  const q = Q.check(straight);
  check(q.ok, 'ligne droite sans défaut : ' + q.reasons);
}
{
  const r = route([
    [0, 0],
    [5000, 0],
    [4000, 0],
    [4000, 3000],
  ]);
  const q = Q.check(r);
  check(q.reasons.includes('demi-tour'), 'demi-tour au milieu détecté : ' + q.reasons);
}
{
  // Tour d'un pâté de 300 m puis reprise vers l'est : repasse au même endroit, même sens.
  const r = route([
    [0, 0],
    [4000, 0],
    [4000, 300],
    [3700, 300],
    [3700, 0],
    [8000, 0],
  ]);
  const q = Q.check(r);
  check(q.reasons.includes('boucle'), 'boucle détectée : ' + q.reasons);
}
{
  // Bretelle : on passe sous la route qu'on rejoint ensuite à angle droit (échangeur), pas une boucle.
  const r = route([
    [0, 0],
    [3000, 0],
    [3300, 300],
    [3000, 600],
    [2700, 300],
    [2700, -3000],
  ]);
  const q = Q.check(r);
  check(!q.reasons.includes('boucle'), 'croisement à angle droit non compté comme boucle : ' + q.reasons);
}
{
  // Contournement local : quitte la référence à 4 km, fait 300 m au nord, 500 m vers l'est, revient.
  const detour = route([
    [0, 0],
    [4000, 0],
    [4000, 300],
    [4500, 300],
    [4500, 0],
    [10000, 0],
  ]);
  const q = Q.check(detour, straight);
  check(q.reasons.includes('contournement local'), 'contournement dominé rejeté : ' + q.reasons);
}
{
  // Contournement d'un village : la référence traverse 1 km à 30 km/h, le contournement roule à 90.
  const reference = route(
    [
      [0, 0],
      [4000, 0],
      [5000, 0],
      [10000, 0],
    ],
    [80, 30, 80],
  );
  const bypass = route(
    [
      [0, 0],
      [3900, 0],
      [4100, 250],
      [4900, 250],
      [5100, 0],
      [10000, 0],
    ],
    [80, 90, 90, 90, 80],
  );
  const q = Q.check(bypass, reference);
  check(!q.reasons.includes('contournement local'), 'contournement de village plus rapide gardé : ' + q.reasons);
}
{
  // Un contournement qui évite un péage n'est jamais rejeté (sortie avant la barrière).
  const paid = route([
    [0, 0],
    [10000, 0],
  ]);
  paid.roads.segments[0].toll = true;
  const around = route([
    [0, 0],
    [4000, 0],
    [4000, 300],
    [4500, 300],
    [4500, 0],
    [10000, 0],
  ]);
  const q = Q.check(around, paid);
  check(!q.reasons.includes('contournement local'), 'contournement de péage gardé : ' + q.reasons);
}
console.log(`PASS ${checks} contrôles : demi-tours, boucles et contournements locaux`);
