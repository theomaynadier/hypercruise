/*
 * Une carte « Variante » plus lente ET pas moins chère que Rapide n'apporte rien : elle n'est pas montrée.
 * Mesuré au banc 0.8.73 (Orthez, Pau urbain : deux variantes dominées). Voir docs/AUDIT.md §3 n° 13.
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
const C = global.HC;
const p = { ...C.defaults };

const seed = JSON.parse(fs.readFileSync('tests/fixtures/evidence/corridors-0866/valdurenque/plan.json')).routes[0];
const original = C.costBreakdown;
C.costBreakdown = (r, q) => r.testCost || original(r, q);

/** Candidat sur un tracé décalé (tracés distincts), durée et coût imposés, Éco = même tracé. */
function candidate(index, seconds, total, complete = true) {
  const r = JSON.parse(JSON.stringify(seed));
  for (const k of Object.keys(r)) if (k.startsWith('_')) delete r[k];
  Object.assign(r, {
    seconds,
    originalSeconds: seconds,
    isBaseline: false,
    coordinates: r.coordinates.map((q, i, a) => (i === 0 || i === a.length - 1 ? q : [q[0] + index * 0.03, q[1]])),
    testCost: { complete, totalEuros: total, tollEuros: 0, fuelEuros: total },
  });
  r.nativeFuel.liters = total / p.price;
  r.roads.segments = r.roads.segments.map((s) => ({ ...s, roadClass: 'primary', narrow: false, toll: false }));
  return { name: 'c' + index, normal: r, active: r, D: r.km };
}

let checks = 0;
const check = (value, message) => (assert(value, message), checks++);
const roles = (cards) => cards.map((c) => c.role + ':' + c.name).join(' ');

// Trajet court : Rapide 10 min à 1,00 € ; deux détours plus lents et plus chers ; aucun Éco possible.
{
  const fast = candidate(0, 600, 1.0),
    slowerDearer = candidate(1, 700, 1.1),
    slowerSame = candidate(2, 800, 1.0);
  const out = S.select([fast, slowerDearer, slowerSame], p);
  check(out.cards.some((c) => c.role === 'fast'), 'la carte Rapide reste : ' + roles(out.cards));
  check(!out.cards.some((c) => c.name === 'c1'), 'variante plus lente et plus chère écartée : ' + roles(out.cards));
  check(!out.cards.some((c) => c.name === 'c2'), 'variante plus lente et au même prix écartée : ' + roles(out.cards));
  check(out.complete === true, 'la recherche ne repart pas chercher : les places sont considérées pourvues');
}
// Une variante plus lente mais moins chère (sans atteindre le seuil Éco de 0,25 €) reste montrée.
{
  const fast = candidate(0, 600, 1.0),
    cheaper = candidate(1, 700, 0.9);
  const out = S.select([fast, cheaper], p);
  check(out.cards.some((c) => c.name === 'c1'), 'variante moins chère conservée : ' + roles(out.cards));
}
// Coût inconnu : on ne sait pas qu'elle est dominée, elle reste (un inconnu reste inconnu).
{
  const fast = candidate(0, 600, 1.0),
    unknown = candidate(1, 700, 1.2, false);
  const out = S.select([fast, unknown], p);
  check(out.cards.some((c) => c.name === 'c1'), 'variante au coût inconnu conservée : ' + roles(out.cards));
}
// Les rôles Éco et Rapide d'un long trajet ne changent pas.
{
  const fast = candidate(0, 10000, 60),
    eco = candidate(1, 20000, 15),
    dearer = candidate(2, 12000, 61);
  const out = S.select([fast, eco, dearer], p);
  check(out.cards.some((c) => c.role === 'economy' && c.name === 'c1'), 'Éco inchangé : ' + roles(out.cards));
  check(!out.cards.some((c) => c.name === 'c2'), 'variante dominée écartée aussi sur long trajet');
}
console.log(`PASS ${checks} contrôles : variantes dominées masquées, variantes utiles et coûts inconnus conservés`);
