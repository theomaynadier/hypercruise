/* Live observations are a display layer only. Never passed to the planner or navigation. */
(function (root) {
  'use strict';
  const TTL = 15 * 60 * 1000,
    empty = () => ({ type: 'FeatureCollection', features: [] });
  function visible(data, now = Date.now()) {
    const validPoint = (c) =>
      Array.isArray(c) &&
      c.length === 2 &&
      c.every(Number.isFinite) &&
      c[0] >= -180 &&
      c[0] <= 180 &&
      c[1] >= -85 &&
      c[1] <= 85;
    const seen = new Map();
    for (const f of data?.features || []) {
      const p = f.properties,
        g = f.geometry,
        c = g?.coordinates;
      if (
        !p ||
        !(root.HCRouteTraffic ? root.HCRouteTraffic.classify(p) : p.status === 'jam') ||
        !Number.isFinite(p.observedAt) ||
        p.observedAt > now + 120000 ||
        now - p.observedAt > TTL
      )
        continue;
      const point = g?.type === 'Point' && validPoint(c),
        line =
          g?.type === 'LineString' &&
          Array.isArray(c) &&
          c.length >= 2 &&
          c.length < 5000 &&
          c.every(validPoint);
      if (!point && !line) continue;
      const key = p.id || JSON.stringify(c) + ':' + p.road;
      const prev = seen.get(key);
      if (!prev || prev.properties.observedAt < p.observedAt) seen.set(key, f);
    }
    return { type: 'FeatureCollection', features: [...seen.values()] };
  }
  function create({
    map,
    request,
    document: doc = root.document,
    storage = root.localStorage,
    setTimer = root.setTimeout.bind(root),
    clearTimer = root.clearTimeout.bind(root),
    now = Date.now,
  }) {
    const $ = (id) => doc.getElementById(id);
    let enabled = true,
      active = true,
      busy = false,
      serial = 0,
      timer = null,
      moveTimer = null,
      data = null,
      error = false,
      destroyed = false,
      queued = false,
      lastFetch = 0;
    try {
      enabled = storage.getItem('hc.traffic') !== 'off';
    } catch (_) {}
    function draw() {
      const collection = enabled ? visible(data, now()) : empty();
      map.setTrafficData?.(collection);
      map.setRouteTrafficVisible?.(enabled);
      const state = $('trafficStatus'),
        button = $('trafficSettings');
      $('trafficEnabled').checked = enabled;
      let label;
      if (!enabled) label = 'Trafic masqué';
      else if (error)
        label = collection.features.length
          ? 'Connexion perdue · dernières mesures visibles'
          : 'Trafic indisponible · réessai automatique';
      else if (!data) label = busy ? 'Chargement du trafic…' : 'Trafic · en attente';
      else if (!data.supported) label = 'Pas de couverture dans cette zone';
      else if (!data.measured) label = 'Aucune mesure récente dans cette zone';
      else {
        const recent = (data.sources || [])
          .map((s) => s.observedAt)
          .filter((t) => Number.isFinite(t) && t > 0 && now() - t <= TTL && t <= now() + 120000);
        label = recent.length
          ? 'Mesures à ' +
            new Date(Math.min(...recent)).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' })
          : 'Mesures expirées';
        if (data.failed) label += ' · flux partiellement indisponible';
      }
      const tt = map.tomtomTrafficState;
      if (enabled && tt?.configured && tt.active) {
        if (tt.viewAllowed === false) label = 'Zoome pour voir le trafic TomTom · largeur maximale 50 km';
        else if (!tt.failed && tt.state === 'live') label = 'TomTom connecté · couverture selon les routes';
        else if (!tt.failed && tt.state === 'ready') label = 'TomTom · connexion en cours';
        else label = 'TomTom indisponible · données publiques ci-dessous';
      }
      state.textContent = label;
      const summary = $('trafficSettingsState');
      if (summary) summary.textContent = label;
      button.dataset.state = collection.features.length
        ? 'alerts'
        : enabled &&
            data?.measured &&
            !error &&
            (data.sources || []).some(
              (s) => s.observedAt > 0 && now() - s.observedAt <= TTL && s.observedAt <= now() + 120000,
            )
          ? 'live'
          : 'unknown';
      $('trafficCount').textContent = collection.features.length
        ? collection.features.length +
          ' zone' +
          (collection.features.length > 1 ? 's' : '') +
          ' de ralentissement mesurée' +
          (collection.features.length > 1 ? 's' : '') +
          ' sur la carte'
        : 'Les zones sans mesure ne sont pas considérées comme fluides.';
      if (
        enabled &&
        tt?.configured &&
        tt.active &&
        tt.viewAllowed !== false &&
        !tt.failed &&
        tt.state === 'live'
      )
        button.dataset.state = 'live';
      if (tt?.configured)
        $('trafficCount').textContent = 'Données publiques : ' + $('trafficCount').textContent;
      $('trafficRefresh').disabled = busy || !enabled;
    }
    function schedule() {
      clearTimer(timer);
      if (active && enabled && !destroyed) timer = setTimer(() => refresh(), 60000);
    }
    async function refresh() {
      if (!active || !enabled || busy || destroyed) return;
      const bounds = map.getTrafficBounds?.();
      if (!bounds) {
        error = true;
        draw();
        schedule();
        return;
      }
      busy = true;
      lastFetch = now();
      const token = ++serial;
      draw();
      try {
        const result = await request('traffic', bounds);
        if (token === serial && active && enabled && !destroyed) {
          data = result;
          error = false;
        }
      } catch (_) {
        if (token === serial) error = true;
      } finally {
        busy = false;
        if (!destroyed) {
          draw();
          if (queued && active && enabled) {
            queued = false;
            refresh();
          } else schedule();
        }
      }
    }
    function expire() {
      if (destroyed) return;
      draw();
    }
    function open(feature) {
      draw();
      const settings = $('settings');
      doc.querySelectorAll('dialog[open]').forEach((d) => {
        if (d !== settings) d.close();
      });
      if (!settings.open) {
        $('settingsButton')?.click();
        if (!settings.open) settings.showModal();
      }
      if (feature) {
        const p = feature.properties,
          el = $('trafficSelected');
        el.hidden = false;
        el.textContent =
          (p.status === 'jam' ? 'Bouchon' : 'Ralentissement') +
          ' · ' +
          p.road +
          (p.direction ? ' · ' + p.direction : '') +
          (p.sectionMeters
            ? ' · tronçon mesuré ' +
              (p.sectionMeters >= 1000
                ? (p.sectionMeters / 1000).toLocaleString('fr-FR', { maximumFractionDigits: 1 }) + ' km'
                : p.sectionMeters + ' m')
            : ' · limites du tronçon indisponibles') +
          ' · mesure à ' +
          new Date(p.observedAt).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' }) +
          ' · ' +
          p.source;
      }
      $('trafficSettings').open = true;
      $('trafficSettings').scrollIntoView({ block: 'start', behavior: 'smooth' });
    }
    $('trafficSettings').addEventListener('toggle', () => {
      if ($('trafficSettings').open) {
        draw();
        refresh();
      }
    });
    $('trafficEnabled').onchange = () => {
      enabled = $('trafficEnabled').checked;
      serial++;
      try {
        storage.setItem('hc.traffic', enabled ? 'on' : 'off');
      } catch (_) {}
      if (!enabled) {
        clearTimer(timer);
        data = null;
      }
      draw();
      if (enabled) {
        if (busy) queued = true;
        else refresh();
      }
    };
    $('trafficRefresh').onclick = () => refresh();
    map.onTrafficFeature = (feature) => open(feature);
    map.on?.('moveend', () => {
      clearTimer(moveTimer);
      if (active && enabled && !destroyed)
        moveTimer = setTimer(
          () => {
            if (busy) queued = true;
            else refresh();
          },
          Math.max(800, 10000 - (now() - lastFetch)),
        );
    });
    const ageTimer = root.setInterval?.(expire, 15000);
    draw();
    refresh();
    return {
      refresh,
      redraw: draw,
      pause() {
        active = false;
        serial++;
        clearTimer(timer);
        clearTimer(moveTimer);
      },
      resume() {
        if (destroyed) return;
        active = true;
        draw();
        if (busy) queued = true;
        else refresh();
      },
      destroy() {
        destroyed = true;
        serial++;
        clearTimer(timer);
        clearTimer(moveTimer);
        if (ageTimer) root.clearInterval(ageTimer);
        map.setTrafficData?.(empty());
      },
      getState: () => ({ enabled, active, busy, data, error }),
    };
  }
  root.HCTraffic = { visible, create, TTL };
})(typeof window !== 'undefined' ? window : globalThis);
