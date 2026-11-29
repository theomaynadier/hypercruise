#!/usr/bin/env node
/*
 * Radiographie des itinéraires sur le vrai moteur (JVM, cartes RD5 du banc).
 *
 *   python3 tests/corridors-0849/build.py --maps-dir "$PWD/data/maps/benchmark-data"   # une fois
 *   node tools/xray/xray.cjs                       # tout le corpus (≈ 1 h)
 *   node tools/xray/xray.cjs --only pau-biarritz   # trajets dont le nom contient ce texte
 *   node tools/xray/xray.cjs --no-extreme          # sans le calcul Extremiling
 *   node tools/xray/xray.cjs --tag apres-etape1    # suffixe des fichiers de sortie
 *
 * Sorties : docs/bench/xray-<version>[-tag].{md,json} (résumé, sans géométrie) et
 * build/test-output/xray/<version>[-tag]/index.html (cartes de chaque trajet, défauts en couleur).
 * Rien n'est inventé : chaque défaut vient des tags OSM que le moteur a renvoyés pour le tracé.
 */
'use strict';
const cp = require('child_process');
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');
const readline = require('readline');

const root = path.resolve(__dirname, '../..');
process.chdir(root);
const assets = path.resolve(process.env.ASSETS_DIR || 'app/assets');
global.HC = require(assets + '/core.js');
for (const f of ['toll-data', 'toll-cost', 'main-axes', 'mix-seeds', 'compromise-options']) require(`${assets}/${f}.js`);
const S = require(assets + '/route-selector.js');
const P = require(assets + '/local-planner.js');
const C = global.HC;
const { analyze } = require('./analyze.cjs');
const corpus = require('./corpus.cjs');
const rules = require('./rules.cjs');

const args = process.argv.slice(2);
const opt = (name, fallback) => (args.includes(name) ? args[args.indexOf(name) + 1] : fallback);
const only = opt('--only', '');
const tag = opt('--tag', '');
const withExtreme = !args.includes('--no-extreme');
const version = fs.readFileSync('app/AndroidManifest.xml', 'utf8').match(/android:versionName="([^"]+)"/)[1];
const stem = `xray-${version}${tag ? '-' + tag : ''}`;
const outDir = path.join('build/test-output/xray', stem.replace(/^xray-/, ''));

/* ---------- tags bruts du moteur ---------- */

const key = (r) => crypto.createHash('sha1').update(JSON.stringify(r.coordinates)).digest('hex');
const tagStore = new Map();
global.HCRouteHook = (r, prop) => tagStore.set(key(r), { messages: prop.messages, source: r.label });

/* ---------- bande d'enregistrement (oracle de la réécriture Rust) ----------
 * XRAY_TAPE=<dossier> : chaque appel au moteur (requête + réponse) est ajouté à
 * <dossier>/<trajet>[-extreme].jsonl. Le moteur Rust rejoue ces requêtes et compare ses réponses.
 */
function tape(trip, extreme, kind, payload, result) {
  const dir = process.env.XRAY_TAPE;
  if (!dir) return;
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, `${trip.name}${extreme ? '-extreme' : ''}.jsonl`);
  fs.appendFileSync(file, JSON.stringify({ kind, payload, result }) + '\n');
}

/* ---------- moteur ---------- */

function startEngine() {
  // XRAY_ENGINE=rust : moteur Rust (rust/target/release/hc-engine), même protocole que le runner Java.
  const child =
    process.env.XRAY_ENGINE === 'rust'
      ? cp.spawn(path.resolve('rust/target/release/hc-engine'), [
          path.resolve('build/session-0849/data/segments'),
          path.join(assets, 'routing'),
        ])
      : cp.spawn('java', [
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

const role = (r) =>
  r.isBaseline ? 'rapide' : r.mode === 'extreme' || r.extremiling ? 'extremiling' : r.selectionRole || r.mode;
const money = (x) => (Number.isFinite(x) ? Math.round(x * 100) / 100 : null);

function describe(r, profile, origin) {
  const cost = C.costBreakdown(r, profile);
  const stored = tagStore.get(key(r));
  const { metrics, flags } = analyze(r, stored?.messages);
  return {
    id: key(r).slice(0, 10),
    origin,
    source: stored?.source || null,
    role: role(r),
    label: r.label || null,
    minutes: Math.round(r.seconds / 6) / 10,
    liters: Number.isFinite(r.nativeFuel?.liters) ? Math.round(r.nativeFuel.liters * 1000) / 1000 : null,
    complete: !!cost.complete,
    totalEuros: cost.complete ? money(cost.totalEuros) : null,
    tollEuros: cost.complete ? money(cost.tollEuros) : null,
    fuelEuros: money(cost.fuelEuros),
    metrics,
    flags,
    _coords: thin(r.coordinates),
  };
}

/** Géométrie allégée pour la carte : un point tous les 30 m environ. */
function thin(coords) {
  const out = [coords[0]];
  let last = coords[0];
  for (const p of coords.slice(1)) {
    const d = Math.hypot((p[0] - last[0]) * 111000, (p[1] - last[1]) * 80000);
    if (d > 30) out.push((last = p));
  }
  if (out.at(-1) !== coords.at(-1)) out.push(coords.at(-1));
  return out.map((p) => [Math.round(p[0] * 1e5) / 1e5, Math.round(p[1] * 1e5) / 1e5]);
}

async function plan(engine, trip, extreme) {
  const profile = { ...C.defaults, ...trip.options, extreme };
  const started = Date.now();
  let jobs = 0,
    firstFast = null;
  const log = [];
  const request = async (kind, payload) => {
    const result = await engine.call(kind, payload);
    tape(trip, extreme, kind, payload, result);
    if (kind === 'localJob') {
      jobs++;
      log.push({ tag: payload.tag, op: payload.op, mode: payload.mode, nogo: payload.nogo || '', ms: result.ms, status: result.status, error: result.error || undefined, from: payload.from, to: payload.to });
      if (payload.mode === 'fast' && result.status === 'ok' && firstFast === null) firstFast = Date.now() - started;
    }
    return result;
  };
  try {
    const out = await P.create(request).plan(trip.from, trip.to, profile, () => {});
    return { out, profile, seconds: (Date.now() - started) / 1000, firstFast: firstFast / 1000, jobs, log };
  } catch (e) {
    return { failed: e.message, seconds: (Date.now() - started) / 1000, jobs, log };
  }
}

/* ---------- un trajet ---------- */

async function runTrip(trip) {
  tagStore.clear();
  const engine = startEngine();
  await engine.opened;
  const normal = await plan(engine, trip, false);
  const extreme = withExtreme && !normal.failed ? await plan(engine, trip, true) : null;
  engine.stop();
  const entry = {
    name: trip.name,
    family: trip.family,
    from: trip.from.label,
    to: trip.to.label,
    options: trip.options,
    seconds: Math.round(normal.seconds * 10) / 10,
    firstFastSeconds: normal.firstFast ? Math.round(normal.firstFast * 10) / 10 : null,
    jobs: normal.jobs,
    extremeSeconds: extreme ? Math.round(extreme.seconds * 10) / 10 : null,
    failed: normal.failed || null,
    jobLog: normal.log,
    routes: [],
  };
  if (normal.failed) return entry;
  const seen = new Map();
  const add = (r, profile, origin) => {
    const k = key(r);
    if (seen.has(k)) {
      seen.get(k).origin += ', ' + origin;
      return;
    }
    const d = describe(r, profile, origin);
    seen.set(k, d);
    entry.routes.push(d);
  };
  const o = normal.out;
  if (o.reference?.route) add(o.reference.route, normal.profile, 'référence');
  o.routes.forEach((r) => add(r, normal.profile, 'carte'));
  (o.compromiseOptions || []).forEach((r) => add(r, normal.profile, 'choix compromis'));
  if (extreme && !extreme.failed) extreme.out.routes.forEach((r) => add(r, extreme.profile, 'extremiling'));
  entry.candidates = o.diagnostics?.candidateSummary?.length ?? null;
  entry.rules = rules.compare(entry.routes);
  return entry;
}

/* ---------- rapports ---------- */

const ROLE_FR = {
  rapide: 'Rapide',
  economy: 'Éco',
  compromise: 'Compromis',
  extremiling: 'Extremiling',
  variant: 'Variante',
};
const fr = (r) => ROLE_FR[r] || r;

function markdown(report) {
  const L = [
    `# Radiographie des itinéraires — Hypercruise ${report.version}${tag ? ' (' + tag + ')' : ''}`,
    '',
    `${report.date} · moteur JVM réel, cartes ${report.maps}, sans trafic · ${report.trips.length} trajets.`,
    'Défauts mesurés sur les tags OSM renvoyés par le moteur pour chaque tracé (`tools/xray/analyze.cjs`).',
    'Cartes interactives : `build/test-output/xray/…/index.html` (non versionnées, à régénérer).',
    '',
    '## Synthèse',
    '',
  ];
  const all = report.trips.flatMap((t) => t.routes.map((r) => ({ ...r, trip: t.name })));
  const shown = all.filter((r) => r.origin.includes('carte') || r.origin.includes('référence') || r.origin.includes('extremiling'));
  const count = (f) => shown.filter(f).length;
  const sum = (f) => shown.reduce((a, r) => a + f(r), 0);
  L.push(
    `| Mesure (cartes affichées et Extremiling, ${shown.length} tracés) | Valeur |`,
    '|---|---|',
    `| Tracés avec contre-sens explicite | ${count((r) => r.metrics.wrongWayM > 0)} (${sum((r) => r.metrics.wrongWayM)} m au total) |`,
    `| Tracés avec accès interdit | ${count((r) => r.metrics.forbiddenM > 0)} |`,
    `| Tracés avec demi-tour (hors 300 m des extrémités) | ${count((r) => r.metrics.uTurns > 0)} |`,
    `| Tracés avec boucle | ${count((r) => r.metrics.loops > 0)} |`,
    `| Tracés avec détour suspect | ${count((r) => r.metrics.suspects > 0)} |`,
    `| Tracés avec > 300 m de petites routes hors extrémités | ${count((r) => r.metrics.smallMiddleM > 300)} |`,
    `| Petites routes hors extrémités, total | ${(sum((r) => r.metrics.smallMiddleM) / 1000).toFixed(1)} km |`,
    `| Temps de calcul (normal) médian / max | ${median(report.trips.map((t) => t.seconds))} s / ${Math.max(...report.trips.map((t) => t.seconds))} s |`,
    `| Temps de calcul Extremiling médian / max | ${median(report.trips.map((t) => t.extremeSeconds).filter(Number.isFinite))} s / ${Math.max(0, ...report.trips.map((t) => t.extremeSeconds).filter(Number.isFinite))} s |`,
    '',
    '## Par trajet',
    '',
    '| Trajet | Carte | € (péage) | min | Rendement vs Rapide | Contre-sens | Demi-tours | Boucles | Détours | Petites routes | Villages | Feux/stops | Manœuvres /10 km | Passages autoroute |',
    '|---|---|---|---|---|---|---|---|---|---|---|---|---|---|',
  );
  for (const t of report.trips) {
    if (t.failed) {
      L.push(`| ${t.name} | échec : ${t.failed} | | | | | | | | | | | | |`);
      continue;
    }
    const fast = t.routes.find((r) => r.role === 'rapide' || r.origin.includes('référence'));
    for (const r of t.routes.filter((r) => !r.origin.startsWith('choix compromis') || r.origin.includes('carte'))) {
      const m = r.metrics;
      const rend = rules.rendement(fast, r);
      L.push(
        `| ${t.name} | ${fr(r.role)}${r.label && !ROLE_FR[r.role] ? ' ' + r.label : ''} | ${r.totalEuros ?? '?'} (${r.tollEuros ?? '?'}) | ${r.minutes} | ${rend === null ? '—' : rend + ' €/h'} | ${m.wrongWayM ? m.wrongWayM + ' m' : '0'} | ${m.uTurns} | ${m.loops} | ${m.suspects} | ${m.smallMiddleM} m | ${m.villages} | ${m.signals + m.stops} | ${m.maneuversPer10km} | ${m.motorwayRuns} |`,
      );
    }
  }
  L.push('', '## Règles de rendement (docs/MOTEUR-MODES.md §4.9) appliquées aux tracés trouvés', '');
  L.push(
    'Même ensemble de tracés, rôles redistribués selon les seuils (Éco 10 €/h, Compromis 20 €/h, Extremiling 5 €/h au-delà d’Éco, garde-fous de durée). Aucun tracé n’est supprimé : on compte les rôles remplis.',
    '',
    '| Trajet | Cartes aujourd’hui | Rôles avec les règles | Éco | Compromis | Extremiling | Remarque |',
    '|---|---|---|---|---|---|---|',
  );
  for (const t of report.trips.filter((t) => !t.failed)) {
    const x = t.rules;
    L.push(
      `| ${t.name} | ${x.today} | ${x.filled} | ${x.eco ? `${x.eco.euros} € · ${x.eco.minutes} min` : '—'} | ${x.compromise ? `${x.compromise.euros} € · ${x.compromise.minutes} min` : '—'} | ${x.extremiling ? `${x.extremiling.euros} € · ${x.extremiling.minutes} min` : '—'} | ${x.notes.join(' ; ')} |`,
    );
  }
  L.push('');
  return L.join('\n');
}

function median(xs) {
  const s = xs.filter(Number.isFinite).sort((a, b) => a - b);
  return s.length ? s[Math.floor(s.length / 2)] : null;
}

const COLORS = { rapide: '#2563eb', economy: '#0d9488', compromise: '#d97706', extremiling: '#7c3aed', variant: '#6b7280' };
const FLAG_COLORS = {
  'contre-sens': '#dc2626',
  'accès interdit': '#dc2626',
  'demi-tour': '#dc2626',
  'demi-tour annoncé': '#dc2626',
  boucle: '#ea580c',
  'détour suspect': '#ea580c',
  'petite route': '#ca8a04',
  village: '#64748b',
};

function tripHtml(t) {
  const data = t.routes.map((r) => ({
    name: `${fr(r.role)} — ${r.totalEuros ?? '?'} € · ${r.minutes} min (${r.origin})`,
    color: COLORS[r.role] || '#9ca3af',
    coords: r._coords,
    flags: r.flags.map((f) => ({ kind: f.kind, point: f.point, detail: f.detail, color: FLAG_COLORS[f.kind] || '#000' })),
  }));
  return `<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${t.name} — radiographie</title>
<link rel="stylesheet" href="https://cdnjs.cloudflare.com/ajax/libs/leaflet/1.9.4/leaflet.min.css">
<script src="https://cdnjs.cloudflare.com/ajax/libs/leaflet/1.9.4/leaflet.min.js"></script>
<style>html,body{margin:0;height:100%;font:14px system-ui,sans-serif}#map{height:100%}.legend{background:#fff;padding:8px 10px;border-radius:6px;line-height:1.5}.dot{display:inline-block;width:10px;height:10px;border-radius:50%;margin-right:6px}</style>
</head><body><div id="map"></div><script>
const data=${JSON.stringify(data)};
const map=L.map('map');L.tileLayer('https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png',{maxZoom:19,attribution:'© OpenStreetMap'}).addTo(map);
const layers={};let bounds=null;
for(const r of data){const g=L.layerGroup();const line=L.polyline(r.coords,{color:r.color,weight:5,opacity:.75}).bindPopup(r.name).addTo(g);
for(const f of r.flags){L.circleMarker(f.point,{radius:f.kind==='village'?4:7,color:f.color,fillColor:f.color,fillOpacity:.9}).bindPopup('<b>'+f.kind+'</b><br>'+f.detail+'<br><i>'+r.name+'</i>').addTo(g);}
g.addTo(map);layers['<span class="dot" style="background:'+r.color+'"></span>'+r.name]=g;bounds=bounds?bounds.extend(line.getBounds()):line.getBounds();}
if(bounds)map.fitBounds(bounds);L.control.layers(null,layers,{collapsed:false}).addTo(map);
const lg=L.control({position:'bottomleft'});lg.onAdd=()=>{const d=L.DomUtil.create('div','legend');d.innerHTML=${JSON.stringify(
    Object.entries(FLAG_COLORS)
      .map(([k, c]) => `<span class="dot" style="background:${c}"></span>${k}`)
      .join('<br>'),
  )};return d};lg.addTo(map);
</script></body></html>`;
}

function indexHtml(report) {
  const rows = report.trips
    .map((t) => {
      if (t.failed) return `<tr><td>${t.name}</td><td colspan="6">échec : ${t.failed}</td></tr>`;
      const bad = t.routes.reduce(
        (a, r) => a + (r.metrics.wrongWayM > 0) + r.metrics.uTurns + r.metrics.loops + r.metrics.suspects,
        0,
      );
      const small = Math.max(...t.routes.map((r) => r.metrics.smallMiddleM));
      return `<tr><td><a href="${t.name}.html">${t.name}</a></td><td>${t.family}</td><td>${t.routes.length}</td><td>${bad}</td><td>${small} m</td><td>${t.seconds} s</td><td>${t.rules.notes.join(' ; ')}</td></tr>`;
    })
    .join('\n');
  return `<!doctype html><html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Radiographie ${report.version}</title>
<style>body{font:14px system-ui,sans-serif;margin:16px;color:#111;background:#fff}table{border-collapse:collapse}td,th{border-bottom:1px solid #ddd;padding:6px 10px;text-align:left}</style></head><body>
<h1>Radiographie des itinéraires — ${report.version}${tag ? ' (' + tag + ')' : ''}</h1><p>${report.date} · ${report.trips.length} trajets. Points rouges : contre-sens, accès interdit, demi-tour. Orange : boucle, détour suspect. Jaune : petite route hors extrémités. Gris : village.</p>
<table><tr><th>Trajet</th><th>Famille</th><th>Tracés</th><th>Défauts graves</th><th>Petites routes max</th><th>Calcul</th><th>Règles €/h</th></tr>${rows}</table></body></html>`;
}

/* ---------- principal ---------- */

(async () => {
  if (!fs.existsSync('build/session-0849/classes/SessionRunner0849.class')) {
    console.error('Moteur de test absent : python3 tests/corridors-0849/build.py --maps-dir "$PWD/data/maps/benchmark-data"');
    process.exit(2);
  }
  const trips = corpus.trips().filter((t) => t.name.includes(only));
  const report = {
    version,
    tag,
    date: new Date().toISOString().slice(0, 16).replace('T', ' '),
    maps: fs.readdirSync('build/session-0849/data/segments').filter((f) => f.endsWith('.rd5')).join(', '),
    trips: [],
  };
  fs.mkdirSync(outDir, { recursive: true });
  for (const trip of trips) {
    process.stdout.write(`${trip.name} … `);
    const entry = await runTrip(trip);
    console.log(entry.failed ? 'échec ' + entry.failed : `${entry.routes.length} tracés, ${entry.seconds} s`);
    fs.writeFileSync(path.join(outDir, trip.name + '.html'), tripHtml(entry));
    report.trips.push(entry);
    // Écrit au fur et à mesure : un arrêt en cours de route garde ce qui est mesuré.
    const lean = { ...report, trips: report.trips.map((t) => ({ ...t, routes: t.routes.map(({ _coords, ...r }) => r) })) };
    fs.writeFileSync(`docs/bench/${stem}.json`, JSON.stringify(lean, null, 1));
    fs.writeFileSync(`docs/bench/${stem}.md`, markdown(report));
    fs.writeFileSync(path.join(outDir, 'index.html'), indexHtml(report));
  }
  console.log(`Écrit : docs/bench/${stem}.md, ${outDir}/index.html`);
})();
