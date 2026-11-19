/*
 * Règles de rendement de Théo (2026-11-19, docs/MOTEUR-MODES.md §4.9) dans la sélection :
 *  - Éco : le moins cher en comptant le temps à 10 €/h, montré seulement s'il rapporte ≥ 5 €/h ;
 *  - Compromis : paie en plus d'Éco au plus 20 € par heure gagnée ;
 *  - Extremiling : s'éloigne d'Éco vers moins cher seulement si ça rapporte ≥ 5 €/h.
 */
'use strict';
const assert = require('assert/strict');
const fs = require('fs');
const path = require('path');
const assets = path.resolve(process.argv[2] || 'app/assets');
global.HC = require(assets + '/core.js');
require(assets + '/toll-data.js');
require(assets + '/toll-cost.js');
require(assets + '/main-axes.js');
require(assets + '/compromise-options.js');
const S = require(assets + '/route-selector.js');
const X = require(assets + '/extreme-optimizer.js');
const O = require(assets + '/mode-objectives.js');
const C = global.HC;
const p = { ...C.defaults };

const seed = JSON.parse(fs.readFileSync('tests/fixtures/evidence/corridors-0866/valdurenque/plan.json')).routes[0];
const original = C.costBreakdown;
C.costBreakdown = (r, q) => r.testCost || original(r, q);

function candidate(index, seconds, total) {
  const r = JSON.parse(JSON.stringify(seed));
  for (const k of Object.keys(r)) if (k.startsWith('_')) delete r[k];
  Object.assign(r, {
    seconds,
    originalSeconds: seconds,
    isBaseline: false,
    coordinates: r.coordinates.map((q, i, a) => (i === 0 || i === a.length - 1 ? q : [q[0] + index * 0.03, q[1]])),
    testCost: { complete: true, totalEuros: total, tollEuros: 0, fuelEuros: total },
  });
  r.nativeFuel.liters = total / p.price;
  r.roads.segments = r.roads.segments.map((s) => ({ ...s, roadClass: 'primary', narrow: false, toll: false }));
  return { name: 'c' + index, normal: r, active: r, D: r.km };
}

let checks = 0;
const check = (value, message) => (assert(value, message), checks++);
const roles = (cards) => cards.map((c) => c.role + ':' + c.name).join(' ');
const H = 3600;

check(Math.round(O.rendement(24.48, 75.5 * 60, 9.56, 150.7 * 60) * 10) / 10 === 11.9, 'rendement Pau → Biarritz');

// Éco : la route la moins chère fait perdre 2 h pour 1 € de plus d'économie qu'une autre à +40 min.
{
  const fast = candidate(0, 2 * H, 40),
    cheapest = candidate(1, 5 * H, 21), // 19 € pour +3 h : 6,3 €/h
    sensible = candidate(2, 2 * H + 40 * 60, 22); // 18 € pour +40 min : 27 €/h
  const out = S.select([fast, cheapest, sensible], p);
  check(out.cards.some((c) => c.role === 'economy' && c.name === 'c2'), 'Éco rentable choisi : ' + roles(out.cards));
}
// Éco qui ne rapporte presque rien (0,40 € pour 1 h) : pas de carte Éco.
{
  const fast = candidate(0, 2 * H, 20),
    slow = candidate(1, 3 * H, 19.6);
  const out = S.select([fast, slow], p);
  check(!out.cards.some((c) => c.role === 'economy'), 'Éco non rentable refusé : ' + roles(out.cards));
}
// Compromis : payer 15 € de plus qu'Éco pour gagner 20 min (45 €/h) n'est pas un compromis.
{
  const fast = candidate(0, 3 * H, 46),
    eco = candidate(1, 4 * H, 23), // 23 € pour +1 h : 23 €/h
    pricey = candidate(2, 3 * H + 40 * 60, 38), // 15 € de plus qu'Éco pour −20 min
    fair = candidate(3, 3 * H + 20 * 60, 34); // 11 € de plus qu'Éco pour −40 min : 16,5 €/h
  const out = S.select([fast, eco, pricey, fair], p);
  check(!out.cards.some((c) => c.role === 'compromise' && c.name === 'c2'), 'compromis trop cher refusé : ' + roles(out.cards));
  check(out.cards.some((c) => c.role === 'compromise' && c.name === 'c3'), 'compromis rentable gardé : ' + roles(out.cards));
}
// Extremiling : 1,94 € de mieux qu'Éco pour 50 min de plus (2,3 €/h) est refusé ; 3 € pour 20 min gardé.
{
  const route = (seconds, total, liters) => ({
    ...candidate(0, seconds, total).normal,
    testCost: { complete: true, totalEuros: total, tollEuros: 0, fuelEuros: total },
    nativeFuel: { liters, physicalKey: '', version: C.VERSION },
  });
  const consumption = C.consumption;
  C.consumption = (r) => ({ liters: r.nativeFuel.liters, complete: true });
  const eco = route(268 * 60, 23.02, 13.1),
    slow = route(318 * 60, 21.08, 12.0),
    good = route(288 * 60, 20.0, 11.4);
  check(X.choose([eco, slow], eco, p).route === eco, 'Extremiling à 2,3 €/h refusé : Éco conservé');
  check(X.choose([eco, slow, good], eco, p).route === good, 'Extremiling à 9 €/h retenu');
  C.consumption = consumption;
}
console.log(`PASS ${checks} contrôles : règles de rendement Éco, Compromis et Extremiling`);
