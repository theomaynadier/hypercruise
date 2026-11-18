/*
 * Socle des maquettes (lab/maquettes/*) : remplit chaque .map[data-view] avec la vraie carte validée.
 *   data-view  : home | choice | nav
 *   data-mode  : day | night            (style jour ou nuit de HCParams)
 *   data-route : couleur du tracé       (défaut bleu)
 *   data-eco   : couleur du tracé Éco au choix (défaut menthe)
 * Pose window.maquetteReady quand toutes les cartes sont dessinées.
 */
(async function () {
  'use strict';
  maplibregl.setWorkerUrl('../../../app/assets/vendor/maplibre-gl-csp-worker.js');
  const load = async (n) =>
    (
      await (await fetch('../../../tests/fixtures/cycle13/' + n + '.json')).json()
    ).features[0].geometry.coordinates.map((c) => [c[0], c[1]]);
  const [fast, eco, comp] = await Promise.all([
    load('hc-fast'),
    load('hc-economyMix'),
    load('hc-combinedMix'),
  ]);
  // data-roads="muted" : couleurs routières mêlées au fond (part data-mix, défaut 0,55) pour que les
  // itinéraires colorés ressortent. Les teintes restent reconnaissables, en plus doux.
  const hex = (c) => c.match(/\w\w/g).map((x) => parseInt(x, 16));
  const mix = (a, b, t) =>
    '#' +
    hex(a)
      .map((v, i) =>
        Math.round(v + (hex(b)[i] - v) * t)
          .toString(16)
          .padStart(2, '0'),
      )
      .join('');
  function paramsFor(el, mode) {
    if (el.dataset.roads !== 'muted') return window.HCParams;
    const p = JSON.parse(JSON.stringify(window.HCParams)),
      t = Number(el.dataset.mix || 0.55),
      pal = p.map[mode];
    for (const k of ['toll', 'freeway', 'trunk', 'primary', 'secondary', 'tertiary'])
      if (pal[k]) pal[k] = pal[k].map((c) => mix(c, pal.ground, t));
    return p;
  }
  const line = (id, color, width, casing) => [
    {
      id: id + '-c',
      type: 'line',
      source: id,
      layout: { 'line-join': 'round', 'line-cap': 'round' },
      paint: { 'line-color': casing, 'line-width': width + 5 },
    },
    {
      id,
      type: 'line',
      source: id,
      layout: { 'line-join': 'round', 'line-cap': 'round' },
      paint: { 'line-color': color, 'line-width': width },
    },
  ];
  const ready = [];
  for (const el of document.querySelectorAll('.map')) {
    const view = el.dataset.view,
      mode = el.dataset.mode || 'day',
      casing = mode === 'night' ? '#0b1220' : '#ffffff',
      style = HCStyleFromParams(window.HCMapStyle, paramsFor(el, mode), mode);
    const map = new maplibregl.Map({
      container: el,
      style,
      interactive: false,
      attributionControl: false,
      // data-center="lon,lat" et data-zoom : cadrage libre (défaut : Pau, zoom ville).
      center: el.dataset.center ? el.dataset.center.split(',').map(Number) : [-0.37, 43.305],
      zoom: Number(el.dataset.zoom || 12.6),
    });
    ready.push(
      new Promise((resolve) =>
        map.on('load', () => {
          if (view === 'choice' && el.dataset.routes) {
            // data-routes="eco:#..,comp:#..,fast:#.." : trois itinéraires, l'Éco (choisi) dessus et plus épais.
            const colors = Object.fromEntries(el.dataset.routes.split(',').map((x) => x.split(':')));
            const sets = { fast, comp, eco };
            // data-selected : l'itinéraire choisi (défaut eco) est dessiné en dernier et plus épais.
            const sel = el.dataset.selected || 'eco',
              order = ['fast', 'comp', 'eco'].filter((k) => k !== sel).concat(sel);
            for (const k of order) {
              if (!colors[k]) continue; // itinéraire pas encore trouvé (maquette « calcul en cours »)
              map.addSource(k, { type: 'geojson', data: { type: 'LineString', coordinates: sets[k] } });
              for (const l of line(k, colors[k], k === sel ? 8 : 5, casing)) map.addLayer(l);
            }
            // data-ends : départ (rond violet) et arrivée (épingle), communs aux trois tracés.
            if (el.dataset.ends) {
              for (const [cls, at] of [
                ['end-a', eco[0]],
                ['end-b', eco[eco.length - 1]],
              ]) {
                const node = document.createElement('div');
                node.className = cls;
                new maplibregl.Marker({ element: node }).setLngLat(at).addTo(map);
              }
            }
            const b = new maplibregl.LngLatBounds();
            [...fast, ...eco, ...comp].forEach((c) => b.extend(c));
            map.fitBounds(b, {
              padding: JSON.parse(el.dataset.pad || '{"top":120,"bottom":360,"left":40,"right":40}'),
              duration: 0,
            });
            // data-bubbles : étiquettes posées sur chaque tracé, là où il s'écarte des autres
            // (window.routeBubble(kind) fournit le HTML ; ordre d'affichage : choisi au-dessus).
            if (el.dataset.bubbles && window.routeBubble) {
              // Point de chaque tracé le plus éloigné des autres tracés ET des bulles déjà posées
              // (en pixels écran après cadrage), pour que les bulles ne se superposent jamais.
              const px = (c) => map.project(c);
              const placed = [];
              const far = (pts, others) => {
                const sample = others
                  .flat()
                  .filter((_, j) => j % 9 === 0)
                  .map(px);
                let best = pts[0],
                  bestScore = -1;
                for (let i = Math.floor(pts.length * 0.1); i < pts.length * 0.9; i += 5) {
                  const q = px(pts[i]);
                  // Bulle entière dans la zone de carte visible (au-dessus de la feuille du bas).
                  const pad = JSON.parse(el.dataset.pad || '{"top":120,"bottom":360}'),
                    W = el.clientWidth,
                    H = el.clientHeight;
                  if (q.x < 50 || q.x > W - 50 || q.y < pad.top + 50 || q.y > H - pad.bottom + 20) continue;
                  const dRoute = Math.min(...sample.map((o) => Math.hypot(o.x - q.x, o.y - q.y)));
                  const dBubble = placed.length
                    ? Math.min(...placed.map((o) => Math.hypot(o.x - q.x, o.y - q.y)))
                    : 999;
                  const score = Math.min(dRoute, 24) + 2 * Math.min(dBubble, 120);
                  if (score > bestScore) (bestScore = score), (best = pts[i]);
                }
                placed.push(px(best));
                return best;
              };
              const at = {};
              // Le tracé le plus contraint (moins de portion propre) choisit d'abord.
              at.fast = far(fast, [eco, comp]);
              if (colors.comp) at.comp = far(comp, [eco, fast]);
              at.eco = far(eco, [fast, comp]);
              for (const k of ['fast', 'comp', 'eco'].filter((x) => colors[x])) {
                const node = document.createElement('div');
                node.innerHTML = window.routeBubble(k, sel);
                new maplibregl.Marker({ element: node.firstElementChild, anchor: 'bottom' })
                  .setLngLat(at[k])
                  .addTo(map);
              }
            }
          } else if (view === 'choice') {
            map.addSource('fast', { type: 'geojson', data: { type: 'LineString', coordinates: fast } });
            map.addSource('eco', { type: 'geojson', data: { type: 'LineString', coordinates: eco } });
            for (const l of line('fast', mode === 'night' ? '#5b6b82' : '#9aa6b8', 5, casing))
              map.addLayer(l);
            for (const l of line('eco', el.dataset.eco || '#00C97F', 7, casing)) map.addLayer(l);
            const b = new maplibregl.LngLatBounds();
            [...fast, ...eco].forEach((c) => b.extend(c));
            const pad = JSON.parse(el.dataset.pad || '{"top":120,"bottom":360,"left":40,"right":40}');
            map.fitBounds(b, { padding: pad, duration: 0 });
          }
          if (view === 'nav') {
            map.addSource('nav', {
              type: 'geojson',
              data: { type: 'LineString', coordinates: fast.slice(0, 80) },
            });
            for (const l of line('nav', el.dataset.route || '#1F5BFF', 16, casing)) map.addLayer(l);
            map.jumpTo({
              center: fast[14],
              zoom: 16.6,
              pitch: 55,
              bearing: 80,
              padding: { top: Number(el.dataset.top || 340), bottom: 0, left: 0, right: 0 },
            });
            const pin = document.createElement('div');
            pin.innerHTML = HCVehicleSvg('pastille3d', 60, 55, el.dataset.route || '#1F5BFF');
            new maplibregl.Marker({ element: pin, pitchAlignment: 'viewport', rotationAlignment: 'map' })
              .setLngLat(fast[14])
              .addTo(map);
          }
          map.once('idle', resolve);
        }),
      ),
    );
  }
  await Promise.all(ready);
  window.maquetteReady = true;
})();
