const path = '' + require('path').resolve(__dirname, '../../../app/assets') + '/';
globalThis.HC = require(path + 'core.js');
const E = require(path + 'traffic-engine.js');
const HC = globalThis.HC;
// Tracé : 60 points vers le nord-est, ~7 km
const coords = [];
for (let i = 0; i <= 60; i++) coords.push([43.3 + i * 0.001, -0.37 + i * 0.0012 + Math.sin(i / 7) * 0.0002]);
const cumulative = HC.cumulative(coords), total = cumulative.at(-1);
const cuts = [0, total * 0.2, total * 0.55, total * 0.8, total];
const rates = [22, 30, 14, 25];
const segments = cuts.slice(1).map((to, i) => ({ from: cuts[i], to, baseSeconds: (to - cuts[i]) / rates[i], baseLiters: 0.1 }));
const seconds = segments.reduce((a, s) => a + s.baseSeconds, 0);
const route = { coordinates: coords, cumulative, seconds, originalSeconds: seconds, roads: { segments } };
const now = 1.8e12;
function line(a, b, k) { const out = []; for (let i = a; i <= b; i += k) out.push([coords[i][1] + 0.00004, coords[i][0] + 0.00003]); return out; }
const feats = [
  { geometry: { type: 'LineString', coordinates: line(14, 26, 1) }, properties: { observedAt: now - 120000, confidence: 0.9, currentSpeed: 12, freeFlowSpeed: 90 } },
  { geometry: { type: 'LineString', coordinates: line(30, 44, 2) }, properties: { observedAt: now - 300000, confidence: 0.8, currentSpeed: 40, freeFlowSpeed: 80, roadClosure: true } },
  { geometry: { type: 'LineString', coordinates: line(46, 55, 1) }, properties: { observedAt: now - 60000, confidence: 0.7, speedRatio: 0.45 } },
  { geometry: { type: 'LineString', coordinates: [[5.0, 45.0], [5.01, 45.01]] }, properties: { observedAt: now, confidence: 1, currentSpeed: 10, freeFlowSpeed: 100 } },
];
const p = { ...HC.defaults };
const r1 = JSON.parse(JSON.stringify(route));
const est = E.estimate(r1, feats, p, now, 0);
const est2 = E.estimate(JSON.parse(JSON.stringify(route)), feats, p, now, 2500);
const r2 = JSON.parse(JSON.stringify(route)); E.apply(r2, feats, p, now);
console.log(JSON.stringify({ coords, segments, seconds, now, feats, estimate: est, estimate_at_2500: est2, applied_seconds: r2.seconds, avoid: E.avoid(r2), sample: E.sample([route], 0, 12) }));
