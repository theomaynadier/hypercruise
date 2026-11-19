#!/usr/bin/env node
/*
 * Compare deux radiographies (avant / après) trajet par trajet.
 *
 *   node tools/xray/compare.cjs docs/bench/xray-0.8.89.json docs/bench/xray-0.8.89-apres.json
 *
 * Écrit docs/bench/xray-compare-<avant>-<après>.md. Seules les cartes affichées comptent (et Extremiling).
 */
'use strict';
const fs = require('fs');
const path = require('path');
const [a, b] = process.argv.slice(2);
if (!a || !b) {
  console.error('usage : node tools/xray/compare.cjs avant.json apres.json');
  process.exit(2);
}
const A = JSON.parse(fs.readFileSync(a, 'utf8')),
  B = JSON.parse(fs.readFileSync(b, 'utf8'));
const ROLE = { rapide: 'Rapide', economy: 'Éco', compromise: 'Compromis', extremiling: 'Extremiling', variant: 'Variante' };
const shown = (t) =>
  (t?.routes || []).filter((r) => /carte|référence|extremiling/.test(r.origin)).map((r) => ({ ...r, roleFr: ROLE[r.role] || r.role }));
const fast = (t) => shown(t).find((r) => r.role === 'rapide') || shown(t)[0];
const rend = (f, r) => {
  if (!f || !r || r === f || !Number.isFinite(r.totalEuros) || !Number.isFinite(f.totalEuros)) return null;
  const h = (r.minutes - f.minutes) / 60;
  return h > 1 / 60 ? Math.round(((f.totalEuros - r.totalEuros) / h) * 10) / 10 : null;
};
const card = (t, role) => {
  const r = shown(t).find((x) => x.role === role);
  if (!r) return '—';
  const x = rend(fast(t), r);
  return `${r.totalEuros ?? '?'} € · ${r.minutes} min${x !== null ? ` · ${x} €/h` : ''} · ${(r.metrics.smallMiddleM / 1000).toFixed(1)} km pet. · ${r.metrics.villages} vill.`;
};
const sum = (doc, f) => doc.trips.reduce((s, t) => s + shown(t).reduce((u, r) => u + f(r, t), 0), 0);
const count = (doc, f) => doc.trips.reduce((s, t) => s + shown(t).filter((r) => f(r, t)).length, 0);
const tracks = (doc) => doc.trips.reduce((s, t) => s + shown(t).length, 0);
const median = (xs) => {
  const s = xs.filter(Number.isFinite).sort((x, y) => x - y);
  return s.length ? s[Math.floor(s.length / 2)] : null;
};
const lowRend = (doc, role, min) =>
  count(doc, (r, t) => r.role === role && (rend(fast(t), r) ?? Infinity) < min);

const L = [
  `# Radiographie comparée — ${path.basename(a, '.json')} → ${path.basename(b, '.json')}`,
  '',
  'Mêmes trajets, mêmes cartes RD5, même grille de péages, moteur JVM réel sans trafic. Cartes affichées et Extremiling.',
  '',
  '| Mesure | Avant | Après |',
  '|---|---|---|',
  `| Trajets en échec | ${A.trips.filter((t) => t.failed).map((t) => t.name).join(', ') || 'aucun'} | ${B.trips.filter((t) => t.failed).map((t) => t.name).join(', ') || 'aucun'} |`,
  `| Tracés affichés | ${tracks(A)} | ${tracks(B)} |`,
  `| Contre-sens / accès interdit | ${count(A, (r) => r.metrics.wrongWayM > 0 || r.metrics.forbiddenM > 0)} | ${count(B, (r) => r.metrics.wrongWayM > 0 || r.metrics.forbiddenM > 0)} |`,
  `| Petites routes hors extrémités (km, total) | ${(sum(A, (r) => r.metrics.smallMiddleM) / 1000).toFixed(1)} | ${(sum(B, (r) => r.metrics.smallMiddleM) / 1000).toFixed(1)} |`,
  `| Tracés avec > 300 m de petites routes | ${count(A, (r) => r.metrics.smallMiddleM > 300)} | ${count(B, (r) => r.metrics.smallMiddleM > 300)} |`,
  `| Villages traversés (total) | ${sum(A, (r) => r.metrics.villages)} | ${sum(B, (r) => r.metrics.villages)} |`,
  `| Cartes Éco qui rapportent < 10 €/h | ${lowRend(A, 'economy', 10)} | ${lowRend(B, 'economy', 10)} |`,
  `| Cartes Éco | ${count(A, (r) => r.role === 'economy')} | ${count(B, (r) => r.role === 'economy')} |`,
  `| Cartes Compromis | ${count(A, (r) => r.role === 'compromise')} | ${count(B, (r) => r.role === 'compromise')} |`,
  `| Cartes Variante | ${count(A, (r) => r.role === 'variant')} | ${count(B, (r) => r.role === 'variant')} |`,
  `| Calcul normal médian / max (s, PC) | ${median(A.trips.map((t) => t.seconds))} / ${Math.max(...A.trips.map((t) => t.seconds))} | ${median(B.trips.map((t) => t.seconds))} / ${Math.max(...B.trips.map((t) => t.seconds))} |`,
  `| Calcul Extremiling médian / max (s, PC) | ${median(A.trips.map((t) => t.extremeSeconds))} / ${Math.max(0, ...A.trips.map((t) => t.extremeSeconds).filter(Number.isFinite))} | ${median(B.trips.map((t) => t.extremeSeconds))} / ${Math.max(0, ...B.trips.map((t) => t.extremeSeconds).filter(Number.isFinite))} |`,
  '',
  '## Trajet par trajet',
  '',
  'Format d’une carte : coût total · durée · rendement face au Rapide · km de petites routes hors extrémités · villages.',
  '',
  '| Trajet | Rapide avant → après | Éco avant | Éco après | Compromis avant | Compromis après | Extremiling avant | Extremiling après |',
  '|---|---|---|---|---|---|---|---|',
];
for (const t of B.trips) {
  const o = A.trips.find((x) => x.name === t.name);
  const f0 = fast(o),
    f1 = fast(t);
  L.push(
    `| ${t.name}${t.failed ? ' (échec : ' + t.failed.slice(0, 60) + ')' : ''}${o?.failed ? ' (échec avant)' : ''} | ${f0 ? f0.totalEuros + ' € · ' + f0.minutes + ' min' : '—'} → ${f1 ? f1.totalEuros + ' € · ' + f1.minutes + ' min' : '—'} | ${card(o, 'economy')} | ${card(t, 'economy')} | ${card(o, 'compromise')} | ${card(t, 'compromise')} | ${card(o, 'extremiling')} | ${card(t, 'extremiling')} |`,
  );
}
L.push('');
const out = `docs/bench/xray-compare-${path.basename(a, '.json').replace(/^xray-/, '')}-${path.basename(b, '.json').replace(/^xray-/, '')}.md`;
fs.writeFileSync(out, L.join('\n'));
console.log('Écrit : ' + out);
