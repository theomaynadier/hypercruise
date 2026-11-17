/*
 * Annulation d'un calcul périmé, sur le vrai moteur (JVM, cartes de banc).
 *
 * Un long plan Pau → Valdurenque tourne ; au bout de 15 s (REPLACE_AFTER_MS) on lance un plan court (Pau centre).
 * Avant 0.8.75, l'ouverture de la nouvelle session attendait la fin du job en cours sur le fil
 * unique de calcul, puis l'ancien plan continuait jusqu'à 110 s. Attendu : le premier job du
 * nouveau plan répond en quelques secondes, l'ancien plan se termine en « Calcul annulé ».
 *
 * Préalable : python3 tests/corridors-0849/build.py --maps-dir data/maps/benchmark-data
 * SERIAL=1 rejoue l'ancien pont (ouverture sur le fil de calcul) pour comparer.
 */
'use strict';
const cp = require('child_process');
const path = require('path');
const readline = require('readline');
const assert = require('assert/strict');

const assets = path.resolve('app/assets');
global.HC = require(assets + '/core.js');
require(assets + '/toll-data.js');
require(assets + '/toll-cost.js');
require(assets + '/main-axes.js');
require(assets + '/mix-seeds.js');
require(assets + '/compromise-options.js');
require(assets + '/route-selector.js');
const P = require(assets + '/local-planner.js');
const C = global.HC;

const classpath = 'build/session-0849/classes:tests/traffic-native/lib/json-20240303.jar';
const child = cp.spawn('java', ['-Xmx768m', '-cp', classpath, 'BridgeRunner0875', path.resolve('build/session-0849/data'), assets], {
  env: process.env,
});
child.stderr.on('data', (x) => process.stderr.write(x));

const pending = new Map();
let ready;
const opened = new Promise((r) => (ready = r));
let next = 0;
readline.createInterface({ input: child.stdout }).on('line', (line) => {
  if (!line.startsWith('{')) return;
  const v = JSON.parse(line);
  if (v.ready) return ready();
  const q = pending.get(v.id);
  if (!q) return;
  pending.delete(v.id);
  v.ok ? q.resolve(v.value) : q.reject(Error(v.error));
});
child.on('exit', (code) => {
  for (const q of pending.values()) q.reject(Error('Pont natif fermé ' + code));
});

const t0 = Date.now();
const log = [];
function request(kind, payload) {
  const id = String(++next);
  const sent = Date.now();
  return new Promise((resolve, reject) => {
    pending.set(id, { resolve, reject });
    child.stdin.write(JSON.stringify({ id, kind, payload }) + '\n');
  }).then((value) => {
    log.push({ kind, tag: payload.tag || '', session: payload.session || value.session, sent, ms: Date.now() - sent, status: value.status });
    return value;
  });
}

const PAU = { lat: 43.318236, lon: -0.356401 };
const VALDURENQUE = { lat: 43.569791, lon: 2.308997 };
const PAU_CENTRE = { lat: 43.294503, lon: -0.37087 };
const profile = { ...C.defaults };
const AFTER = Number(process.env.REPLACE_AFTER_MS || 15000);

(async () => {
  try {
    await opened;
    const planner = P.create(request);
    const long = planner.plan(PAU, VALDURENQUE, profile, () => {}).then(
      (r) => ({ ok: true, r, at: Date.now() - t0 }),
      (e) => ({ ok: false, e, at: Date.now() - t0 }),
    );
    await new Promise((r) => setTimeout(r, AFTER));
    const replaced = Date.now();
    const short = await P.create(request).plan(PAU, PAU_CENTRE, profile, () => {});
    const shortMs = Date.now() - replaced;
    const firstNewJob = log.find((j) => j.kind === 'localJob' && j.sent >= replaced);
    const firstJobDone = firstNewJob ? firstNewJob.sent + firstNewJob.ms - replaced : Infinity;
    const old = await long;
    const summary = {
      serial: process.env.SERIAL === '1',
      firstNewJobAnsweredMs: firstJobDone,
      shortPlanMs: shortMs,
      shortCards: short.routes.length,
      oldPlan: old.ok ? 'terminé (' + old.r.routes.length + ' cartes)' : old.e.message,
      oldPlanEndedAtMs: old.at,
    };
    console.log(JSON.stringify(summary));
    assert(short.routes.length >= 1, 'le plan court donne au moins Rapide');
    assert(!old.ok && old.e.cancelled, "l'ancien plan finit en « Calcul annulé » : " + summary.oldPlan);
    assert(firstJobDone < 8000, 'premier job du nouveau plan servi en moins de 8 s : ' + firstJobDone + ' ms');
    assert(old.at < AFTER + shortMs + 8000, "l'ancien plan rend la main rapidement : " + old.at + ' ms');
    console.log('PASS annulation : nouveau calcul servi en ' + firstJobDone + ' ms, ancien plan annulé');
  } finally {
    child.stdin.end();
  }
})().catch((e) => {
  console.error(e);
  child.kill();
  process.exitCode = 1;
});
