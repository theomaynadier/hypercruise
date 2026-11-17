#!/usr/bin/env node
/*
 * Banc de planification : le vrai moteur BRouter (JVM) sur cartes RD5, des trajets fixes, un tableau.
 *
 *   python3 tests/corridors-0849/build.py --maps-dir data/maps/benchmark-data   # une fois
 *   npm run bench                         # une passe, écrit docs/bench/<version>.{json,md}
 *   npm run bench -- --passes 2           # deux passes : mesure aussi la stabilité
 *   npm run bench -- --only orthez        # trajets dont le nom contient « orthez »
 *
 * Aucun trajet n'est inventé : coordonnées reprises des bancs historiques (evidence/corridors-08xx).
 * Les cartes couvrent W5_N40 et E0_N40 (lat 40–45, lon −5–5) : Brive (lat 45,16) est hors couverture.
 * Les chiffres dépendent des cartes et des grilles de tarifs : comparer avant/après sur les mêmes.
 */
'use strict';
const cp = require('child_process');
const fs = require('fs');
const path = require('path');
const readline = require('readline');

const root = path.resolve(__dirname, '../..');
process.chdir(root);
const assets = path.resolve(process.env.ASSETS_DIR || 'app/assets');
global.HC = require(assets + '/core.js');
require(assets + '/toll-data.js');
require(assets + '/toll-cost.js');
require(assets + '/main-axes.js');
require(assets + '/mix-seeds.js');
require(assets + '/compromise-options.js');
const S = require(assets + '/route-selector.js');
const P = require(assets + '/local-planner.js');
const C = global.HC;

const args = process.argv.slice(2);
const opt = (name, fallback) => (args.includes(name) ? args[args.indexOf(name) + 1] : fallback);
const passes = Number(opt('--passes', 1));
const only = opt('--only', '');
const version = fs
  .readFileSync('app/AndroidManifest.xml', 'utf8')
  .match(/android:versionName="([^"]+)"/)[1];

const PAU = { lat: 43.318236, lon: -0.356401, label: 'Pau, rue Ronsard' };
const BIARRITZ = { lat: 43.483364, lon: -1.558755, label: 'Biarritz' };
const VALDURENQUE = { lat: 43.569791, lon: 2.308997, label: 'Valdurenque' };
const ORTHEZ_A = { lat: 43.463016, lon: -0.700294, label: 'Orthez (est)' };
const ORTHEZ_B = { lat: 43.506944, lon: -0.859081, label: 'Orthez (ouest)' };
const PAU_CENTRE = { lat: 43.294503, lon: -0.37087, label: 'Pau, centre' };

const trips = [
  { name: 'pau-biarritz', from: PAU, to: BIARRITZ, options: {} },
  { name: 'pau-biarritz-sans-peage', from: PAU, to: BIARRITZ, options: { noTolls: true } },
  { name: 'pau-valdurenque', from: PAU, to: VALDURENQUE, options: {} },
  { name: 'pau-valdurenque-gros-axes', from: PAU, to: VALDURENQUE, options: { forceMainAxes: true } },
  { name: 'valdurenque-pau', from: VALDURENQUE, to: PAU, options: {} },
  { name: 'orthez', from: ORTHEZ_A, to: ORTHEZ_B, options: {} },
  { name: 'orthez-gros-axes', from: ORTHEZ_A, to: ORTHEZ_B, options: { forceMainAxes: true } },
  { name: 'pau-urbain', from: PAU, to: PAU_CENTRE, options: {} },
].filter((t) => t.name.includes(only));

/* ---------- moteur natif ---------- */

function startEngine() {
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
  child.stderr.on('data', () => {});
  child.on('exit', (code) => pending.splice(0).forEach((q) => q.reject(Error('moteur arrêté ' + code))));
  const call = (kind, payload) =>
    new Promise((resolve, reject) => {
      pending.push({ resolve, reject });
      child.stdin.write(JSON.stringify({ kind, payload }) + '\n');
    });
  return { opened, call, stop: () => child.stdin.end() };
}

/* ---------- mesures ---------- */

const money = (x) => (Number.isFinite(x) ? Math.round(x * 100) / 100 : null);
const role = (r) =>
  r.isBaseline ? 'rapide' : r.mode === 'extreme' || r.extremiling ? 'extremiling' : r.selectionRole || r.mode;

function describe(r, profile) {
  const cost = C.costBreakdown(r, profile);
  return {
    role: role(r),
    label: r.label || null,
    km: Math.round(r.km * 10) / 10,
    minutes: Math.round(r.seconds / 6) / 10,
    liters: Number.isFinite(r.nativeFuel?.liters) ? Math.round(r.nativeFuel.liters * 1000) / 1000 : null,
    complete: !!cost.complete,
    totalEuros: cost.complete ? money(cost.totalEuros) : null,
    tollEuros: cost.complete ? money(cost.tollEuros) : null,
    fuelEuros: money(cost.fuelEuros),
    recommended: !!r.compromiseChoice?.recommended,
    signature: geometrySignature(r),
  };
}

/** Empreinte courte de la géométrie, pour comparer deux passes sans stocker les tracés. */
function geometrySignature(r) {
  const c = r.coordinates || [];
  const pick = [0, 0.25, 0.5, 0.75, 1].map((f) => c[Math.min(c.length - 1, Math.floor(f * (c.length - 1)))]);
  return pick.map((p) => (p ? p[0].toFixed(3) + ',' + p[1].toFixed(3) : '-')).join(' ');
}

async function plan(engine, trip, extreme) {
  const profile = { ...C.defaults, ...trip.options, extreme };
  const jobs = [];
  const started = Date.now();
  let firstFast = null;
  const request = async (kind, payload) => {
    const result = await engine.call(kind, payload);
    if (kind === 'localJob') {
      jobs.push({ tag: payload.tag, op: payload.op, mode: payload.mode, status: result.status });
      if (payload.mode === 'fast' && result.status === 'ok' && firstFast === null)
        firstFast = Date.now() - started;
    }
    return result;
  };
  let out;
  try {
    out = await P.create(request).plan(trip.from, trip.to, profile, () => {});
  } catch (e) {
    return { failed: e.message, seconds: (Date.now() - started) / 1000, jobs: jobs.length };
  }
  const summary = out.diagnostics?.candidateSummary || [];
  return {
    seconds: Math.round((Date.now() - started) / 100) / 10,
    firstFastSeconds: firstFast === null ? null : Math.round(firstFast / 100) / 10,
    jobs: jobs.length,
    jobsFailed: jobs.filter((j) => j.status !== 'ok').length,
    candidates: summary.length,
    errors: out.errors || [],
    cards: out.routes.map((r) => describe(r, profile)),
    reference: out.reference?.route ? describe(out.reference.route, profile) : null,
    compromiseOptions: (out.compromiseOptions || []).map((r) => describe(r, profile)),
    _routes: out.routes,
    _profile: profile,
  };
}

/* ---------- anomalies ---------- */

function anomalies(normal, extreme) {
  const found = [];
  if (normal.failed) found.push('calcul normal en échec : ' + normal.failed);
  if (extreme?.failed) found.push('calcul Extremiling en échec : ' + extreme.failed);
  if (normal.failed) return found;
  const cards = normal.cards;
  const by = (r) => cards.find((c) => c.role === r);
  for (const c of [...cards, ...normal.compromiseOptions])
    if (!c.complete && c.role !== 'rapide') found.push(`${c.label || c.role} : coût incomplet`);
  // Deux cartes sur le même tracé (même géométrie, vitesse différente).
  const rs = normal._routes;
  for (let i = 0; i < rs.length; i++)
    for (let j = i + 1; j < rs.length; j++)
      if (!S.distinct({ active: rs[i] }, { active: rs[j] }))
        found.push(`doublon : ${cards[i].label} et ${cards[j].label} suivent le même tracé`);
  const eco = by('economy'),
    fast = normal.reference || by('rapide'),
    middle = by('compromise');
  if (middle && eco && fast && middle.complete && eco.complete && fast.complete) {
    if (middle.totalEuros < eco.totalEuros || middle.totalEuros > fast.totalEuros)
      found.push(`Compromis hors de l'intervalle de coût Éco–Rapide (${middle.totalEuros} €)`);
    if (middle.minutes > eco.minutes || middle.minutes < fast.minutes - 0.1)
      found.push(`Compromis hors de l'intervalle de durée Éco–Rapide (${middle.minutes} min)`);
  }
  // Une carte plus lente ET pas moins chère que Rapide n'apporte rien à l'utilisateur.
  for (const c of cards)
    if (c.role !== 'rapide' && fast?.complete && c.complete && c.minutes > fast.minutes && c.totalEuros >= fast.totalEuros)
      found.push(`${c.label} dominée : plus lente et pas moins chère que Rapide`);
  const flagged = [...cards, ...normal.compromiseOptions].filter((c) => c.recommended);
  if (flagged.length && !middle) found.push('badge « Recommandé » sans carte Compromis');
  if (extreme && !extreme.failed && eco?.complete) {
    const x = extreme.cards.find((c) => c.role === 'extremiling') || extreme.cards[0];
    if (x?.complete && x.totalEuros > eco.totalEuros + 0.005)
      found.push(`Extremiling plus cher qu'Éco (${x.totalEuros} € contre ${eco.totalEuros} €)`);
    if (x && Number.isFinite(x.liters) && Number.isFinite(eco.liters) && x.liters > eco.liters + 0.005)
      found.push(`Extremiling consomme plus qu'Éco (${x.liters} L contre ${eco.liters} L)`);
    const xr = extreme._routes.find((r) => role(r) === 'extremiling') || extreme._routes[0],
      fr = normal._routes.find((r) => r.isBaseline);
    if (xr && fr && !S.distinct({ active: xr }, { active: fr }))
      found.push('Extremiling suit le tracé de Rapide');
  }
  return found;
}

/* ---------- rapport ---------- */

const strip = (run) => {
  if (!run) return run;
  const { _routes, _profile, ...rest } = run;
  return rest;
};

function markdown(report) {
  const lines = [
    `# Banc de planification — Hypercruise ${report.version}`,
    '',
    `${report.date} · ${report.passes} passe(s) · cartes ${report.maps} · moteur JVM réel, sans trafic.`,
    'Estimations simulées sur fixture de cartes : ni relevé de réservoir, ni temps promis sur la route.',
    '',
    '| Trajet | Rapide | Éco | Compromis | Extremiling | Autres cartes | Calcul | Anomalies |',
    '|---|---|---|---|---|---|---|---|',
  ];
  const cell = (c) =>
    c ? `${c.totalEuros ?? '?'} € · ${c.tollEuros ?? '?'} € péage · ${c.minutes} min` : '—';
  for (const t of report.trips) {
    const n = t.passes[0].normal,
      x = t.passes[0].extreme;
    if (n.failed) {
      lines.push(`| ${t.name} | échec | | | | | ${n.seconds} s | ${n.failed} |`);
      continue;
    }
    const by = (r) => n.cards.find((c) => c.role === r);
    const xc = x && !x.failed ? x.cards.find((c) => c.role === 'extremiling') || x.cards[0] : null;
    lines.push(
      `| ${t.name} | ${cell(n.reference || by('rapide'))} | ${cell(by('economy'))} | ${cell(by('compromise'))} | ${cell(xc)} | ${n.cards.filter((c) => !['rapide', 'economy', 'compromise'].includes(c.role)).length} | ` +
        `${n.seconds} s (Rapide à ${n.firstFastSeconds ?? '?'} s), ${n.jobs} jobs | ` +
        `${t.anomalies.length ? t.anomalies.join(' ; ') : 'aucune'} |`,
    );
  }
  if (report.passes > 1) {
    lines.push('', '## Stabilité entre passes', '');
    for (const t of report.trips) lines.push(`- ${t.name} : ${t.stable ? 'cartes identiques' : 'cartes différentes'}`);
  }
  lines.push('', 'Détail complet (cartes, variantes Compromis, erreurs) : fichier JSON voisin.', '');
  return lines.join('\n');
}

(async () => {
  if (!fs.existsSync('build/session-0849/classes/SessionRunner0849.class')) {
    console.error('Moteur de test absent : python3 tests/corridors-0849/build.py --maps-dir data/maps/benchmark-data');
    process.exit(2);
  }
  const report = {
    version,
    date: new Date().toISOString().slice(0, 16).replace('T', ' '),
    passes,
    maps: fs.readdirSync('build/session-0849/data/segments').filter((f) => f.endsWith('.rd5')).join(', '),
    trips: [],
  };
  for (const trip of trips) {
    const entry = { name: trip.name, options: trip.options, passes: [], anomalies: [] };
    for (let pass = 0; pass < passes; pass++) {
      // Un moteur neuf par trajet et par passe : pas de cache partagé qui fausserait les temps.
      const engine = startEngine();
      await engine.opened;
      try {
        const normal = await plan(engine, trip, false);
        const extreme = await plan(engine, trip, true);
        if (pass === 0) entry.anomalies = anomalies(normal, extreme);
        entry.passes.push({ normal: strip(normal), extreme: strip(extreme) });
        console.log(
          `${trip.name} passe ${pass + 1} : ${normal.failed ? 'échec' : normal.cards.length + ' cartes'}, ` +
            `${normal.seconds} s + ${extreme.seconds} s, anomalies ${entry.anomalies.length}`,
        );
      } finally {
        engine.stop();
      }
    }
    if (passes > 1) {
      const key = (p) => JSON.stringify((p.normal.cards || []).map((c) => [c.role, c.totalEuros, c.signature]));
      entry.stable = entry.passes.every((p) => key(p) === key(entry.passes[0]));
    }
    report.trips.push(entry);
  }
  fs.mkdirSync('docs/bench', { recursive: true });
  const base = 'docs/bench/' + version + (only ? '-' + only : '');
  fs.writeFileSync(base + '.json', JSON.stringify(report, null, 2) + '\n');
  fs.writeFileSync(base + '.md', markdown(report));
  console.log('Écrit : ' + base + '.md');
})().catch((e) => {
  console.error(e);
  process.exit(1);
});
