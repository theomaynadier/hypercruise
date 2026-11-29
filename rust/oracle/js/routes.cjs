#!/usr/bin/env node
/*
 * Oracle de HCLocalPlanner.route : construit les trajets JS à partir des réponses BRouter des bandes
 * (build/oracle-tape) et écrit {args, result} dans build/oracle-js/route.build.jsonl.gz.
 *   node rust/oracle/js/routes.cjs [nombre max de trajets, défaut 400]
 */
'use strict';
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const root = path.resolve(__dirname, '../../..');
const assets = path.join(root, 'app/assets');
global.HC = require(assets + '/core.js');
for (const f of ['toll-data', 'toll-rules', 'toll-cost', 'speed-limit', 'nav-policy', 'main-axes', 'mix-seeds', 'route-quality']) require(`${assets}/${f}.js`);
const P = require(assets + '/local-planner.js');
const max = Number(process.argv[2] || 400);
const enc = (v) => JSON.parse(JSON.stringify(v, (k, x) => (k.startsWith('_') ? undefined : typeof x === 'number' && !Number.isFinite(x) ? { $num: String(x) } : x === undefined ? { $undef: 1 } : x)));
const out = [];
const tapes = fs.readdirSync(path.join(root, 'build/oracle-tape')).filter((f) => f.endsWith('.jsonl')).sort();
const profiles = [
  { ...HC.defaults },
  { ...HC.defaults, extreme: true },
  { ...HC.defaults, noTolls: true, mass: 1450, price: 1.83 },
];
let n = 0;
for (const t of tapes) {
  let reference = null;
  let refArgs = null;
  for (const line of fs.readFileSync(path.join(root, 'build/oracle-tape', t), 'utf8').split('\n')) {
    if (!line || n >= max) continue;
    const v = JSON.parse(line);
    if (v.kind !== 'localJob' || v.result.status !== 'ok') continue;
    const mode = { fast: 'fast', thermal: 'economy', compromise: 'compromise' }[v.payload.mode] || 'economy';
    for (const r of v.result.routes || []) {
      if (n >= max) break;
      const p = profiles[n % profiles.length];
      const m = p.extreme ? 'extreme' : mode;
      const seconds = n % 5 === 0 ? 1234 : undefined;
      let result;
      try {
        result = P.route(r.data, r.name, p, m, seconds);
      } catch (e) {
        result = { $error: e.message };
      }
      if (result && !result.$error && !reference && m === 'fast') {
        reference = result;
        refArgs = [r.data, r.name, p, m, seconds];
      }
      const extra = result && !result.$error ? { mainAxes: HCMainAxes.metrics(result), mixSeeds: HCMixSeeds.seeds(result), quality: HCRouteQuality.check(result, reference), reference: refArgs && enc(refArgs) } : null;
      out.push(JSON.stringify({ now: Date.now(), args: enc([r.data, r.name, p, m, seconds]), result: enc(result), extra: enc(extra) }));
      n++;
    }
  }
}
fs.mkdirSync(path.join(root, 'build/oracle-js'), { recursive: true });
fs.writeFileSync(path.join(root, 'build/oracle-js/route.build.jsonl.gz'), zlib.gzipSync(out.join('\n') + '\n', { level: 1 }));
console.log(n, 'trajets construits');
