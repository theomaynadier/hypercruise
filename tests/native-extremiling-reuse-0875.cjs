/*
 * Extremiling reprend les candidats du dernier plan normal au lieu de refaire la découverte.
 * Vrai moteur (JVM, cartes de banc), trajet Pau → Biarritz sans péage.
 *
 * Contrôles :
 *  - après un plan normal, le plan Extremiling ne relance ni la recherche Rapide ni la découverte
 *    (aucun job « fast »), et rejoue au moins un candidat repris ;
 *  - son coût reste ≤ Éco (cahier §5, 0.8.69) ;
 *  - avec un moteur neuf (tracés bruts perdus), il retombe sur la découverte complète.
 *
 * Préalable : python3 tests/corridors-0849/build.py --maps-dir data/maps/benchmark-data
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
require(assets + '/extreme-optimizer.js');
const P = require(assets + '/local-planner.js');
const C = global.HC;

function engine() {
  const child = cp.spawn('java', [
    '-Xmx768m',
    '-cp',
    'build/session-0849/classes:tests/traffic-native/lib/json-20240303.jar',
    'SessionRunner0849',
    path.resolve('build/session-0849/data'),
    assets,
  ]);
  const pending = [];
  let ready;
  const opened = new Promise((r) => (ready = r));
  readline.createInterface({ input: child.stdout }).on('line', (line) => {
    if (!line.startsWith('{')) return;
    const v = JSON.parse(line);
    if (v.ready) return ready();
    const q = pending.shift();
    if (q) v.fatal ? q.reject(Error(v.fatal)) : q.resolve(v);
  });
  child.stderr.on('data', (x) => process.stderr.write(x));
  const jobs = [];
  const request = async (kind, payload) => {
    const value = await new Promise((resolve, reject) => {
      pending.push({ resolve, reject });
      child.stdin.write(JSON.stringify({ kind, payload }) + '\n');
    });
    if (kind === 'localJob') jobs.push({ tag: payload.tag, op: payload.op, mode: payload.mode, status: value.status });
    return value;
  };
  return { opened, request, jobs, stop: () => child.stdin.end() };
}

const PAU = { lat: 43.318236, lon: -0.356401 };
const BIARRITZ = { lat: 43.483364, lon: -1.558755 };
const options = { noTolls: true };

async function timed(fn) {
  const t = Date.now();
  const out = await fn();
  return { out, seconds: (Date.now() - t) / 1000 };
}

(async () => {
  const a = engine();
  try {
    await a.opened;
    const profile = { ...C.defaults, ...options };
    const normal = await timed(() => P.create(a.request).plan(PAU, BIARRITZ, profile, () => {}));
    const eco = normal.out.routes.find((r) => r.selectionRole === 'economy');
    assert(eco, 'le plan normal donne une carte Éco');
    const before = a.jobs.length;
    const extreme = await timed(() =>
      P.create(a.request).plan(PAU, BIARRITZ, { ...profile, extreme: true }, () => {}),
    );
    const xJobs = a.jobs.slice(before);
    const x = extreme.out.routes.find((r) => r.extremiling) || extreme.out.routes.find((r) => !r.isBaseline);
    assert(x, 'une carte Extremiling');
    assert(!xJobs.some((j) => j.mode === 'fast'), 'pas de nouvelle recherche Rapide : ' + xJobs.map((j) => j.tag));
    assert(
      xJobs.some((j) => j.op === 'fixed' && /-extreme$/.test(j.tag)),
      'au moins un candidat repris est rejoué à allure Extremiling',
    );
    const xc = C.costBreakdown(x, profile),
      ec = C.costBreakdown(eco, profile);
    assert(xc.complete && ec.complete, 'coûts complets');
    assert(xc.totalEuros <= ec.totalEuros + 1e-9, `Extremiling ${xc.totalEuros} € ≤ Éco ${ec.totalEuros} €`);

    // Moteur neuf : les tracés bruts ne sont plus là, la reprise doit être refusée proprement.
    const b = engine();
    try {
      await b.opened;
      const fresh = await timed(() =>
        P.create(b.request).plan(PAU, BIARRITZ, { ...profile, extreme: true }, () => {}),
      );
      assert(b.jobs.some((j) => j.mode === 'fast'), 'sans reprise possible, découverte complète');
      assert(fresh.out.routes.length >= 1, 'une carte sans reprise');
      console.log(
        `PASS reprise Extremiling : normal ${normal.seconds} s, Extremiling repris ${extreme.seconds} s ` +
          `(${xJobs.length} jobs), sans reprise ${fresh.seconds} s (${b.jobs.length} jobs) ; ` +
          `Extremiling ${xc.totalEuros.toFixed(2)} € ≤ Éco ${ec.totalEuros.toFixed(2)} €`,
      );
    } finally {
      b.stop();
    }
  } finally {
    a.stop();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
