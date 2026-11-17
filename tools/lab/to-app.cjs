#!/usr/bin/env node
/*
 * Copie une variante validée du laboratoire dans l'app (docs/DESIGN.md §0, étape 7) :
 *   node tools/lab/to-app.cjs hc-2027   → app/assets/hc-params.js
 * L'app lit window.HCParams : style de carte (HCStyleFromParams), tracé, véhicule et variables --hc-*.
 * tests/map-params.cjs vérifie que le fichier de l'app correspond toujours à la variante.
 */
'use strict';
const fs = require('fs');
const path = require('path');
const root = path.resolve(__dirname, '../..');
const id = process.argv[2] || 'hc-2027';
const params = JSON.parse(fs.readFileSync(path.join(root, 'lab/variants', id + '.json'), 'utf8'));
params.source = 'lab/variants/' + id + '.json';
const out =
  '// Généré par tools/lab/to-app.cjs depuis lab/variants/' + id + '.json : ne pas modifier à la main.\n' +
  'window.HCParams = ' + JSON.stringify(params, null, 2) + ';\n';
fs.writeFileSync(path.join(root, 'app/assets/hc-params.js'), out);
console.log('app/assets/hc-params.js ← lab/variants/' + id + '.json');
