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
  const [fast, eco] = await Promise.all([load('hc-fast'), load('hc-economyMix')]);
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
      style = HCStyleFromParams(window.HCMapStyle, window.HCParams, mode);
    const map = new maplibregl.Map({
      container: el,
      style,
      interactive: false,
      attributionControl: false,
      center: [-0.37, 43.305],
      zoom: 12.6,
    });
    ready.push(
      new Promise((resolve) =>
        map.on('load', () => {
          if (view === 'choice') {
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
