#!/usr/bin/env node
/*
 * Serveur du laboratoire de maquettes (lab/README.md). Sert la racine du dépôt en lecture seule et une
 * petite API pour les variantes :
 *
 *   GET  /lab/api/variants                 liste des variantes (lab/variants/*.json)
 *   GET  /lab/api/variants/<nom>/history   anciennes versions de cette variante
 *   PUT  /lab/api/variants/<nom>           enregistre (l'ancienne version part dans lab/variants/.history/)
 *
 * Écoute sur 127.0.0.1 seulement. Usage : npm run lab  (PORT=8800 par défaut).
 */
'use strict';
const http = require('http');
const fs = require('fs');
const path = require('path');

const root = path.resolve(__dirname, '..');
const variants = path.join(__dirname, 'variants');
const history = path.join(variants, '.history');
const port = Number(process.env.PORT || process.argv[2] || 8800);
const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.cjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.ttf': 'font/ttf',
  '.pbf': 'application/x-protobuf',
};
const validName = (n) => /^[a-z0-9][a-z0-9-]{0,60}$/.test(n);

function send(res, code, body, type = 'application/json; charset=utf-8') {
  res.writeHead(code, { 'Content-Type': type, 'Cache-Control': 'no-store' });
  res.end(typeof body === 'string' || Buffer.isBuffer(body) ? body : JSON.stringify(body));
}

function api(req, res, url) {
  const parts = url.pathname.split('/').filter(Boolean).slice(3); // après /lab/api/variants
  if (req.method === 'GET' && parts.length === 0) {
    const list = fs
      .readdirSync(variants)
      .filter((f) => f.endsWith('.json'))
      .map((f) => {
        const data = JSON.parse(fs.readFileSync(path.join(variants, f), 'utf8'));
        return {
          id: f.slice(0, -5),
          name: data.name || f,
          description: data.description || '',
          params: data,
        };
      });
    return send(res, 200, list);
  }
  const name = parts[0];
  if (!validName(name || '')) return send(res, 400, { error: 'Nom invalide (a-z, 0-9, tirets)' });
  if (req.method === 'GET' && parts[1] === 'history') {
    const list = fs.existsSync(history)
      ? fs
          .readdirSync(history)
          .filter((f) => f.startsWith(name + '@'))
          .sort()
          .reverse()
          .map((f) => ({
            file: f,
            at: f.slice(name.length + 1, -5),
            params: JSON.parse(fs.readFileSync(path.join(history, f), 'utf8')),
          }))
      : [];
    return send(res, 200, list);
  }
  if (req.method === 'PUT' && parts.length === 1) {
    let body = '';
    req.on('data', (d) => {
      body += d;
      if (body.length > 1e6) req.destroy();
    });
    req.on('end', () => {
      let data;
      try {
        data = JSON.parse(body);
        if (!data || typeof data !== 'object' || !data.map) throw Error('Variante sans section « map »');
      } catch (e) {
        return send(res, 400, { error: e.message });
      }
      const file = path.join(variants, name + '.json');
      if (fs.existsSync(file)) {
        fs.mkdirSync(history, { recursive: true });
        const stamp = new Date().toISOString().replace(/[:.]/g, '-');
        fs.copyFileSync(file, path.join(history, `${name}@${stamp}.json`));
      }
      fs.writeFileSync(file, JSON.stringify(data, null, 2) + '\n');
      send(res, 200, { saved: name });
    });
    return;
  }
  send(res, 405, { error: 'Méthode non prise en charge' });
}

http
  .createServer((req, res) => {
    const url = new URL(req.url, 'http://localhost');
    if (url.pathname.startsWith('/lab/api/variants')) return api(req, res, url);
    if (req.method !== 'GET') return send(res, 405, 'Lecture seule', 'text/plain');
    let file = path.normalize(path.join(root, decodeURIComponent(url.pathname)));
    if (!file.startsWith(root + path.sep) && file !== root) return send(res, 403, 'Interdit', 'text/plain');
    // Le dossier signing/ n'est jamais servi.
    if (file.startsWith(path.join(root, 'signing'))) return send(res, 403, 'Interdit', 'text/plain');
    if (fs.existsSync(file) && fs.statSync(file).isDirectory()) file = path.join(file, 'index.html');
    if (!fs.existsSync(file)) return send(res, 404, 'Introuvable', 'text/plain');
    send(res, 200, fs.readFileSync(file), types[path.extname(file)] || 'application/octet-stream');
  })
  .listen(port, '127.0.0.1', () => console.log(`Laboratoire Hypercruise : http://localhost:${port}/lab/`));
