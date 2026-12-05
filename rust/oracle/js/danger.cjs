// Cas synthétique : une route qui enfile des radars réels, avec tronçons autoroute / ville / route.
const path = require('path').resolve(__dirname, '../../../app/assets') + '/';
globalThis.HC = require(path + 'core.js');
const Z = require(path + 'danger-zones.js');
const D = require(path + 'danger-data.js');
const HC = globalThis.HC;
// Radars de la région 46,x / 4,x triés d'ouest en est, un sur trois : la route passe près ou à côté.
const pick = D.entries.filter((e) => e[1] > 46 && e[1] < 47 && e[2] > 3 && e[2] < 6).sort((a, b) => a[2] - b[2]).filter((_, i) => i % 3 === 0).slice(0, 14);
const way = pick.map((e, i) => [e[1] + (i % 2 ? 0.0009 : 0), e[2]]);
const coords = [];
for (let i = 1; i < way.length; i++) {
  const a = way[i - 1], b = way[i], n = Math.max(2, Math.ceil(HC.distance(a, b) / 80));
  for (let j = i === 1 ? 0 : 1; j <= n; j++) coords.push([a[0] + ((b[0] - a[0]) * j) / n, a[1] + ((b[1] - a[1]) * j) / n]);
}
const cumulative = HC.cumulative(coords), total = cumulative.at(-1);
const cuts = [0, total * 0.3, total * 0.6, total];
const roads = { segments: [
  { from: cuts[0], to: cuts[1], roadClass: 'motorway', urban: false },
  { from: cuts[1], to: cuts[2], roadClass: 'primary', urban: true },
  { from: cuts[2], to: cuts[3], roadClass: 'secondary', urban: false } ] };
const route = { coordinates: coords, cumulative, roads };
const zones = Z.prepare(route);
const labels = [0, 120, 480, 1150, 2000, 2010].map((m) => Z.label({ active: m % 4 === 0, meters: m }));
console.log(JSON.stringify({ coords, segments: roads.segments, zones, labels, radars: pick.length }));
