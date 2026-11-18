#!/usr/bin/env node
/*
 * Aperçu de l'interface dans un navigateur, sans téléphone.
 *
 *   npm run preview            → http://localhost:8765
 *
 * Sert app/assets tel quel et injecte un faux pont `window.Native` avant les
 * scripts de l'application. Le moteur BRouter n'existe pas ici : les réponses
 * `localJob` viennent des fixtures de tests/fixtures/cycle13 (Pau → Bayonne).
 * Les montants affichés sont donc ceux d'une fixture, pas un calcul routier.
 */
'use strict';
const http = require('http');
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '../../app/assets');
// Comparateur d'interface du labo (lab/ui/) : servi sous /__lab/, même origine que l'app pour pouvoir la
// piloter dans des cadres. ?uitheme=<nom> ajoute lab/ui/themes/<nom>.css après les feuilles de l'app.
const labUi = path.resolve(__dirname, '../../lab/ui');
const fixtures = path.resolve(__dirname, '../../tests/fixtures/cycle13');
const port = Number(process.env.PORT || process.argv[2] || 8765);
const types = {
  '.js': 'text/javascript',
  '.html': 'text/html; charset=utf-8',
  '.css': 'text/css',
  '.json': 'application/json',
  '.ttf': 'font/ttf',
  '.png': 'image/png',
  '.ogg': 'audio/ogg',
};

let savedPlan = null;

function fixture(name) {
  const file = path.join(fixtures, name + '.json');
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : null;
}

/** Réponses du faux pont natif, calquées sur le contrat de MainActivity.request. */
function native(kind, p) {
  switch (kind) {
    case 'localStatus':
      return { ready: true, installed: true, preview: true };
    case 'localBegin':
      return { session: 'preview' };
    case 'localEnd':
      return {};
    case 'localJob': {
      // PREVIEW_SLOW=<ms> (1 = 4000) : les recherches autres que Rapide sont ralenties d'autant,
      // pour voir l'affichage progressif. Bloque volontairement le serveur pendant ce temps.
      const slow = Number(process.env.PREVIEW_SLOW) === 1 ? 4000 : Number(process.env.PREVIEW_SLOW) || 0;
      if (slow && p.mode !== 'fast') Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, slow);
      const routes = [];
      if (p.tag && p.tag.startsWith('nav-')) {
        const data = fixture('hc-fast' + (p.mode === 'fast' ? '-v130' : '-v110'));
        if (data) routes.push({ name: p.tag, data });
      } else if (p.op === 'pool') {
        for (let i = 0; i < 3; i++) {
          const data = fixture(p.tag + 'k' + i);
          if (data) routes.push({ name: p.tag + 'k' + i, data });
        }
      } else {
        const data = fixture(p.tag);
        if (data) routes.push({ name: p.tag, data });
      }
      return { status: routes.length ? 'ok' : 'error', routes, ms: 1 };
    }
    case 'trafficConfig':
      return { configured: false, builtin: false, state: 'off' };
    case 'trafficRoute':
      return { status: 'unavailable', features: [] };
    case 'traffic':
      return { type: 'FeatureCollection', features: [], sources: [], supported: false };
    case 'planLoad':
      return { plan: savedPlan };
    case 'traceLoad':
      return {};
    default:
      throw Error('Requête non simulée dans l’aperçu : ' + kind);
  }
}

const mock = `
(() => {
  const post = (url, body) =>
    fetch(url, { method: 'POST', body: JSON.stringify(body) }).then((r) => r.json());
  window.Native = {
    request(id, kind, payload) {
      post('/__native', { kind, payload: JSON.parse(payload) })
        .then((r) => window.onResponse(id, r.ok, r.value))
        .catch((e) => window.onResponse(id, false, String(e.message || e)));
    },
    startGps() {},
    stopGps() {},
    keepAwake() {},
    setNavigating() {},
    playGuidance() {},
    silence() {},
    setAppearance() {},
    exportFile() {},
    checkpointTrace() {},
    checkpointPlan(value) {
      post('/__plan', JSON.parse(value));
    },
  };
})();
`;

function body(req) {
  return new Promise((resolve) => {
    let text = '';
    req.on('data', (chunk) => (text += chunk));
    req.on('end', () => resolve(text ? JSON.parse(text) : {}));
  });
}

http
  .createServer(async (req, res) => {
    try {
      const url = req.url.split('?')[0];
      if (url === '/__native') {
        const { kind, payload } = await body(req);
        res.setHeader('Content-Type', 'application/json');
        try {
          res.end(JSON.stringify({ ok: true, value: native(kind, payload) }));
        } catch (e) {
          res.end(JSON.stringify({ ok: false, value: e.message }));
        }
        return;
      }
      if (url === '/__plan') {
        savedPlan = await body(req);
        res.end('{}');
        return;
      }
      if (url === '/__mock/native.js') {
        res.setHeader('Content-Type', types['.js']);
        res.end(mock);
        return;
      }
      if (url.startsWith('/__lab/')) {
        const file = path.resolve(labUi, decodeURIComponent(url.slice('/__lab/'.length)) || 'index.html');
        if (!file.startsWith(labUi + path.sep)) throw Error('hors racine');
        res.setHeader('Content-Type', types[path.extname(file)] || 'application/octet-stream');
        res.setHeader('Cache-Control', 'no-store');
        res.end(fs.readFileSync(file));
        return;
      }
      const name = url === '/' ? 'index.html' : decodeURIComponent(url.slice(1));
      const file = path.resolve(root, name);
      if (!file.startsWith(root + path.sep)) throw Error('hors racine');
      let data = fs.readFileSync(file);
      if (name === 'index.html') {
        data = String(data).replace('<script', '<script src="/__mock/native.js"></script>\n    <script');
        const theme = (req.url.match(/[?&]uitheme=([a-z0-9-]+)/) || [])[1];
        if (theme) data = data.replace('</head>', `<link rel="stylesheet" href="/__lab/themes/${theme}.css" />\n  </head>`);
      }
      res.setHeader('Content-Type', types[path.extname(file)] || 'application/octet-stream');
      res.setHeader('Cache-Control', 'no-store');
      res.end(data);
    } catch (_) {
      res.writeHead(404).end();
    }
  })
  .listen(port, '127.0.0.1', () => console.log('Aperçu Hypercruise : http://localhost:' + port));
