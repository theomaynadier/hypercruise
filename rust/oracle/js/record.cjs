#!/usr/bin/env node
/*
 * Oracle du métier JS pour la réécriture Rust (phase 2).
 *
 * Enveloppe les fonctions exportées des modules métier, fait tourner le planificateur réel sur le
 * corpus xray (moteur Rust par défaut : rust/target/release/hc-engine), et écrit pour chaque fonction
 * des exemples {now, args, argsAfter, result} dans build/oracle-js/<module>.<fonction>.jsonl.gz.
 * --only accepte une liste de trajets séparés par des virgules.
 *
 *   node rust/oracle/js/record.cjs [--only pau-biarritz] [--max 200] [--java]
 *
 * NaN, ±Infinity et undefined sont codés {"$num":"NaN"}, {"$num":"Infinity"}, {"$undef":1}.
 */
'use strict';
const cp = require('child_process');
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');
const readline = require('readline');

const root = path.resolve(__dirname, '../../..');
process.chdir(root);
const assets = path.resolve('app/assets');
const args = process.argv.slice(2);
const opt = (n, d) => (args.includes(n) ? args[args.indexOf(n) + 1] : d);
const only = opt('--only', '');
const MAX = Number(opt('--max', '30'));
const outDir = path.resolve('build/oracle-js');
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });

global.HC = require(assets + '/core.js');
for (const f of ['toll-data', 'toll-rules', 'toll-cost', 'speed-limit', 'nav-policy', 'reroute-policy', 'main-axes', 'mix-seeds', 'mode-objectives', 'route-quality', 'compromise-options', 'extreme-optimizer'])
  require(`${assets}/${f}.js`);
const S = require(assets + '/route-selector.js');
const P = require(assets + '/local-planner.js');
const corpus = require('../../../tools/xray/corpus.cjs');

/* ---------- codage JSON sans perte ---------- */
function enc(v, seen = new WeakSet()) {
  if (v === undefined) return { $undef: 1 };
  if (typeof v === 'number') return Number.isFinite(v) ? v : { $num: String(v) };
  if (typeof v === 'function') return { $fn: 1 };
  if (v === null || typeof v !== 'object') return v;
  if (seen.has(v)) return { $cycle: 1 };
  seen.add(v);
  let out;
  if (Array.isArray(v)) out = v.map((x) => enc(x, seen));
  else if (v instanceof Map) out = { $map: [...v].map(([k, x]) => [enc(k, seen), enc(x, seen)]) };
  else if (v instanceof Set) out = { $set: [...v].map((x) => enc(x, seen)) };
  else {
    out = {};
    for (const k of Object.keys(v)) out[k] = enc(v[k], seen);
  }
  seen.delete(v);
  return out;
}

const counts = new Map();
const hashes = new Map();
function wrap(obj, modName, names) {
  for (const name of names) {
    const fn = obj[name];
    if (typeof fn !== 'function') continue;
    const key = `${modName}.${name}`;
    obj[name] = function (...a) {
      const n = counts.get(key) || 0;
      if (n >= MAX) return fn.apply(this, a);
      let before;
      try {
        before = JSON.stringify(enc(a));
      } catch (e) {
        return fn.apply(this, a);
      }
      const now = Date.now();
      const result = fn.apply(this, a);
      if (result && typeof result.then === 'function') return result;
      try {
        const after = JSON.stringify(enc(a));
        const line = JSON.stringify({ args: JSON.parse(before), argsAfter: after === before ? null : JSON.parse(after), result: enc(result) });
        const h = crypto.createHash('sha1').update(line).digest('hex');
        const seen = hashes.get(key) || new Set();
        if (!seen.has(h)) {
          seen.add(h);
          hashes.set(key, seen);
          counts.set(key, n + 1);
          fs.appendFileSync(path.join(outDir, key + '.jsonl'), '{"now":' + now + ',' + line.slice(1) + '\n');
        }
      } catch (e) {
        /* objet non sérialisable : ignoré */
      }
      return result;
    };
  }
}

const used = {
  HC: ['distance', 'cumulative', 'project', 'indexAt', 'pointAt', 'sampleRoute', 'nearRoute', 'overlap', 'distinctCorridor', 'rules', 'allowed', 'consumption', 'costBreakdown', 'comparisonRoutes'],
  HCTolls: ['quote', 'total', 'projection'],
  HCTollRules: ['evaluate', 'parisTime', 'holidays', 'scheduleMatch'],
  HCSpeedLimit: ['parse', 'resolve', 'tagMap', 'segments', 'at', 'metadataAt', 'comfort'],
  HCMainAxes: ['metrics', 'filter'],
  HCMixSeeds: ['seeds'],
  HCRouteQuality: ['check', 'defects', 'localDetours'],
  HCExtreme: ['metrics', 'compare', 'cheapest', 'seeds', 'choose'],
  HCCompromise: ['targets', 'choices', 'apply'],
  HCSelector: Object.keys(S),
  HCLocalPlanner: ['route', 'physicalKey', 'windows'],
  HCModeObjectives: ['rendement', 'generalized'],
  HCReroutePolicy: null,
  HCNavPolicy: null,
};
for (const [m, names] of Object.entries(used)) {
  const obj = global[m] || (m === 'HCSelector' ? S : m === 'HCLocalPlanner' ? P : null);
  if (obj && names) wrap(obj, m, names);
  else if (obj) wrap(obj, m, Object.keys(obj).filter((k) => typeof obj[k] === 'function'));
}
for (const k of Object.keys(global)) if (/^HC[A-Z]/.test(k) && !(k in used) && k !== 'HCTollData') console.error('module non enveloppé :', k);

/* ---------- moteur ---------- */
function startEngine() {
  const child = args.includes('--java')
    ? cp.spawn('java', ['-Xmx768m', '-cp', 'build/session-0849/classes:tests/traffic-native/lib/json-20240303.jar', 'SessionRunner0849', path.resolve('build/session-0849/data'), assets])
    : cp.spawn(path.resolve('rust/target/release/hc-engine'), [path.resolve('data/maps/benchmark-data'), path.join(assets, 'routing')]);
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
  const call = (kind, payload) =>
    new Promise((resolve, reject) => {
      pending.push({ resolve, reject });
      child.stdin.write(JSON.stringify({ kind, payload }) + '\n');
    });
  return { opened, call, stop: () => child.stdin.end() };
}

(async () => {
  const C = global.HC;
  for (const trip of corpus.trips().filter((t) => !only || only.split(',').some((o) => t.name === o))) {
    const engine = startEngine();
    await engine.opened;
    for (const extreme of [false, true]) {
      const profile = { ...C.defaults, ...trip.options, extreme };
      try {
        await P.create(engine.call).plan(trip.from, trip.to, profile, () => {});
        console.log(`${trip.name}${extreme ? ' (extremiling)' : ''} : ok`);
      } catch (e) {
        console.log(`${trip.name}${extreme ? ' (extremiling)' : ''} : ${e.message}`);
      }
    }
    engine.stop();
  }
  for (const [k, n] of [...counts].sort()) console.log(`${k}: ${n} exemples`);
  cp.execSync('gzip -1 -f ' + path.join(outDir, '*.jsonl'));
})();
