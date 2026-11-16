/*
 * Cap de déplacement et recalcul : cas à l'origine des demi-tours absurdes.
 * Sans téléphone : positions simulées. Voir docs/CAHIER-DES-CHARGES.md §2 et §5 (0.8.67).
 */
'use strict';
const assert = require('assert/strict');
const path = require('path');
const assets = path.resolve(process.argv[2] || 'app/assets');
global.HC = require(path.join(assets, 'core.js'));
require(path.join(assets, 'nav-motion.js'));
require(path.join(assets, 'reroute.js'));
require(path.join(assets, 'reroute-policy.js'));
global.HCReroutePolicy = globalThis.HCReroutePolicy;
const Planner = require(path.join(assets, 'local-planner.js'));

const M = 1 / 111320; // un mètre en degrés de latitude
const fix = (north, east, time, extra = {}) => ({
  lat: 43 + north * M,
  lon: east * M / Math.cos((43 * Math.PI) / 180),
  time,
  accuracy: 5,
  speed: 50,
  bearing: 0,
  bearingAccuracy: 5,
  ...extra,
});
let checks = 0;
const check = (value, message) => (assert(value, message), checks++);

// 1. Saut latéral de 30 m (chaussée d'en face) pendant qu'on roule plein nord.
{
  const h = new HCTravelHeading();
  h.observe(fix(0, 0, 1000));
  h.observe(fix(14, 0, 2000));
  check(Math.abs(HC.angleDelta(h.heading(2000), 0)) < 5, 'cap nord établi');
  h.observe(fix(16, 30, 3000));
  check(Math.abs(HC.angleDelta(h.heading(3000), 0)) < 5, 'un saut de chaussée ne devient pas le cap');
  const g = new HCTravelHeading();
  g.observe(fix(0, 0, 1000));
  g.observe(fix(14, 0, 2000));
  g.observe(fix(28, 18, 3000));
  check(Math.abs(HC.angleDelta(g.heading(3000), 0)) < 5, 'saut de 18 m en roulant : le cap GPS précis l’emporte');
}
// 2. Un vrai virage (le cap GPS tourne avec le déplacement) est suivi.
{
  const h = new HCTravelHeading();
  h.observe(fix(0, 0, 1000));
  h.observe(fix(14, 0, 2000));
  h.observe(fix(14, 14, 3000, { bearing: 90 }));
  check(Math.abs(HC.angleDelta(h.heading(3000), 90)) < 5, 'virage réel suivi');
}
// 3. Arrêt de 60 s à un feu : le cap reste connu (il expirait à 15 s).
{
  const h = new HCTravelHeading();
  h.observe(fix(0, 0, 1000));
  h.observe(fix(14, 0, 2000));
  for (let t = 3000; t <= 62000; t += 1000)
    h.observe(fix(14 + ((t / 1000) % 2), 0, t, { speed: 0, bearing: null, bearingAccuracy: null }));
  check(Math.abs(HC.angleDelta(h.heading(62000), 0)) < 5, 'cap conservé à l’arrêt');
  check(h.heading(62000 + 16000) === undefined, 'cap périmé sans nouvelle position');
}
// 4. Le cap conservé est abandonné si la voiture s’est déplacée sans cap mesurable, ou après 3 min.
{
  const h = new HCTravelHeading();
  h.observe(fix(0, 0, 1000));
  h.observe(fix(14, 0, 2000));
  h.observe(fix(14, 60, 30000, { speed: 0, bearing: null }));
  check(h.heading(30000) === undefined, 'déplacée de 60 m sans cap mesurable : cap abandonné');
  const g = new HCTravelHeading();
  g.observe(fix(0, 0, 1000));
  g.observe(fix(14, 0, 2000));
  for (let t = 3000; t <= 200000; t += 1000) g.observe(fix(14, 0, t, { speed: 0, bearing: null }));
  check(g.heading(200000) === undefined, 'cap conservé au plus 3 minutes');
}
// 5. Délai de nouvelle tentative paramétrable après un recalcul refusé.
{
  const r = new HCReroute();
  r.begin();
  r.finish(1000, false, 1500);
  check(r.next === 2500 && !r.busy, 'nouvelle tentative rapide quand la voiture a avancé');
  r.finish(1000, false);
  check(r.next === 11000, 'délai par défaut inchangé');
}
// 6. Le recalcul Éco/Rapide ne rejoue pas les exclusions de découverte.
(async () => {
  const jobs = [];
  const fixture = require(path.resolve('tests/fixtures/cycle13/hc-fast-v110.json'));
  const native = async (kind, p) => {
    if (kind === 'localBegin') return { session: 's' };
    if (kind === 'localEnd') return {};
    jobs.push(p);
    return { status: 'ok', routes: [{ name: p.tag, data: fixture }], ms: 1 };
  };
  const c = fixture.features[0].geometry.coordinates;
  const from = { lat: c[0][1], lon: c[0][0] },
    to = { lat: c.at(-1)[1], lon: c.at(-1)[0] };
  const discovery = { kind: 'section_mix', timeWeight: 0, tollDisutility: 0.08, nogo: '-0.5,43.3,150' };
  for (const [habitual, mode] of [
    [false, 'eco'],
    [true, 'fast'],
  ]) {
    jobs.length = 0;
    const out = await Planner.create(native).reroute(from, to, { ...HC.defaults }, habitual, 10, mode, discovery);
    check(jobs.length > 0 && jobs.every((j) => !j.nogo), mode + ' : aucune exclusion envoyée au moteur');
    check(out.routingStrategy.nogo === '', mode + ' : exclusion effacée de l’intention conservée');
    check(out.routingStrategy.tollDisutility === 0.08, mode + ' : poids de l’intention conservés');
  }
  check(discovery.nogo === '-0.5,43.3,150', 'stratégie d’origine non modifiée');
  console.log(`PASS ${checks} contrôles cap/recalcul : saut de chaussée, virage, arrêt au feu, expiration, exclusions de découverte`);
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
