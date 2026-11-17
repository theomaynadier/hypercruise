#!/usr/bin/env node
/*
 * Lanceur unique des tests. Les suites sont listées dans tests/suites.json.
 *
 *   node tests/run.cjs            unitaires : sans clé, sans SDK, sans réseau (quelques secondes)
 *   node tests/run.cjs --ui       navigateur : Chrome requis (HC_CHROME), appels Android simulés
 *   node tests/run.cjs --native   moteur BRouter réel sur cartes RD5 (voir ci-dessous), long
 *   node tests/run.cjs --all      tout
 *   node tests/run.cjs --assets build/apk-assets-reference   teste d'autres assets (ex. ceux d'un APK)
 *   node tests/run.cjs --ui --jobs 3   suites navigateur en parallèle (jamais les suites moteur ni le banc :
 *                                      leurs budgets sont en temps d'horloge)
 *
 * --native exige `python3 tests/corridors-0849/build.py --maps-dir data/maps/benchmark-data`.
 * Les tests absents de suites.json sont des essais historiques d'anciennes versions (tests/archive).
 */
'use strict';
const { spawn, execSync } = require('child_process');
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const suites = JSON.parse(fs.readFileSync(path.join(__dirname, 'suites.json'), 'utf8'));
const args = process.argv.slice(2);
const flag = (name) => args.includes(name);
const assets = args.includes('--assets') ? args[args.indexOf('--assets') + 1] : 'app/assets';
const jobs = Math.max(1, Number(args.includes('--jobs') ? args[args.indexOf('--jobs') + 1] : 1) || 1);
const groups = flag('--all')
  ? ['unit', 'ui', 'native']
  : [flag('--ui') && 'ui', flag('--native') && 'native'].filter(Boolean);
if (!groups.length) groups.push('unit');

const env = { ...process.env };
if (!env.HC_CHROME)
  for (const name of ['google-chrome', 'chromium', 'chromium-browser'])
    try {
      env.HC_CHROME = execSync('command -v ' + name, { shell: '/bin/bash' }).toString().trim();
      break;
    } catch (_) {}

function run(entry, group) {
  const test = typeof entry === 'string' ? { file: entry } : entry;
  const label = test.file + (test.env ? ' [' + Object.keys(test.env).join(',') + ']' : '');
  const started = Date.now();
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [path.join('tests', test.file), assets], {
      cwd: root,
      env: { ...env, ...test.env },
    });
    let output = '';
    child.stdout.on('data', (d) => (output += d));
    child.stderr.on('data', (d) => (output += d));
    const limit = { unit: 60, ui: 240, native: 900 }[group] * 1000;
    const timer = setTimeout(() => child.kill('SIGKILL'), limit);
    child.on('close', (code) => {
      clearTimeout(timer);
      const ok = code === 0;
      const seconds = ((Date.now() - started) / 1000).toFixed(1);
      console.log(`${ok ? 'PASS' : 'FAIL'}  ${label}  (${seconds} s)`);
      if (!ok)
        console.log(
          output
            .trim()
            .split('\n')
            .slice(-12)
            .map((l) => '      ' + l.slice(0, 300))
            .join('\n'),
        );
      resolve(ok);
    });
  });
}

(async () => {
  let failed = 0,
    total = 0;
  for (const group of groups) {
    const list = suites[group];
    console.log(`\n== ${group} : ${list.length} suite(s), assets ${assets}`);
    // Moteur : toujours une à la fois (budgets en temps d'horloge). Navigateur : --jobs N, mais deux
    // suites de même famille (même début de nom, ex. navigation-*) partagent leur dossier de sortie et
    // ne tournent jamais en même temps. Les plus longues partent en premier (ordre de suites.json).
    const width = group === 'unit' ? 4 : group === 'ui' ? jobs : 1;
    const family = (entry) => (typeof entry === 'string' ? entry : entry.file).split('-')[0];
    const queue = [...list],
      busy = new Set();
    const waiting = [];
    const wakeAll = () => waiting.splice(0).forEach((r) => r());
    await Promise.all(
      Array.from({ length: width }, async () => {
        while (queue.length) {
          const i = queue.findIndex((e) => group === 'unit' || !busy.has(family(e)));
          if (i < 0) {
            // Toutes les suites restantes sont d'une famille en cours : attendre qu'une voie se libère.
            await new Promise((r) => waiting.push(r));
            continue;
          }
          const [entry] = queue.splice(i, 1);
          busy.add(family(entry));
          total++;
          if (!(await run(entry, group))) failed++;
          busy.delete(family(entry));
          wakeAll();
        }
        wakeAll();
      }),
    );
  }
  console.log(`\n${total - failed}/${total} suites réussies${failed ? ` · ${failed} en échec` : ''}`);
  process.exit(failed ? 1 : 0);
})();
