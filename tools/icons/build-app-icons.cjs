#!/usr/bin/env node
/*
 * Jeu d'icônes de l'app (app/assets/icons-ui.js) : Phosphor Icons (MIT © Phosphor Icons), graisse
 * « regular » (trait fin, une seule graisse), « bold » pour les chevrons et la fermeture. Remplace HCI()
 * d'icons.js en gardant ses noms : tous les écrans changent sans réécriture.
 * Usage : node tools/icons/build-app-icons.cjs <assets du paquet @phosphor-icons/core>
 */
'use strict';
const fs = require('fs');
const path = require('path');
const assets = process.argv[2];
const root = path.resolve(__dirname, '../..');
// nom HCI → [icône Phosphor, graisse]
const MAP = {
  radar: ['camera', 'regular'],
  menu: ['list', 'bold'],
  search: ['magnifying-glass', 'regular'],
  pin: ['map-pin', 'regular'],
  locate: ['crosshair', 'regular'],
  map3d: ['cube', 'regular'],
  map2d: ['map-trifold', 'regular'],
  route: ['path', 'regular'],
  speed: ['lightning', 'regular'],
  leaf: ['leaf', 'regular'],
  car: ['car', 'regular'],
  home: ['house', 'regular'],
  work: ['briefcase', 'regular'],
  history: ['clock-counter-clockwise', 'regular'],
  wallet: ['wallet', 'regular'],
  settings: ['sliders-horizontal', 'regular'],
  nav: ['navigation-arrow', 'regular'],
  north: ['compass', 'regular'],
  export: ['export', 'regular'],
  download: ['download-simple', 'regular'],
  info: ['info', 'regular'],
  lock: ['lock-simple', 'regular'],
  flag: ['flag-checkered', 'regular'],
  road: ['road-horizon', 'regular'],
  mountain: ['mountains', 'regular'],
  motorway: ['traffic-sign', 'regular'],
  toll: ['coins', 'regular'],
  fuel: ['gas-pump', 'regular'],
  sound: ['speaker-high', 'regular'],
  muted: ['speaker-slash', 'regular'],
  back: ['caret-left', 'bold'],
  arrow: ['arrow-right', 'bold'],
  chevron: ['caret-right', 'bold'],
  check: ['check', 'bold'],
  close: ['x', 'bold'],
  swap: ['arrows-down-up', 'regular'],
  expand: ['arrows-out-simple', 'regular'],
  edit: ['pencil-simple', 'regular'],
  goal: ['target', 'regular'],
  balance: ['scales', 'regular'],
  more: ['dots-three', 'bold'],
  stop: ['stop', 'regular'],
  play: ['play', 'regular'],
  list: ['list-bullets', 'regular'],
};
const table = {};
for (const [name, [ph, w]] of Object.entries(MAP)) {
  const file = path.join(assets, w, w === 'regular' ? `${ph}.svg` : `${ph}-${w}.svg`);
  if (!fs.existsSync(file)) throw Error('icône absente : ' + file);
  table[name] = fs
    .readFileSync(file, 'utf8')
    .replace(/^<svg[^>]*>/, '')
    .replace(/<\/svg>\s*$/, '');
}
const js = `/*
 * Icônes de l'interface : Phosphor Icons (MIT © 2023 Phosphor Icons, vendor/PHOSPHOR-LICENSE.txt),
 * généré par tools/icons/build-app-icons.cjs — ne pas modifier à la main. Remplace HCI() (icons.js),
 * mêmes noms ; chargé après icons.js.
 */
(function (root) {
  'use strict';
  const T = ${JSON.stringify(table)};
  const previous = root.HCI;
  root.HCI = function (name) {
    if (!T[name]) return previous ? previous(name) : '';
    return '<svg class="ui-icon" viewBox="0 0 256 256" fill="currentColor" aria-hidden="true" focusable="false">' + T[name] + '</svg>';
  };
  root.HCI.names = Object.keys(T);
})(typeof window !== 'undefined' ? window : globalThis);
`;
fs.writeFileSync(path.join(root, 'app/assets/icons-ui.js'), js);
fs.copyFileSync(path.join(assets, '..', 'LICENSE'), path.join(root, 'app/assets/vendor/PHOSPHOR-LICENSE.txt'));
console.log(Object.keys(MAP).length + ' icônes → app/assets/icons-ui.js (' + Math.round(js.length / 1024) + ' Ko)');
