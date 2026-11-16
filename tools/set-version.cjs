#!/usr/bin/env node
/*
 * Une seule commande pour changer la version partout :
 *
 *   node tools/set-version.cjs 0.8.73 82     écrit la version et le code Android
 *   node tools/set-version.cjs --check       vérifie que tous les fichiers sont alignés
 *
 * Le manifest Android fait foi. HC.VERSION (modèle physique) n'est volontairement pas touché.
 */
'use strict';
const fs = require('fs');
const path = require('path');
const root = path.resolve(__dirname, '..');
const V = '\\d+\\.\\d+\\.\\d+';

/** [fichier, motif avec un groupe pour la version, nombre d'occurrences attendu] */
const targets = [
  ['app/AndroidManifest.xml', `(?<=android:versionName=")${V}`, 1],
  ['package.json', `(?<="version": ")${V}`, 1],
  ['security/release-profile.json', `(?<=^\\{\\s*"version": ")${V}`, 1],
  ['app/assets/index.html', `(?<=Hypercruise )${V}`, 2],
  ['app/assets/app.js', `(?<=const PLANNER_CACHE_VERSION = ')${V}`, 1],
  ['app/src/fr/hypercruise/AppInfo.java', `(?<=VERSION = ")${V}`, 1],
];

const read = (file) => fs.readFileSync(path.join(root, file), 'utf8');
const manifest = read('app/AndroidManifest.xml');
const current = {
  name: manifest.match(new RegExp(`android:versionName="(${V})"`))[1],
  code: manifest.match(/android:versionCode="(\d+)"/)[1],
};

if (process.argv[2] === '--check') {
  const errors = [];
  for (const [file, pattern, count] of targets) {
    const found = read(file).match(new RegExp(pattern, 'g')) || [];
    if (found.length !== count) errors.push(`${file} : ${found.length} occurrence(s), ${count} attendue(s)`);
    for (const v of found) if (v !== current.name) errors.push(`${file} : ${v} au lieu de ${current.name}`);
  }
  if (errors.length) {
    console.error('Versions désalignées (lancer tools/set-version.cjs <version> <code>) :\n  ' + errors.join('\n  '));
    process.exit(1);
  }
  console.log(`Version ${current.name} (code ${current.code}) alignée dans ${targets.length} fichiers.`);
} else {
  const [name, code] = process.argv.slice(2);
  if (!new RegExp(`^${V}$`).test(name || '') || !/^\d+$/.test(code || '')) {
    console.error('Usage : node tools/set-version.cjs <x.y.z> <code Android> | --check');
    process.exit(2);
  }
  if (Number(code) < Number(current.code)) {
    console.error(`Le code Android ne peut pas reculer (${current.code} → ${code}).`);
    process.exit(1);
  }
  for (const [file, pattern] of targets) {
    let text = read(file).replace(new RegExp(pattern, 'g'), name);
    if (file === 'app/AndroidManifest.xml') text = text.replace(/(android:versionCode=")\d+/, '$1' + code);
    fs.writeFileSync(path.join(root, file), text);
  }
  console.log(`Version ${current.name} (code ${current.code}) → ${name} (code ${code}).`);
}
