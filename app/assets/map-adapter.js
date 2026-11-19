/* Vector presentation adapter. Routing and route coordinates remain unchanged. */
(function (root) {
  'use strict';
  const oldL = root.L,
    ML = root.maplibregl;
  if (!ML || (typeof ML.supported === 'function' && !ML.supported())) {
    root.HCVectorUnavailable = true;
    return;
  }
  ML.setWorkerUrl('vendor/maplibre-gl-csp-worker.js');
  let next = 0;
  // Keep loaded vector tiles on screen while new requests wait for the gesture to settle.
  const trafficOwners = new Map();
  if (ML.addProtocol)
    ML.addProtocol('hcflow', async (params, controller) => {
      const match = /^hcflow:\/\/tiles\/(\d+)\/(\d+\/\d+\/\d+\/\d+\.pbf)(\?r=\d+)?$/.exec(params.url),
        owner = match && trafficOwners.get(Number(match[1]));
      if (!owner) throw new Error('Invalid traffic tile');
      await owner.waitForTrafficTiles(controller.signal);
      const response = await root.fetch(
        'https://appassets.androidplatform.net/tomtom-traffic/' + match[2] + (match[3] || ''),
        { signal: controller.signal },
      );
      if (!response.ok) throw new Error('Traffic tile unavailable');
      return { data: await response.arrayBuffer() };
    });
  // halo : px ajoutés au tracé pour son bord (1 = ancien bord fin ; hc-params : 2 × bord / 3 à z17).
  // Couleurs et largeurs du trafic : paramètres validés au labo (HCParams.traffic), sinon anciennes valeurs.
  const trafficStyle = () =>
    root.HCTrafficStyle
      ? root.HCTrafficStyle(root.HCParams)
      : {
          slow: '#f59e24',
          jam: '#ed424d',
          slowEdge: '#b16d0c',
          jamEdge: '#a5202d',
          line: null,
          outline: null,
        };
  const routeWidth = (weight, halo = false) => {
    const extra = halo === true ? 1 : halo || 0;
    // Courbe partagée avec les routes élargies et le trafic (map-classes.js).
    if (root.HCRouteWidthExpr) return root.HCRouteWidthExpr(weight, extra);
    return [
      'interpolate',
      ['exponential', 1.2],
      ['zoom'],
      5,
      weight * 0.08 + extra * 0.7,
      9,
      weight * 0.12 + extra * 0.9,
      11,
      weight * 0.19 + extra,
      12,
      weight * 0.26 + extra * 1.2,
      13,
      weight * 0.38 + extra * 1.5,
      14,
      weight * 0.52 + extra * 1.8,
      15,
      weight * 0.7 + extra * 2.2,
      16,
      weight * 0.88 + extra * 2.7,
      17,
      weight + extra * 3,
      20,
      weight * 1.12 + extra * 3,
    ];
  };
  const xy = (p) => [p[1], p[0]],
    feature = (type, coordinates) => ({ type: 'Feature', properties: {}, geometry: { type, coordinates } });
  class MapView {
    constructor(id) {
      this.trafficOwner = ++next;
      trafficOwners.set(this.trafficOwner, this);
      this.trafficTilesAllowed = false;
      this.trafficWaiters = new Set();
      this.items = new Set();
      this.ready = false;
      this.autoPerspective = true;
      this.navigationMode = false;
      this.cameraWrite = false;
      this.m = new ML.Map({
        container: id,
        style: root.HCMapStyleDay || root.HCMapStyle,
        center: [-0.3708, 43.2951],
        zoom: 12,
        maxPitch: 70,
        attributionControl: false,
        renderWorldCopies: false,
        fadeDuration: 150,
        transformCameraUpdate: (next) => this.transformCamera(next),
      });
      this.m.addControl(
        new ML.AttributionControl({
          compact: true,
          customAttribution:
            '<a href="https://openfreemap.org/" target="_blank" rel="noopener">OpenFreeMap</a>',
        }),
        'bottom-right',
      );
      // Mentions repliées en « ⓘ » au départ (un appui les déplie) : ouvertes, elles couvrent la carte.
      this.m.once?.('load', () =>
        this.m
          .getContainer?.()
          ?.querySelector('.maplibregl-ctrl-attrib')
          ?.classList.remove('maplibregl-compact-show'),
      );
      this.m.on('style.load', () => {
        this.ready = true;
        this.setNightMode(!!this.nightMode);
        this.applyNavigationStyle();
        this.drawTraffic();
        this.drawTomTomTraffic();
        for (const item of this.items) item.draw();
      });
      this.m.on('moveend', () => this.scheduleRouteTraffic());
      this.m.on('sourcedata', (e) => {
        if (e?.sourceId === 'hc-tomtom' && e.isSourceLoaded) this.scheduleRouteTraffic();
      });
      this.m.on('styledata', () => {
        if (this.ready && this.tomtomConfig && !this.m.getSource('hc-tomtom') && !this.tomtomRestore) {
          this.tomtomRestore = true;
          root.setTimeout(() => {
            this.tomtomRestore = false;
            if (this.tomtomConfig && !this.m.getSource('hc-tomtom')) this.drawTomTomTraffic();
          }, 0);
        }
      });
      this.m.on('error', (e) => {
        if (e.sourceId === 'hc-tomtom') {
          if (this.onTomTomError) this.onTomTomError();
          return;
        }
        if (root.onMapLoadError) root.onMapLoadError();
      });
      new ResizeObserver(() => this.m.resize()).observe(document.getElementById(id));
    }
    setTrafficTileLoading(allowed) {
      this.trafficTilesAllowed = !!allowed;
      if (allowed) {
        for (const wake of [...this.trafficWaiters]) wake();
      }
    }
    waitForTrafficTiles(signal) {
      if (signal.aborted) return Promise.reject(new DOMException('Aborted', 'AbortError'));
      if (this.trafficTilesAllowed) return Promise.resolve();
      return new Promise((resolve, reject) => {
        const cleanup = () => {
            this.trafficWaiters.delete(wake);
            signal.removeEventListener('abort', abort);
          },
          wake = () => {
            cleanup();
            resolve();
          },
          abort = () => {
            cleanup();
            reject(new DOMException('Aborted', 'AbortError'));
          };
        this.trafficWaiters.add(wake);
        signal.addEventListener('abort', abort, { once: true });
      });
    }
    setTomTomTraffic(config) {
      if (!config) this.setTrafficTileLoading(false);
      const key = config ? config.generation + ':' + config.epoch : '';
      if (key === this.tomtomKey) return;
      this.tomtomKey = key;
      this.tomtomConfig = config;
      this.drawTomTomTraffic();
      this.scheduleRouteTraffic();
    }
    drawTomTomTraffic() {
      if (!this.ready) return;
      const m = this.m,
        c = this.tomtomConfig;
      for (const id of ['hc-tomtom-outline', 'hc-tomtom-line']) if (m.getLayer(id)) m.removeLayer(id);
      if (m.getSource('hc-tomtom')) m.removeSource('hc-tomtom');
      if (!c) return;
      m.addSource('hc-tomtom', {
        type: 'vector',
        tiles: [
          (ML.addProtocol
            ? 'hcflow://tiles/' + this.trafficOwner + '/'
            : 'https://appassets.androidplatform.net/tomtom-traffic/') +
            c.generation +
            '/{z}/{x}/{y}.pbf?r=' +
            c.epoch,
        ],
        minzoom: 0,
        maxzoom: 18,
        attribution:
          'Traffic © ' +
          new Date().getFullYear() +
          ' <a href="https://www.tomtom.com/" target="_blank" rel="noopener">TomTom</a>',
      });
      const speed = ['get', 'relative_speed'],
        closed = ['==', ['get', 'road_closure'], true],
        filter = [
          'any',
          closed,
          ['all', ['==', ['typeof', speed], 'number'], ['>=', speed, 0], ['<', speed, 0.5]],
        ],
        red = ['any', closed, ['<', ['to-number', speed, 1], 0.35]],
        T = trafficStyle(),
        color = ['case', red, T.jam, T.slow];
      const side = [
        'case',
        ['==', ['get', 'part_of_two_way_road'], true],
        ['case', ['==', ['get', 'left_hand_traffic'], true], -1, 1],
        0,
      ];
      const offset = [
        'interpolate',
        ['linear'],
        ['zoom'],
        8,
        ['*', side, 0.8],
        12,
        ['*', side, 1.2],
        15,
        ['*', side, 2],
        18,
        ['*', side, 3],
      ];
      for (const outline of [true, false])
        m.addLayer(
          {
            id: outline ? 'hc-tomtom-outline' : 'hc-tomtom-line',
            source: 'hc-tomtom',
            'source-layer': 'Traffic flow',
            type: 'line',
            filter,
            layout: { 'line-cap': 'round', 'line-join': 'round' },
            paint: {
              'line-color': outline ? ['case', red, T.jamEdge, T.slowEdge] : color,
              'line-width': outline
                ? T.tomtomOutline ||
                  T.outline || ['interpolate', ['linear'], ['zoom'], 8, 2.5, 12, 4, 15, 6, 18, 9]
                : T.tomtomLine ||
                  T.line || ['interpolate', ['linear'], ['zoom'], 8, 1.5, 12, 2.5, 15, 4.5, 18, 7.5],
              'line-offset': T.tomtomOffset ? T.tomtomOffset(side) : offset,
              'line-opacity': 0.95,
            },
          },
          this.labelLayer(),
        );
      this.raiseTraffic();
    }
    getTrafficObservations() {
      if (!this.ready || !this.m.getSource('hc-tomtom')) return [];
      const observedAt = this.tomtomTrafficState?.lastSuccess;
      if (!Number.isFinite(observedAt) || Date.now() - observedAt > 180000) return [];
      return this.m
        .querySourceFeatures('hc-tomtom', { sourceLayer: 'Traffic flow' })
        .slice(0, 1000)
        .filter(
          (f) =>
            f.geometry?.type === 'LineString' &&
            (Number.isFinite(f.properties?.relative_speed) || f.properties?.road_closure === true),
        )
        .map((f) => ({
          type: 'Feature',
          geometry: f.geometry,
          properties: {
            speedRatio: f.properties.relative_speed,
            confidence: 0.65,
            observedAt,
            roadClosure: f.properties.road_closure === true,
            source: 'TomTom Orbis',
          },
        }));
    }
    getTrafficView() {
      const bounds = this.getTrafficBounds(),
        box = this.m.getContainer();
      let widthMeters = this.visibleWidthMeters(this.m.getZoom());
      if (this.m.unproject && box.clientWidth && box.clientHeight) {
        const a = this.m.unproject([0, box.clientHeight / 2]),
          b = this.m.unproject([box.clientWidth, box.clientHeight / 2]),
          r = Math.PI / 180,
          dlat = (b.lat - a.lat) * r,
          dlon = (b.lng - a.lng) * r,
          h = Math.sin(dlat / 2) ** 2 + Math.cos(a.lat * r) * Math.cos(b.lat * r) * Math.sin(dlon / 2) ** 2;
        widthMeters = 12742000 * Math.asin(Math.min(1, Math.sqrt(h)));
      }
      return { ...bounds, widthMeters };
    }
    getTrafficBounds() {
      const b = this.m.getBounds();
      return {
        west: b.getWest(),
        south: Math.max(-85, b.getSouth()),
        east: b.getEast(),
        north: Math.min(85, b.getNorth()),
      };
    }
    setRouteTrafficVisible(visible) {
      this.routeTrafficVisible = !!visible;
      this.scheduleRouteTraffic();
    }
    setRouteTrafficObservations(features) {
      this.routeTrafficObservations = features;
      this.scheduleRouteTraffic();
    }
    scheduleRouteTraffic() {
      if (this.routeTrafficTimer || ![...this.items].some((i) => i.options?.routeTraffic)) return;
      this.routeTrafficTimer = root.setTimeout(() => {
        this.routeTrafficTimer = null;
        for (const item of this.items) if (item.options?.routeTraffic) item.refreshTraffic();
      }, 200);
    }
    routeTrafficFeatures() {
      if (this.routeTrafficVisible === false) return [];
      const now = Date.now();
      return [
        ...(this.trafficData?.features || []),
        ...(this.routeTrafficObservations || []),
        ...this.getTrafficObservations(),
      ].filter(
        (f) =>
          Number.isFinite(f.properties?.observedAt) &&
          now - f.properties.observedAt <= 900000 &&
          f.properties.observedAt <= now + 2000,
      );
    }
    setTrafficData(data) {
      this.trafficData = data;
      this.drawTraffic();
      this.scheduleRouteTraffic();
    }
    drawTraffic() {
      if (!this.ready) return;
      const m = this.m,
        raw = this.trafficData || { type: 'FeatureCollection', features: [] },
        data = {
          ...raw,
          features: raw.features
            .filter((f) =>
              root.HCRouteTraffic
                ? root.HCRouteTraffic.classify(f.properties || {})
                : f.properties?.roadClosure === true || f.properties?.status === 'jam',
            )
            .map((f) => ({
              ...f,
              properties: {
                ...f.properties,
                status: root.HCRouteTraffic ? root.HCRouteTraffic.classify(f.properties || {}) : 'jam',
              },
            })),
        };
      if (m.getSource('hc-traffic')) {
        m.getSource('hc-traffic').setData(data);
        this.raiseTraffic();
        return;
      }
      m.addSource('hc-traffic', {
        type: 'geojson',
        data,
        attribution:
          'Trafic : Bison Futé / DIR · © <a href="https://www.openstreetmap.org/copyright" target="_blank" rel="noopener">OpenStreetMap</a>',
      });
      const T = trafficStyle(),
        before = this.labelLayer(),
        color = ['match', ['get', 'status'], 'jam', T.jam, T.slow],
        points = ['==', ['geometry-type'], 'Point'],
        lines = ['==', ['geometry-type'], 'LineString'];
      const width = T.line || [
        'interpolate',
        ['exponential', 1.2],
        ['zoom'],
        8,
        1.5,
        11,
        2.4,
        13,
        3.5,
        15,
        5.5,
        17,
        8,
        20,
        10,
      ];
      m.addLayer(
        {
          id: 'hc-traffic-outline',
          type: 'line',
          source: 'hc-traffic',
          filter: lines,
          layout: { 'line-cap': 'round', 'line-join': 'round' },
          paint: {
            'line-color': ['match', ['get', 'status'], 'jam', T.jamEdge, T.slowEdge],
            'line-width': T.outline || [
              'interpolate',
              ['exponential', 1.2],
              ['zoom'],
              8,
              3,
              11,
              3.9,
              13,
              5,
              15,
              7,
              17,
              9.5,
              20,
              11.5,
            ],
            'line-opacity': 0.95,
          },
        },
        before,
      );
      m.addLayer(
        {
          id: 'hc-traffic-line',
          type: 'line',
          source: 'hc-traffic',
          filter: lines,
          layout: { 'line-cap': 'round', 'line-join': 'round' },
          paint: { 'line-color': color, 'line-width': width, 'line-opacity': 1 },
        },
        before,
      );
      m.addLayer(
        {
          id: 'hc-traffic-halo',
          type: 'circle',
          source: 'hc-traffic',
          filter: points,
          paint: { 'circle-radius': 14, 'circle-color': color, 'circle-opacity': 0.15 },
        },
        before,
      );
      m.addLayer(
        {
          id: 'hc-traffic',
          type: 'circle',
          source: 'hc-traffic',
          filter: points,
          paint: {
            'circle-radius': 6,
            'circle-color': color,
            'circle-stroke-color': '#fff',
            'circle-stroke-width': 2,
          },
        },
        before,
      );
      for (const layer of ['hc-traffic', 'hc-traffic-line'])
        m.on('click', layer, (e) => {
          if (this.onTrafficFeature && e.features?.length) this.onTrafficFeature(e.features[0]);
        });
      this.raiseTraffic();
    }
    raiseTraffic() {
      if (!this.ready) return;
      const routeLayers = new Set();
      for (const item of this.items)
        if (!item.circle) {
          routeLayers.add(item.id + '-traffic');
          routeLayers.add(item.id + '-glow');
          routeLayers.add(item.id + '-halo');
          routeLayers.add(item.id);
        }
      const before =
        this.m.getStyle().layers.find((layer) => routeLayers.has(layer.id))?.id || this.labelLayer();
      for (const id of [
        'hc-traffic-outline',
        'hc-traffic-line',
        'hc-traffic-halo',
        'hc-traffic',
        'hc-tomtom-outline',
        'hc-tomtom-line',
      ])
        if (this.m.getLayer(id)) this.m.moveLayer(id, before);
      // Bande de trafic de chaque tracé juste au-dessus de son bord, sous le cœur du tracé.
      for (const item of this.items)
        if (!item.circle && this.m.getLayer(item.id + '-traffic') && this.m.getLayer(item.id))
          this.m.moveLayer(item.id + '-traffic', item.id);
    }

    visibleWidthMeters(z, latitude) {
      const lat = Number.isFinite(latitude) ? latitude : (this.m?.getCenter?.().lat ?? 43.3),
        width = Math.max(1, this.m?.getContainer?.().clientWidth || 390);
      return (
        (40075016.68557849 * Math.cos((Math.min(85, Math.abs(lat)) * Math.PI) / 180) * width) /
        (512 * Math.pow(2, z))
      );
    }
    // Inclinaison selon la largeur visible : une seule courbe continue de 7 km (à plat) à 700 m (pleine
    // inclinaison). Avant 0.8.86 : quatre paliers lissés séparément, la pente s'arrêtait à chaque palier
    // pendant un zoom au doigt (« accrocs », retour de Théo). Même allure : 32 % à 5 km, ≈ 85 % à 2 km.
    pitchForZoom(z, latitude) {
      const width = this.visibleWidthMeters(z, latitude),
        limit = this.navigationMode ? 55 : 60;
      if (width >= 7000) return 0;
      if (width <= 700) return limit;
      // Exposant choisi pour garder 32 % à 5 km (repère des tests depuis 0.8.6x).
      const t = Math.log(7000 / width) / Math.log(10),
        k = Math.log(0.68) / Math.log(1 - Math.log(1.4) / Math.log(10));
      return limit * (1 - Math.pow(1 - t, k));
    }
    transformCamera(next) {
      if (this.cameraWrite || this.freeCamera || !this.m) return {};
      if (Math.abs(next.zoom - this.m.getZoom()) < 1e-9) return {};
      return { pitch: this.autoPerspective ? this.pitchForZoom(next.zoom, next.center?.lat) : 0 };
    }
    writeCamera(fn) {
      this.cameraWrite = true;
      try {
        fn();
      } finally {
        this.cameraWrite = false;
      }
      return this;
    }
    setFreeCamera(free) {
      const changed = free && !this.freeCamera;
      this.freeCamera = !!free;
      if (changed) this.m.stop?.();
      return this;
    }
    setNavigationArrows(route, progress = 0) {
      if (!this.navigationArrows && root.HCNavArrows) this.navigationArrows = root.HCNavArrows.create(this.m);
      this.navigationArrows?.set(route, progress);
    }
    setNightMode(night) {
      this.nightMode = !!night;
      if (!this.ready || !root.HCAppearance) return this;
      this.dayPaint ||= new Map();
      const dayStyle = root.HCMapStyleDay || root.HCMapStyle,
        nightLayers = new Map((root.HCMapStyleNight?.layers || []).map((l) => [l.id, l]));
      for (const layer of dayStyle.layers || []) {
        if (!this.m.getLayer(layer.id)) continue;
        for (const [key, value] of Object.entries(layer.paint || {})) {
          if (!/^(?:background|fill|line|text|icon)(?:-halo|-outline)?-color$/.test(key)) continue;
          const id = layer.id + '|' + key;
          if (!this.dayPaint.has(id)) this.dayPaint.set(id, value);
          this.m.setPaintProperty(
            layer.id,
            key,
            night
              ? (nightLayers.get(layer.id)?.paint?.[key] ?? root.HCAppearance.nightPaint(layer, key))
              : this.dayPaint.get(id),
          );
        }
      }
      return this;
    }
    setNavigationMode(active) {
      this.freeCamera = false;
      this.navigationMode = active;
      if (active) this.autoPerspective = true;
      this.applyNavigationStyle();
      return this;
    }
    applyNavigationStyle() {
      if (!this.ready) return;
      for (const layer of this.m.getStyle().layers)
        if (layer.type === 'symbol' && layer.id.includes('shield'))
          this.m.setLayoutProperty(layer.id, 'visibility', this.navigationMode ? 'none' : 'visible');
    }
    currentRoadAt(point, heading) {
      if (!this.ready || !root.HC || !this.m.querySourceFeatures) return null;
      const now = Date.now();
      if (!this.roadCache || now - this.roadCacheAt > 1800) {
        try {
          this.roadCache = this.m
            .querySourceFeatures('openmaptiles', {
              sourceLayer: 'transportation_name',
              filter: ['any', ['has', 'name'], ['has', 'name:latin'], ['has', 'ref']],
            })
            .slice(0, 3000);
          this.roadCacheAt = now;
        } catch (_) {
          return null;
        }
      }
      let best = null,
        score = Infinity,
        vertices = 0;
      for (const f of this.roadCache) {
        const prop = f.properties || {},
          name = prop['name:fr'] || prop['name:latin'] || prop.name || '',
          ref = prop.ref || '';
        if (!name && !ref) continue;
        const chunks =
          f.geometry?.type === 'LineString'
            ? [f.geometry.coordinates]
            : f.geometry?.type === 'MultiLineString'
              ? f.geometry.coordinates
              : [];
        for (const line of chunks) {
          for (let i = 1; i < line.length; i++) {
            if (++vertices > 18000) return best;
            const a = [line[i - 1][1], line[i - 1][0]],
              b = [line[i][1], line[i][0]],
              q = root.HC.project(point, a, b);
            if (q.meters > 22) continue;
            const angle = Number.isFinite(heading)
                ? Math.abs(root.HC.angleDelta(heading, root.HC.bearing(a, b)))
                : 0,
              alignment = Math.min(angle, 180 - angle),
              cost = q.meters + alignment * 0.2;
            if (cost < score) {
              score = cost;
              best = { name: String(name), ref: String(ref).replace(/\s+/g, '') };
            }
          }
        }
      }
      return best;
    }

    roadMatch(p, heading, previous) {
      if (
        !this.ready ||
        !root.HC ||
        !root.HCNavMotion ||
        !Number.isFinite(p.accuracy) ||
        p.accuracy > 35 ||
        !this.m.querySourceFeatures
      )
        return null;
      const now = Date.now(),
        HC = root.HC;
      if (!this.snapRoads || now - this.snapRoadsAt > 1500) {
        try {
          const data = this.m.querySourceFeatures('openmaptiles', { sourceLayer: 'transportation' }),
            seen = new Set(),
            roads = [];
          let count = 0;
          for (const f of data) {
            const prop = f.properties || {};
            if (
              ![
                'motorway',
                'trunk',
                'primary',
                'secondary',
                'tertiary',
                'minor',
                'street',
                'service',
              ].includes(prop.class) ||
              prop.subclass === 'driveway' ||
              prop.access === 'no' ||
              prop.access === 'private'
            )
              continue;
            const lines =
              f.geometry?.type === 'LineString'
                ? [f.geometry.coordinates]
                : f.geometry?.type === 'MultiLineString'
                  ? f.geometry.coordinates
                  : [];
            for (const line of lines) {
              if (line.length < 2) continue;
              count += line.length;
              if (count > 24000) break;
              const key = line.map((q) => q[0].toFixed(6) + ',' + q[1].toFixed(6)).join(';');
              if (seen.has(key)) continue;
              seen.add(key);
              const coordinates = line.map((q) => [q[1], q[0]]);
              roads.push({ key, route: { coordinates, cumulative: HC.cumulative(coordinates) } });
            }
            if (count > 24000) break;
          }
          this.snapRoads = roads;
          this.snapRoadsAt = now;
        } catch (_) {
          return null;
        }
      }
      let best = null,
        score = Infinity;
      const radius = Math.max(12, Math.min(30, p.accuracy * 1.5));
      const candidates = previous
        ? [previous, ...this.snapRoads.filter((r) => r.key !== previous.key)]
        : this.snapRoads;
      for (const road of candidates) {
        const r = road.route,
          q = HC.match(r, [p.lat, p.lon], null);
        if (q.meters > radius) continue;
        const motion = new root.HCNavMotion(r),
          pose = motion.pose(q.progress),
          delta = Number.isFinite(heading) ? Math.abs(HC.angleDelta(heading, pose.heading)) : 0,
          reverse = delta > 90,
          angle = Math.min(delta, 180 - delta);
        if (p.speed >= 8 && angle > 60) continue;
        const cost = q.meters + angle * 0.22 + (previous && road.key !== previous.key ? 4 : 0);
        if (cost < score) {
          score = cost;
          best = {
            ...road,
            progress: q.progress,
            reverse,
            meters: q.meters,
            pose: { ...pose, heading: (pose.heading + (reverse ? 180 : 0)) % 360 },
          };
        }
      }
      return best;
    }
    setAutoPerspective(enabled) {
      this.autoPerspective = enabled;
      this.m.easeTo({ pitch: enabled ? this.pitchForZoom(this.m.getZoom()) : 0, duration: 300 });
      return this;
    }
    setView(p, z) {
      return this.writeCamera(() =>
        this.m.jumpTo({
          center: xy(p),
          zoom: z,
          pitch: this.autoPerspective ? this.pitchForZoom(z, p[0]) : 0,
          padding: { top: 0, bottom: 0, left: 0, right: 0 },
        }),
      );
    }
    setNavView(p, z, bearing, padding, pitch = null) {
      const ceiling = this.pitchForZoom(z, p[0]);
      return this.writeCamera(() =>
        this.m.jumpTo({
          center: xy(p),
          zoom: z,
          bearing,
          pitch: this.autoPerspective
            ? Number.isFinite(pitch)
              ? Math.min(ceiling, Math.max(0, pitch))
              : ceiling
            : 0,
          padding,
          retainPadding: false,
        }),
      );
    }
    setBearing(a) {
      this.m.setBearing(-a);
      return this;
    }
    setPitch(a, immediate = false) {
      if (immediate) this.m.jumpTo({ pitch: a });
      else this.m.easeTo({ pitch: a, duration: 250 });
      return this;
    }
    getZoom() {
      return this.m.getZoom();
    }
    getPitch() {
      return this.m.getPitch();
    }
    fitBounds(points, options = {}) {
      if (!points.length) return this;
      const bounds = new ML.LngLatBounds();
      points.forEach((p) => bounds.extend(xy(p)));
      const tl = options.paddingTopLeft || [20, 20],
        br = options.paddingBottomRight || [20, 20],
        size = this.getSize();
      const scale = Math.min(1, (size.y - 60) / Math.max(1, tl[1] + br[1]));
      this.writeCamera(() =>
        this.m.fitBounds(bounds, {
          padding: { left: tl[0], top: tl[1] * scale, right: br[0], bottom: br[1] * scale },
          maxZoom: options.maxZoom || 17,
          duration: 0,
          bearing: 0,
          pitch: 0,
        }),
      );
      return this;
    }
    on(name, fn) {
      if (name === 'click')
        this.m.on('click', (e) => fn({ latlng: { lat: e.lngLat.lat, lng: e.lngLat.lng } }));
      else this.m.on(name, fn);
      return this;
    }
    getSize() {
      const el = this.m.getContainer();
      return { x: el.clientWidth, y: el.clientHeight };
    }
    panBy(offset) {
      this.m.panBy(offset, { duration: 0 });
      return this;
    }
    removeLayer(item) {
      item.remove();
      return this;
    }
    labelLayer() {
      return this.m.getStyle().layers.find((l) => l.type === 'symbol' && !l.id.startsWith('road_one_way'))
        ?.id;
    }
  }
  class Marker {
    constructor(p, options = {}) {
      const icon = options.icon || {},
        el = document.createElement('div');
      el.className = icon.className || '';
      el.innerHTML = icon.html || '';
      if (icon.iconSize) {
        el.style.width = icon.iconSize[0] + 'px';
        el.style.height = icon.iconSize[1] + 'px';
      }
      this.marker = new ML.Marker({
        element: el,
        anchor: 'center',
        rotationAlignment: options.rotateWithView ? 'map' : 'viewport',
        pitchAlignment: options.pitchAlignment || (options.rotateWithView ? 'map' : 'viewport'),
      }).setLngLat(xy(p));
      this.element = el;
    }
    setHtml(html) {
      if (this.element.innerHTML !== html) this.element.innerHTML = html;
      return this;
    }
    addTo(map) {
      this.marker.addTo(map.m);
      return this;
    }
    setLatLng(p) {
      this.marker.setLngLat(xy(p));
      return this;
    }
    setRotation(radians) {
      this.marker.setRotation((radians * 180) / Math.PI);
      return this;
    }
    remove() {
      this.marker.remove();
    }
  }
  class Group {
    constructor() {
      this.items = [];
    }
    addTo(map) {
      this.map = map;
      this.items.forEach((i) => i.addTo(map));
      return this;
    }
    addLayer(item) {
      this.items.push(item);
      if (this.map) item.addTo(this.map);
      return this;
    }
    clearLayers() {
      this.items.forEach((i) => i.remove());
      this.items = [];
      return this;
    }
    remove() {
      this.clearLayers();
    }
  }
  class Shape {
    constructor(points, options = {}, circle = false) {
      this.points = points;
      this.options = options;
      this.circle = circle;
      this.id = 'hc-overlay-' + ++next;
      this.handlers = [];
    }
    addTo(map) {
      this.map = map;
      map.items.add(this);
      if (map.ready) this.draw();
      return this;
    }
    data() {
      if (!this.circle) return feature('LineString', this.points.map(xy));
      const [lat, lon] = this.points,
        r = this.options.radius || 1,
        points = [];
      for (let i = 0; i <= 48; i++) {
        const a = (i / 48) * Math.PI * 2;
        points.push([
          lon + (Math.cos(a) * r) / (111320 * Math.max(0.1, Math.cos((lat * Math.PI) / 180))),
          lat + (Math.sin(a) * r) / 111320,
        ]);
      }
      return feature('Polygon', [points]);
    }
    draw() {
      if (!this.map) return;
      const m = this.map.m;
      if (m.getSource(this.id)) {
        m.getSource(this.id).setData(this.data());
        return;
      }
      m.addSource(this.id, { type: 'geojson', data: this.data() });
      const before = this.map.labelLayer(),
        weight = this.options.weight || 4,
        lineWidth = this.options.adaptiveWeight ? routeWidth(weight) : this.options.weight || 1,
        haloWidth = this.options.adaptiveWeight
          ? routeWidth(weight, this.options.haloExtra ?? true)
          : weight + 3;
      if (this.options.routeTraffic) {
        this.trafficKey = null;
        m.addSource(this.id + '-traffic', {
          type: 'geojson',
          data: { type: 'FeatureCollection', features: [] },
        });
        // Trafic sur le tracé : il remplace le bord du tracé (orange ralenti, rouge bouchon) au lieu de
        // dépasser dessous ; un peu plus large que le bord pour le couvrir. Posé au-dessus du bord (raiseTraffic).
        const edge = this.options.haloExtra ?? 1,
          bandWidth = this.options.adaptiveWeight ? routeWidth(weight, edge + 0.6) : weight + 9;
        m.addLayer(
          {
            id: this.id + '-traffic',
            source: this.id + '-traffic',
            type: 'line',
            layout: { 'line-cap': 'round', 'line-join': 'round' },
            paint: {
              'line-color': ['match', ['get', 'status'], 'jam', trafficStyle().jam, trafficStyle().slow],
              'line-width': bandWidth,
              'line-opacity': 1,
            },
          },
          before,
        );
      }
      if (this.circle)
        m.addLayer(
          {
            id: this.id + '-fill',
            source: this.id,
            type: 'fill',
            paint: {
              'fill-color': this.options.color || '#2455ff',
              'fill-opacity': this.options.fillOpacity ?? 0.08,
            },
          },
          before,
        );
      else {
        // Halo lumineux diffus sous le bord (hc-params : route.glow).
        if (this.options.glow)
          m.addLayer(
            {
              id: this.id + '-glow',
              source: this.id,
              type: 'line',
              layout: { 'line-cap': 'round', 'line-join': 'round' },
              paint: {
                'line-color': this.options.glow.color,
                'line-width': this.options.adaptiveWeight
                  ? routeWidth(weight, (this.options.haloExtra ?? 1) + this.options.glow.width * 0.67)
                  : weight + 3 + 2 * this.options.glow.width,
                'line-blur': this.options.glow.width,
                'line-opacity': this.options.opacity ?? 1,
              },
            },
            before,
          );
        m.addLayer(
          {
            id: this.id + '-halo',
            source: this.id,
            type: 'line',
            layout: { 'line-cap': 'round', 'line-join': 'round' },
            paint: {
              'line-color': this.options.haloColor || '#ffffff',
              'line-width': haloWidth,
              'line-opacity': this.options.opacity ?? 1,
            },
          },
          before,
        );
      }
      m.addLayer(
        {
          id: this.id,
          source: this.id,
          type: 'line',
          layout: { 'line-cap': 'round', 'line-join': 'round' },
          paint: {
            'line-color': this.options.color || '#2455ff',
            'line-width': lineWidth,
            'line-opacity': this.options.opacity ?? 1,
          },
        },
        before,
      );
      this.handlers.forEach(([e, f]) => m.on(e, this.id, f));
      this.map.raiseTraffic();
      this.map.scheduleRouteTraffic();
    }
    refreshTraffic() {
      if (!this.map?.ready || !this.options.routeTraffic || !root.HCRouteTraffic) return;
      const features = this.map.routeTrafficFeatures(),
        key = JSON.stringify([this.points, features.map((f) => [f.geometry, f.properties])]);
      if (key === this.trafficKey) return;
      this.trafficKey = key;
      this.map.m.getSource(this.id + '-traffic')?.setData(root.HCRouteTraffic.build(this.points, features));
    }
    on(e, fn) {
      this.handlers.push([e, fn]);
      if (this.map?.ready && this.map.m.getLayer(this.id)) this.map.m.on(e, this.id, fn);
      return this;
    }
    setLatLng(p) {
      this.points = p;
      if (this.map?.ready) this.draw();
      return this;
    }
    setRadius(r) {
      this.options.radius = r;
      if (this.map?.ready) this.draw();
      return this;
    }
    bringToFront() {
      if (this.map?.ready) {
        const m = this.map.m,
          before = this.map.labelLayer();
        for (const id of [
          this.id + '-fill',
          this.id + '-glow',
          this.id + '-halo',
          this.id + '-traffic',
          this.id,
        ])
          if (m.getLayer(id)) m.moveLayer(id, before);
        this.map.raiseTraffic();
      }
      return this;
    }
    remove() {
      if (!this.map) return;
      const m = this.map.m;
      this.handlers.forEach(([e, f]) => m.off(e, this.id, f));
      for (const id of [
        this.id,
        this.id + '-fill',
        this.id + '-halo',
        this.id + '-glow',
        this.id + '-traffic',
      ])
        if (m.getLayer(id)) m.removeLayer(id);
      if (m.getSource(this.id)) m.removeSource(this.id);
      if (m.getSource(this.id + '-traffic')) m.removeSource(this.id + '-traffic');
      this.map.items.delete(this);
      this.map = null;
    }
  }
  root.L = {
    map: (id) => {
      try {
        return new MapView(id);
      } catch (e) {
        root.L = oldL;
        root.HCVectorUnavailable = true;
        document.getElementById(id).innerHTML = '';
        return oldL.map(id, {
          zoomControl: false,
          rotate: true,
          bearing: 0,
          rotateControl: false,
          touchRotate: false,
        });
      }
    },
    tileLayer: (url, options) => {
      if (root.HCVectorUnavailable) return oldL.tileLayer(url, options);
      return {
        addTo() {
          return this;
        },
        on() {
          return this;
        },
      };
    },
    layerGroup: () => new Group(),
    marker: (p, o) => new Marker(p, o),
    circle: (p, o) => new Shape(p, o, true),
    polyline: (p, o) => new Shape(p, o),
    divIcon: (o) => o,
    latLngBounds: (points) => points,
  };
  root.HCVectorMap = true;
})(window);
