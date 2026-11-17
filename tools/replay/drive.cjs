#!/usr/bin/env node
/*
 * Rejeu d'une trace GPS dans la logique de guidage, sans téléphone.
 *
 *   node tools/replay/drive.cjs trace.json            trace exportée par l'app (« Traces et exports »)
 *   node tools/replay/drive.cjs --synthetic           trace fabriquée : bruit, saut de chaussée, arrêt au feu
 *   node tools/replay/drive.cjs a.json b.json --json  résultat machine
 *
 * Rejoue les positions dans les mêmes modules que positionForNav (app.js) : cap de déplacement
 * (HCTravelHeading), accrochage au tracé (HCNavMotion), déclenchement du recalcul (HCReroute).
 * Ne lance pas de recalcul réel : compte les moments où l'app en aurait lancé un, et le cap qui
 * aurait été envoyé au moteur. Sur un trajet suivi sans erreur, le bon résultat est 0 recalcul.
 *
 * Limite : les traces enregistrées avant 0.8.73 n'ont pas de cap GPS (champ `bearing`) ; le cap
 * n'y est déduit que du déplacement, comme sur un téléphone sans cap Doppler.
 */
'use strict';
const fs = require('fs');
const path = require('path');

const assets = path.resolve(__dirname, '../../app/assets');
global.HC = require(path.join(assets, 'core.js'));
require(path.join(assets, 'nav-motion.js'));
require(path.join(assets, 'reroute.js'));
const C = global.HC;

const args = process.argv.slice(2);
const asJson = args.includes('--json');

// Saut de chaussée de la trace synthétique, réglable : JUMP_METERS=40 JUMP_SECONDS=8
const JUMP_METERS = Number(process.env.JUMP_METERS || 25);
const JUMP_SECONDS = Number(process.env.JUMP_SECONDS || 3);

/** Trace fabriquée le long d'une route de fixture : un trajet suivi correctement, avec des pièges. */
function synthetic() {
  const data = require(path.resolve(__dirname, '../../tests/fixtures/cycle13/hc-fast-v110.json'));
  const coordinates = data.features[0].geometry.coordinates.map((c) => [c[1], c[0]]);
  const route = { coordinates, cumulative: C.cumulative(coordinates) };
  const motion = new HCNavMotion(route);
  const points = [];
  let t = Date.UTC(2026, 10, 17, 8, 0, 0),
    d = 50;
  const metre = 1 / 111320;
  for (let i = 0; i < 900; i++) {
    const stopped = i >= 300 && i < 360; // arrêt d'une minute à un feu
    const speed = stopped ? 0 : 50;
    if (!stopped) d += speed / 3.6;
    const pose = motion.pose(d);
    // Bruit latéral de ±3 m, et un saut de 25 m sur la chaussée voisine pendant 3 s.
    const jump = i >= 500 && i < 500 + JUMP_SECONDS ? JUMP_METERS : 0;
    const side = ((i % 3) - 1) * 3 + jump;
    const h = (pose.heading * Math.PI) / 180;
    points.push({
      lat: pose.lat - Math.sin(h) * side * metre,
      lon: pose.lon + (Math.cos(h) * side * metre) / Math.cos((pose.lat * Math.PI) / 180),
      time: t,
      accuracy: jump ? 12 : 6,
      speed: stopped ? 0 : speed,
      bearing: stopped ? null : pose.heading,
      bearingAccuracy: stopped ? null : 8,
      provider: 'gps',
    });
    t += 1000;
  }
  return { schema: 'hypercruise-drive-1', simulated: true, planned: { coordinates }, points, events: [] };
}

function replay(trace) {
  const coordinates = trace.planned?.coordinates;
  if (!coordinates?.length || !trace.points?.length) throw Error('Trace sans tracé prévu ou sans positions.');
  const route = { coordinates, cumulative: C.cumulative(coordinates) };
  const heading = new HCTravelHeading();
  const motion = new HCNavMotion(route);
  const gate = new HCReroute();
  const out = {
    points: trace.points.length,
    withBearing: trace.points.filter((p) => Number.isFinite(p.bearing)).length,
    onRoute: 0,
    offRoute: 0,
    reroutes: [],
    backwardJumps: 0,
    maxBackwardMeters: 0,
    reachedEndMeters: null,
  };
  let lastProgress = null;
  for (const p of trace.points) {
    const now = p.time; // horloge de la trace, pas l'horloge réelle
    heading.observe(p);
    if (p.accuracy > 50) {
      gate.observe(p, false, now);
      continue;
    }
    const h = heading.heading(p.time);
    const m = motion.match(p, h);
    if (m) {
      out.onRoute++;
      gate.observe(p, true, now);
      motion.push(p, m, now);
      if (lastProgress !== null && m.progress < lastProgress - 30) {
        out.backwardJumps++;
        out.maxBackwardMeters = Math.max(out.maxBackwardMeters, Math.round(lastProgress - m.progress));
      }
      lastProgress = m.progress;
      continue;
    }
    out.offRoute++;
    motion.push(p, null, now);
    if (gate.observe(p, false, now)) {
      out.reroutes.push({
        time: new Date(p.time).toISOString().slice(11, 19),
        progressMeters: lastProgress === null ? null : Math.round(lastProgress),
        heading: Number.isFinite(h) ? Math.round(h) : null,
        gpsBearing: Number.isFinite(p.bearing) ? Math.round(p.bearing) : null,
      });
      // Simule un recalcul qui échoue : le planificateur réel n'est pas appelé ici.
      gate.begin();
      gate.finish(now, false);
    }
  }
  if (lastProgress !== null) out.reachedEndMeters = Math.round(route.cumulative.at(-1) - lastProgress);
  return out;
}

const inputs = args.filter((a) => !a.startsWith('--'));
const traces = args.includes('--synthetic')
  ? [['synthétique', synthetic()]]
  : inputs.map((f) => [path.basename(f), JSON.parse(fs.readFileSync(f, 'utf8'))]);
if (!traces.length) {
  console.error('Usage : node tools/replay/drive.cjs <trace.json…> | --synthetic [--json]');
  process.exit(2);
}
const results = traces.map(([name, trace]) => ({ name, ...replay(trace) }));
if (asJson) console.log(JSON.stringify(results, null, 2));
else
  for (const r of results) {
    console.log(
      `${r.name} : ${r.points} positions (${r.withBearing} avec cap GPS), ` +
        `${r.onRoute} sur le tracé, ${r.offRoute} hors tracé, ` +
        `${r.reroutes.length} recalcul(s) déclenché(s), ${r.backwardJumps} recul(s) de progression` +
        (r.reachedEndMeters !== null ? `, fin à ${r.reachedEndMeters} m de l'arrivée` : ''),
    );
    for (const x of r.reroutes)
      console.log(`  recalcul à ${x.time} (${x.progressMeters} m) cap envoyé ${x.heading ?? 'aucun'}, cap GPS ${x.gpsBearing ?? '—'}`);
  }
process.exitCode = results.some((r) => r.reroutes.length) ? 1 : 0;
