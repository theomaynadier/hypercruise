#!/usr/bin/env node
/*
 * Génère un jeu d'icônes à partir de Phosphor Icons (MIT, https://phosphoricons.com) pour le labo
 * (lab/maquettes/hc-2027/icons.js). Seules les icônes listées sont incluses, en ligne (hors réseau).
 * Usage : node tools/icons/build-phosphor.cjs <dossier assets du paquet @phosphor-icons/core> <sortie.js>
 * API produite : HCIco(nom, classe = '', graisse = 'duotone' | 'bold' | 'fill').
 */
'use strict';
const fs = require('fs');
const path = require('path');
const [assets, out] = process.argv.slice(2);
// nom Hypercruise → icône Phosphor
const MAP = {
  home: 'house',
  work: 'briefcase',
  history: 'clock-counter-clockwise',
  sliders: 'sliders-horizontal',
  route: 'path',
  download: 'download-simple',
  info: 'info',
  sound: 'speaker-high',
  refresh: 'arrows-clockwise',
  camera: 'camera',
  toll: 'coins',
  list: 'list-bullets',
  pulse: 'pulse',
  car: 'car',
  fuel: 'gas-pump',
  flame: 'flame',
  leaf: 'leaf',
  road: 'road-horizon',
  motorway: 'traffic-sign',
  pin: 'map-pin',
  search: 'magnifying-glass',
  swap: 'arrows-down-up',
  chevron: 'caret-right',
  back: 'caret-left',
  up: 'caret-up',
  edit: 'pencil-simple',
  check: 'check',
  target: 'target',
  stop: 'stop',
  moon: 'circle-half',
  tunnel: 'mountains',
  co2: 'cloud',
  left: 'arrow-bend-up-left',
  right: 'arrow-bend-up-right',
  straight: 'arrow-up',
  roundabout: 'arrow-arc-right',
  rampRight: 'arrow-elbow-up-right',
  exitRight: 'arrow-elbow-down-right',
  bolt: 'lightning',
  trophy: 'trophy',
  wallet: 'wallet',
  flag: 'flag-checkered',
  scales: 'scales',
  clock: 'clock',
  hourglass: 'hourglass',
  piggy: 'piggy-bank',
  recenter: 'crosshair',
  layers: 'stack',
  close: 'x',
  speed: 'speedometer',
  coin: 'coin',
  map: 'map-trifold',
  plus: 'plus',
  sparkle: 'sparkle',
  trend: 'trend-up',
  bell: 'bell',
  dots: 'dots-three',
  arrow: 'arrow-right',
  nav: 'navigation-arrow',
  school: 'graduation-cap',
  cart: 'shopping-cart',
  sport: 'barbell',
  heart: 'heart',
  sun: 'sun-horizon',
  calendar: 'calendar-blank',
  user: 'user',
  mic: 'microphone',
  compass: 'compass',
  chart: 'chart-bar',
  star: 'star',
};
const inner = (file) =>
  fs
    .readFileSync(file, 'utf8')
    .replace(/^<svg[^>]*>/, '')
    .replace(/<\/svg>\s*$/, '');
const table = {};
for (const [name, ph] of Object.entries(MAP)) {
  table[name] = {};
  for (const w of ['duotone', 'bold', 'fill', 'regular']) {
    const file = path.join(assets, w, w === 'regular' ? `${ph}.svg` : `${ph}-${w}.svg`);
    if (!fs.existsSync(file)) throw Error('icône absente : ' + file);
    table[name][w] = inner(file);
  }
}
const js = `/*
 * Icônes de la direction unifiée : Phosphor Icons (MIT © 2023 Phosphor Icons, https://phosphoricons.com),
 * sous-ensemble généré par tools/icons/build-phosphor.cjs — ne pas modifier à la main.
 * Usage : HCIco('home') (duotone), HCIco('left', 'cls', 'bold'), HCIco('flame', '', 'fill').
 */
(function (root) {
  'use strict';
  const T = ${JSON.stringify(table)};
  root.HCIco = (name, cls = '', weight = root.HC_ICON_WEIGHT || 'duotone') =>
    '<svg class="ico ' + cls + '" viewBox="0 0 256 256" fill="currentColor" aria-hidden="true">' +
    ((T[name] || {})[weight] || '') +
    '</svg>';
})(window);
`;
fs.writeFileSync(out, js);
console.log(Object.keys(MAP).length + ' icônes × 4 graisses → ' + out + ' (' + Math.round(js.length / 1024) + ' Ko)');
