/*
 * Laboratoire de maquettes Hypercruise (lab/README.md).
 *
 * Deux cadres de téléphone affichent chacun une variante (lab/variants/*.json) : même carte MapLibre que
 * l'app, style produit par HCStyleFromParams (app/assets/map-classes.js), interface pilotée par les
 * variables de HCTokensFromParams. La navigation simulée rejoue le trajet de fixture
 * tests/fixtures/cycle13/hc-fast.json (Pau → Valdurenque, Rapide) avec ses temps, ses limitations et
 * ses consignes BRouter : ni moteur de routage, ni GPS.
 */
(function () {
  'use strict';
  maplibregl.setWorkerUrl('../app/assets/vendor/maplibre-gl-csp-worker.js');
  const $ = (id) => document.getElementById(id);
  const clone = (x) => JSON.parse(JSON.stringify(x));

  /* ---------------- état ---------------- */
  const state = {
    variants: new Map(), // id → paramètres enregistrés
    work: new Map(), // id → copie de travail (réglages non enregistrés)
    left: 'hc-2027',
    right: 'actuel',
    layout: 'side',
    single: 'left',
    screen: 'nav',
    ambiance: 'day',
    device: '412x915',
    edit: 'left',
    playing: false,
    rate: 4,
    t: 0, // temps simulé depuis le départ, en secondes
  };
  const frames = { left: null, right: null };
  let route = null;

  /* ---------------- trajet de fixture ---------------- */
  const WORDS = {
    1: 'Continue tout droit',
    2: 'Tourne à gauche',
    3: 'Tourne légèrement à gauche',
    4: 'Tourne franchement à gauche',
    5: 'Tourne à droite',
    6: 'Tourne légèrement à droite',
    7: 'Tourne franchement à droite',
    8: 'Garde la gauche',
    9: 'Garde la droite',
    10: 'Fais demi-tour',
    11: 'Fais demi-tour',
    13: 'Prends le rond-point',
    14: 'Prends le rond-point',
    17: 'Prends la sortie à gauche',
    18: 'Prends la sortie à droite',
  };
  function metres(a, b) {
    const k = Math.PI / 180,
      x = (b[0] - a[0]) * k * Math.cos(((a[1] + b[1]) / 2) * k),
      y = (b[1] - a[1]) * k;
    return Math.hypot(x, y) * 6371000;
  }
  function bearing(a, b) {
    const k = Math.PI / 180,
      y = Math.sin((b[0] - a[0]) * k) * Math.cos(b[1] * k),
      x =
        Math.cos(a[1] * k) * Math.sin(b[1] * k) -
        Math.sin(a[1] * k) * Math.cos(b[1] * k) * Math.cos((b[0] - a[0]) * k);
    return (Math.atan2(y, x) / k + 360) % 360;
  }
  async function loadRoute() {
    const data = await (await fetch('../tests/fixtures/cycle13/hc-fast.json')).json();
    const f = data.features[0],
      coords = f.geometry.coordinates.map((c) => [c[0], c[1]]),
      times = f.properties.times.map(Number),
      cum = [0];
    for (let i = 1; i < coords.length; i++) cum.push(cum[i - 1] + metres(coords[i - 1], coords[i]));
    // Étiquettes de voie (classe, limitation) : chaque ligne de « messages » finit un tronçon à ses
    // coordonnées (microdegrés) ; on la reporte sur les points du tracé jusqu'à ce point.
    const rows = f.properties.messages.slice(1),
      tags = new Array(coords.length);
    let r = 0;
    for (let i = 0; i < coords.length; i++) {
      const row = rows[Math.min(r, rows.length - 1)];
      const t = row[9] || '';
      tags[i] = {
        highway: (t.match(/highway=(\S+)/) || [])[1] || '',
        maxspeed: Number((t.match(/(?:^|\s)maxspeed=(\d+)/) || [])[1]) || null,
      };
      if (
        row &&
        Math.round(coords[i][0] * 1e6) === Number(row[0]) &&
        Math.round(coords[i][1] * 1e6) === Number(row[1])
      )
        r++;
    }
    const hints = f.properties.voicehints.map((h) => ({ index: h[0], command: h[1], exit: h[2] }));
    route = { coords, times, cum, tags, hints, total: cum.at(-1), duration: times.at(-1) };
    route.a64 = times[tags.findIndex((t) => t.highway === 'motorway')] || 0;
    // Voie rapide (N126 près de Castres) : pour juger la couleur des voies rapides.
    route.trunk = times[Math.max(0, tags.findIndex((t) => t.highway === 'trunk') - 3)] || 0;
  }
  // Position simulée au temps t : interpolation entre deux points du tracé selon les temps BRouter.
  function at(t) {
    const { times, coords, cum } = route;
    let lo = 0,
      hi = times.length - 1;
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1;
      if (times[mid] <= t) lo = mid;
      else hi = mid;
    }
    const span = Math.max(1e-6, times[hi] - times[lo]),
      f = Math.min(1, Math.max(0, (t - times[lo]) / span)),
      pos = [
        coords[lo][0] + (coords[hi][0] - coords[lo][0]) * f,
        coords[lo][1] + (coords[hi][1] - coords[lo][1]) * f,
      ];
    return {
      index: lo,
      pos,
      progress: cum[lo] + (cum[hi] - cum[lo]) * f,
      speed: ((cum[hi] - cum[lo]) / span) * 3.6,
    };
  }
  function pointAt(progress) {
    const { cum, coords } = route;
    let i = cum.findIndex((c) => c >= progress);
    if (i <= 0) return coords[Math.max(0, i)];
    const f = (progress - cum[i - 1]) / Math.max(1e-6, cum[i] - cum[i - 1]);
    return [
      coords[i - 1][0] + (coords[i][0] - coords[i - 1][0]) * f,
      coords[i - 1][1] + (coords[i][1] - coords[i - 1][1]) * f,
    ];
  }

  /* ---------------- style de carte ---------------- */
  const mode = () => (state.ambiance === 'night' ? 'night' : 'day');
  const params = (id) => state.work.get(id) || state.variants.get(id);
  function buildStyle(p) {
    const m = mode(),
      style = HCStyleFromParams(window.HCMapStyle, p, m),
      r = p.route || {},
      colors = r[m] || r.day || { color: '#0850F8', casing: '#0B0F17' },
      w = r.width || 9,
      cw = r.casingWidth ?? 3,
      // Même courbe que l'app (map-classes.js) : épaisseur w, bord en px ajoutés (× 3 à z17).
      width = (core, edge = 0) => HCRouteWidthExpr(core, edge);
    style.sources['lab-route'] = { type: 'geojson', data: { type: 'LineString', coordinates: route.coords } };
    const firstSymbol = style.layers.findIndex((l) => l.type === 'symbol');
    style.layers.splice(
      firstSymbol < 0 ? style.layers.length : firstSymbol,
      0,
      // Halo lumineux autour du tracé (params.route.glow = { width, color }), sous le liseré.
      ...(r.glow
        ? [
            {
              id: 'lab-route-glow',
              type: 'line',
              source: 'lab-route',
              layout: { 'line-join': 'round', 'line-cap': 'round' },
              paint: {
                'line-color': r.glow.color,
                'line-width': width(w, (2 * cw) / 3 + r.glow.width * 0.67),
                'line-blur': r.glow.width,
              },
            },
          ]
        : []),
      {
        id: 'lab-route-casing',
        type: 'line',
        source: 'lab-route',
        layout: { 'line-join': 'round', 'line-cap': 'round' },
        paint: { 'line-color': colors.casing, 'line-width': width(w, (2 * cw) / 3) },
      },
      {
        id: 'lab-route',
        type: 'line',
        source: 'lab-route',
        layout: { 'line-join': 'round', 'line-cap': 'round' },
        paint: { 'line-color': colors.color, 'line-width': width(w) },
      },
    );
    return style;
  }

  /* ---------------- cadres ---------------- */
  // Véhicule : forme et taille réglables (params.ui.vehicle = { shape, size }).
  const VEHICLES = {
    fleche: (n) =>
      `<svg width="${n}" height="${n}" viewBox="0 0 44 44"><path d="M22 4 L37 38 L22 30 L7 38 Z" fill="#fff" stroke="#0b0f17" stroke-width="3" stroke-linejoin="round"/><path d="M22 10 L32 33 L22 27 L12 33 Z" fill="var(--hc-accent,#0850F8)"/></svg>`,
    // Pastille blanche ombrée, chevron bleu : lisible de loin, esprit des apps actuelles.
    pastille: (n) =>
      `<svg width="${n}" height="${n}" viewBox="0 0 64 64" style="filter:drop-shadow(0 4px 8px rgba(8,16,32,.35))"><circle cx="32" cy="32" r="26" fill="#fff"/><path d="M32 13 L46 45 L32 37 L18 45 Z" fill="var(--hc-accent,#0850F8)" stroke-linejoin="round"/></svg>`,
    // Pastille en relief vue en perspective : ellipse aplatie selon l'inclinaison de la caméra,
    // tranche visible, ombre au sol, chevron couché sur le dessus. Reste face à l'écran.
    pastille3d: (n, pitch = 50) => {
      const k = Math.cos((pitch * Math.PI) / 180),
        r = 26,
        ry = Math.max(8, r * k),
        t = 7 * Math.sin((pitch * Math.PI) / 180), // épaisseur visible de la tranche
        cy = 30,
        tip = cy - ry * 0.73,
        base = cy + ry * 0.5,
        notch = cy + ry * 0.2;
      return `<svg width="${n}" height="${n}" viewBox="0 0 64 64" style="overflow:visible">
        <ellipse cx="32" cy="${cy + t + ry * 0.35}" rx="${r + 3}" ry="${ry * 0.8 + 3}" fill="rgba(8,16,32,.28)" style="filter:blur(3px)"/>
        <path d="M${32 - r} ${cy} v${t} a${r} ${ry} 0 0 0 ${2 * r} 0 v${-t} z" fill="#C9D3E3"/>
        <ellipse cx="32" cy="${cy}" rx="${r}" ry="${ry}" fill="#fff"/>
        <path d="M32 ${tip} L45 ${base} L32 ${notch} L19 ${base} Z" fill="var(--hc-accent,#0850F8)" stroke-linejoin="round"/>
      </svg>`;
    },
    // Pastille posée à plat sur la route : elle suit exactement l'inclinaison (et rétrécit au loin).
    pastilleSol: (n) =>
      `<svg width="${n}" height="${n}" viewBox="0 0 64 64" style="overflow:visible"><circle cx="32" cy="35" r="27" fill="rgba(8,16,32,.25)" style="filter:blur(3px)"/><circle cx="32" cy="32" r="26" fill="#fff" stroke="#C9D3E3" stroke-width="2"/><path d="M32 13 L46 45 L32 37 L18 45 Z" fill="var(--hc-accent,#0850F8)" stroke-linejoin="round"/></svg>`,
    // Disque bleu de la marque, chevron blanc, anneau lumineux.
    halo: (n) =>
      `<svg width="${n}" height="${n}" viewBox="0 0 64 64"><circle cx="32" cy="32" r="30" fill="var(--hc-accent,#0850F8)" opacity=".22"/><circle cx="32" cy="32" r="20" fill="var(--hc-accent,#0850F8)" stroke="#fff" stroke-width="4"/><path d="M32 20 L41 41 L32 36 L23 41 Z" fill="#fff"/></svg>`,
  };
  function vehicleHtml(p) {
    const v = p?.ui?.vehicle || {};
    return (VEHICLES[v.shape] || VEHICLES.fleche)(v.size || 44, cameraParams().pitch);
  }
  function vehicleElement() {
    const el = document.createElement('div');
    el.innerHTML = VEHICLES.fleche(44);
    return el;
  }
  function createFrame(side) {
    const node = $('frameTemplate').content.firstElementChild.cloneNode(true);
    $('frames').append(node);
    const frame = {
      side,
      node,
      device: node.querySelector('.device'),
      map: null,
      marker: null,
      styleKey: '',
    };
    node.querySelector('.frame-title').onclick = () => setEdit(side);
    frame.map = new maplibregl.Map({
      container: node.querySelector('.map'),
      style: buildStyle(params(state[side])),
      center: route.coords[0],
      zoom: 16,
      pitch: 50,
      attributionControl: false,
      maxPitch: 70,
    });
    // Mentions repliées en « ⓘ » (un appui les déplie) : ouvertes, elles masquent le bas de l'écran.
    frame.map.addControl(new maplibregl.AttributionControl({ compact: true }), 'top-left');
    frame.map.once('load', () =>
      frame.map
        .getContainer()
        .querySelector('.maplibregl-ctrl-attrib')
        ?.classList.remove('maplibregl-compact-show'),
    );
    frame.marker = new maplibregl.Marker({
      element: vehicleElement(),
      rotationAlignment: 'map',
      pitchAlignment: 'map',
    })
      .setLngLat(route.coords[0])
      .addTo(frame.map);
    // Glisser une carte à l'arrêt déplace l'autre à l'identique (même centre, zoom, cap, inclinaison).
    frame.map.on('move', (e) => {
      if (!e.originalEvent || state.playing) return;
      for (const other of Object.values(frames))
        if (other && other !== frame)
          other.map.jumpTo({
            center: frame.map.getCenter(),
            zoom: frame.map.getZoom(),
            bearing: frame.map.getBearing(),
            pitch: frame.map.getPitch(),
          });
    });
    return frame;
  }
  function refreshFrame(frame) {
    const id = state[frame.side],
      p = params(id);
    frame.node.querySelector('.frame-title').textContent =
      (p.name || id) + (state.work.has(id) ? ' · modifié' : '');
    frame.node.classList.toggle('editing', state.edit === frame.side);
    const [w, h] = state.device.split('x').map(Number);
    Object.assign(frame.device.style, { width: w + 16 + 'px', height: h + 16 + 'px' });
    frame.device.dataset.screen = state.screen;
    frame.device.classList.toggle('sun', state.ambiance === 'sun');
    for (const [k, v] of Object.entries(HCTokensFromParams(p, mode()))) frame.device.style.setProperty(k, v);
    const key = JSON.stringify([p, mode()]);
    if (key !== frame.styleKey) {
      frame.styleKey = key;
      frame.map.setStyle(buildStyle(p), { diff: true });
    }
    frame.map.resize();
    frame.node.hidden = state.layout === 'single' && frame.side !== state.single;
    frame.marker.getElement().style.display = state.screen === 'nav' ? '' : 'none';
    const vehicle = vehicleHtml(p);
    if (frame.vehicle !== vehicle) frame.marker.getElement().innerHTML = frame.vehicle = vehicle;
    // Pastille et disque restent face à l'écran (sinon la vue 3D les écrase en ovale) ; la flèche est
    // posée sur la route. Le chevron tourne toujours avec la carte.
    frame.marker.setPitchAlignment?.(
      ['pastille', 'pastille3d', 'halo'].includes(p.ui?.vehicle?.shape) ? 'viewport' : 'map',
    );
    // Tracé visible seulement en guidage et au choix d'itinéraire.
    const routeVisible = state.screen === 'nav' || state.screen === 'choice' ? 'visible' : 'none';
    const showRoute = () => {
      for (const l of ['lab-route-glow', 'lab-route-casing', 'lab-route'])
        if (frame.map.getLayer(l)) frame.map.setLayoutProperty(l, 'visibility', routeVisible);
    };
    if (frame.map.isStyleLoaded()) showRoute();
    else frame.map.once('idle', showRoute);
  }
  function refreshAll() {
    for (const f of Object.values(frames)) if (f) refreshFrame(f);
    placeCamera(true);
    updateNavUi(true);
  }

  /* ---------------- caméra et guidage ---------------- */
  let smoothBearing = null,
    smoothZoom = null,
    lastStreetQuery = 0;
  function cameraParams() {
    // Mêmes conditions pour les deux cadres : la caméra de la variante de gauche.
    return {
      pitch: 50,
      zoomCity: 16.8,
      zoomRoad: 15.4,
      zoomMotorway: 14.2,
      ...(params(state.left).camera || {}),
    };
  }
  function placeCamera(instant) {
    if (!route) return;
    if (state.screen !== 'nav') {
      for (const f of Object.values(frames)) {
        if (!f) continue;
        if (state.screen === 'choice') {
          const b = new maplibregl.LngLatBounds();
          route.coords.forEach((c) => b.extend(c));
          f.map.fitBounds(b, {
            padding: { top: 80, bottom: 380, left: 30, right: 30 },
            pitch: 0,
            bearing: 0,
            duration: 0,
          });
        } else f.map.jumpTo({ center: route.coords[0], zoom: 13.5, pitch: 0, bearing: 0 });
      }
      return;
    }
    const s = at(state.t),
      cam = cameraParams(),
      ahead = pointAt(s.progress + 40),
      target = bearing(s.pos, ahead),
      zoom = s.speed < 55 ? cam.zoomCity : s.speed < 95 ? cam.zoomRoad : cam.zoomMotorway;
    if (smoothBearing === null || instant) smoothBearing = target;
    else smoothBearing += (((target - smoothBearing + 540) % 360) - 180) * 0.12;
    smoothZoom = smoothZoom === null || instant ? zoom : smoothZoom + (zoom - smoothZoom) * 0.03;
    for (const f of Object.values(frames)) {
      if (!f) continue;
      const h = f.map.getContainer().clientHeight;
      f.map.jumpTo({
        center: s.pos,
        bearing: smoothBearing,
        pitch: cam.pitch,
        zoom: smoothZoom,
        padding: { top: h * 0.42, bottom: 0, left: 0, right: 0 },
      });
      f.marker.setLngLat(s.pos).setRotation(smoothBearing);
    }
  }
  const turnIcon = (cmd) => {
    const left = [2, 3, 4, 8, 17].includes(cmd),
      right = [5, 6, 7, 9, 18].includes(cmd),
      round = [13, 14].includes(cmd),
      path = round
        ? 'M12 21v-6a3 3 0 1 1 3-3h4M16 9l3 3-3 3'
        : left
          ? 'M17 21V11a3 3 0 0 0-3-3H7M10 4 6 8l4 4'
          : right
            ? 'M7 21V11a3 3 0 0 1 3-3h7M14 4l4 4-4 4'
            : 'M12 21V4M7 9l5-5 5 5';
    return `<svg viewBox="0 0 24 24"><path d="${path}" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
  };
  const fmtDistance = (m) =>
    m >= 1000
      ? (m / 1000).toFixed(m >= 10000 ? 0 : 1).replace('.', ',') + ' km'
      : Math.max(10, Math.round(m / 10) * 10) + ' m';
  const fmtDuration = (s) => {
    const m = Math.round(s / 60);
    return m >= 60 ? Math.floor(m / 60) + ' h ' + String(m % 60).padStart(2, '0') : m + ' min';
  };
  // Nom de la rue sous le véhicule : ligne nommée la plus proche dans les tuiles chargées.
  function streetName(f, pos) {
    let best = null,
      bestD = 40;
    for (const feat of f.map.querySourceFeatures('openmaptiles', { sourceLayer: 'transportation_name' })) {
      const name = feat.properties.name || feat.properties.ref;
      if (!name) continue;
      const g = feat.geometry,
        lines = g.type === 'LineString' ? [g.coordinates] : g.type === 'MultiLineString' ? g.coordinates : [];
      for (const line of lines)
        for (const c of line) {
          const d = metres(pos, c);
          if (d < bestD) (bestD = d), (best = name);
        }
    }
    return best;
  }
  function updateNavUi(force) {
    if (!route) return;
    const s = at(state.t),
      tag = route.tags[s.index] || {},
      next = route.hints.find((h) => route.cum[h.index] > s.progress + 5),
      then = next && route.hints[route.hints.indexOf(next) + 1],
      remaining = route.duration - state.t,
      eta = new Date(Date.now() + remaining * 1000);
    const now = performance.now(),
      queryStreet = force || now - lastStreetQuery > 1000;
    if (queryStreet) lastStreetQuery = now;
    for (const f of Object.values(frames)) {
      if (!f) continue;
      const q = (sel) => f.node.querySelector(sel);
      // Le nom de la route d'abord : le bandeau s'en sert (« Continue sur A 64 »).
      if (queryStreet) q('.street').textContent = f.street = streetName(f, s.pos) || '';
      // Manœuvre lointaine (> 2 km, ex. 183 km sur l'A64) : on annonce de suivre la route, la manœuvre
      // vient en second ; sinon la manœuvre elle-même.
      const away = next ? route.cum[next.index] - s.progress : 0,
        far = away > 2000,
        road = f.street || '';
      q('.turn').innerHTML = turnIcon(far ? 1 : next?.command);
      q('.distance').textContent = next ? fmtDistance(away) : 'Arrivée';
      q('.instruction').textContent = !next
        ? 'Tu es à destination'
        : far
          ? road
            ? 'Continue sur ' + road
            : 'Continue sur cette route'
          : WORDS[next.command] || 'Continue';
      const after = far ? next : then;
      q('.then').textContent = after
        ? (far ? 'Ensuite : ' : 'Puis ') + (WORDS[after.command] || 'continue').toLowerCase()
        : '';
      q('.limit').textContent = tag.maxspeed || '';
      q('.current b').textContent = Math.round(s.speed);
      q('.speed').classList.toggle('over', !!tag.maxspeed && s.speed > tag.maxspeed + 5);
      q('.eta').textContent = eta.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
      q('.meta').textContent = fmtDuration(remaining) + ' · ' + fmtDistance(route.total - s.progress);
      q('.gain').textContent = '−23 €';
    }
    $('readout').textContent =
      `km ${(s.progress / 1000).toFixed(1).replace('.', ',')} / ${Math.round(route.total / 1000)} · ` +
      `${Math.round(s.speed)} km/h · ${tag.highway || '—'}${tag.maxspeed ? ' · limite ' + tag.maxspeed : ''}`;
    $('progress').value = Math.round((state.t / route.duration) * 1000);
  }
  let lastFrame = 0;
  function loop(now) {
    const dt = lastFrame ? Math.min(0.1, (now - lastFrame) / 1000) : 0;
    lastFrame = now;
    if (state.playing && state.screen === 'nav') {
      state.t = Math.min(route.duration, state.t + dt * state.rate);
      placeCamera(false);
      updateNavUi(false);
      if (state.t >= route.duration) setPlaying(false);
    }
    requestAnimationFrame(loop);
  }
  function setPlaying(on) {
    state.playing = on;
    $('play').textContent = on ? '⏸ Pause' : '▶ Rouler';
  }

  /* ---------------- panneau de réglages ---------------- */
  const editId = () => state[state.edit];
  function workCopy() {
    const id = editId();
    if (!state.work.has(id)) state.work.set(id, clone(state.variants.get(id)));
    return state.work.get(id);
  }
  let pending = null;
  function changed() {
    clearTimeout(pending);
    pending = setTimeout(() => {
      refreshAll();
      $('status').textContent = 'Réglages non enregistrés.';
    }, 120);
  }
  function section(title) {
    const h = document.createElement('h3');
    h.textContent = title;
    $('controls').append(h);
  }
  function colorInput(value, onInput) {
    const hex = /^#[0-9a-f]{6}$/i.test(value || '');
    const input = document.createElement('input');
    input.type = hex ? 'color' : 'text';
    input.value = value || '';
    if (!hex) input.size = 16;
    input.oninput = () => onInput(input.value);
    return input;
  }
  function addColor(label, get, set) {
    const row = document.createElement('div');
    row.className = 'ctl';
    row.innerHTML = `<span>${label}</span>`;
    row.append(colorInput(get(), (v) => (set(v), changed())));
    $('controls').append(row);
  }
  function addPair(label, get, set) {
    const row = document.createElement('div');
    row.className = 'ctl';
    row.innerHTML = `<span>${label}</span>`;
    const pair = document.createElement('div');
    pair.className = 'pair';
    const [a, b] = get();
    pair.append(
      colorInput(a, (v) => (set(0, v), changed())),
      colorInput(b, (v) => (set(1, v), changed())),
    );
    row.append(pair);
    $('controls').append(row);
  }
  function addRange(label, min, max, step, get, set) {
    const row = document.createElement('div');
    row.className = 'ctl';
    const v = get();
    row.innerHTML = `<span>${label}</span><span class="val"></span><input type="range" min="${min}" max="${max}" step="${step}">`;
    const input = row.querySelector('input'),
      out = row.querySelector('.val');
    input.value = v ?? min;
    out.textContent = v ?? 'base';
    input.oninput = () => {
      const n = Number(input.value);
      out.textContent = n;
      set(n);
      changed();
    };
    $('controls').append(row);
  }
  function addSelect(label, options, get, set) {
    const row = document.createElement('div');
    row.className = 'ctl';
    row.innerHTML = `<span>${label}</span>`;
    const sel = document.createElement('select');
    for (const o of options) sel.add(new Option(o, o));
    sel.value = get();
    sel.onchange = () => (set(sel.value), changed());
    row.append(sel);
    $('controls').append(row);
  }
  function addCheck(label, get, set) {
    const row = document.createElement('label');
    row.className = 'ctl';
    row.innerHTML = `<span>${label}</span><input type="checkbox">`;
    const box = row.querySelector('input');
    box.checked = get();
    box.onchange = () => (set(box.checked), changed());
    $('controls').append(row);
  }
  function buildControls() {
    $('controls').textContent = '';
    const p = params(editId()),
      m = mode(),
      w = () => workCopy();
    $('editName').textContent =
      'Réglages de : ' + (p.name || editId()) + (m === 'night' ? ' · nuit' : ' · jour');
    $('editDescription').textContent = p.description || '';
    const map = p.map,
      pal = map[m] || map.day;
    section('Carte · fonds (' + (m === 'night' ? 'nuit' : 'jour') + ')');
    for (const [k, label] of [
      ['ground', 'Sol'],
      ['water', 'Eau'],
      ['park', 'Parcs, bois'],
      ['building', 'Bâtiments'],
      ['label', 'Libellés'],
      ['halo', 'Halo des libellés'],
    ])
      addColor(
        label,
        () => pal[k],
        (v) => (w().map[m][k] = v),
      );
    section('Carte · routes (chaussée, liseré)');
    for (const [k, label] of [
      ['toll', 'Autoroute à péage'],
      ['freeway', 'Autoroute, voie rapide'],
      ['primary', 'Nationale'],
      ['secondary', 'Départementale'],
      ['trunk', 'Voie rapide (sinon = autoroute)'],
      ['ramp', 'Bretelle (sinon = classe)'],
      ['tertiary', 'Petite départementale'],
      ['street', 'Rue'],
      ['service', 'Desserte'],
    ])
      addPair(
        label,
        // Voie rapide et bretelle sont facultatives : à défaut, la couleur de l'autoroute ou de la desserte.
        () => pal[k] || pal[k === 'trunk' ? 'freeway' : 'service'],
        (i, v) => {
          const target = w().map[m];
          target[k] ||= [...(target[k === 'trunk' ? 'freeway' : 'service'] || ['#888888', '#666666'])];
          target[k][i] = v;
        },
      );
    section('Carte · largeurs et libellés');
    for (const [k, label] of [
      ['motorway', 'Autoroutes ×'],
      ['primary', 'Nationales ×'],
      ['secondary', 'Départementales ×'],
      ['street', 'Rues ×'],
      ['service', 'Dessertes ×'],
    ])
      addRange(
        label,
        0.5,
        2.5,
        0.05,
        () => map.width?.[k] ?? 1,
        (v) => ((w().map.width ||= {})[k] = v),
      );
    addRange(
      'Liseré (px ajoutés)',
      0,
      6,
      0.1,
      () => map.casing,
      (v) => (w().map.casing = v),
    );
    addRange(
      'Taille des libellés ×',
      0.8,
      1.8,
      0.05,
      () => map.labelScale,
      (v) => (w().map.labelScale = v),
    );
    addRange(
      'Opacité des bâtiments',
      0,
      1,
      0.05,
      () => map.buildingOpacity,
      (v) => (w().map.buildingOpacity = v),
    );
    addCheck(
      'Points d’intérêt',
      () => map.pois !== false,
      (v) => (w().map.pois = v),
    );
    section('Tracé');
    addColor(
      'Couleur',
      () => p.route[m]?.color || p.route.day.color,
      (v) => ((w().route[m] ||= {}).color = v),
    );
    addColor(
      'Liseré',
      () => p.route[m]?.casing || p.route.day.casing,
      (v) => ((w().route[m] ||= {}).casing = v),
    );
    addRange(
      'Épaisseur',
      4,
      18,
      0.5,
      () => p.route.width,
      (v) => (w().route.width = v),
    );
    addRange(
      'Épaisseur du liseré',
      0,
      6,
      0.5,
      () => p.route.casingWidth,
      (v) => (w().route.casingWidth = v),
    );
    section('Caméra de guidage' + (state.edit === 'right' ? ' (la caméra commune est celle de gauche)' : ''));
    addRange(
      'Inclinaison',
      0,
      70,
      1,
      () => p.camera.pitch,
      (v) => (w().camera.pitch = v),
    );
    addRange(
      'Zoom en ville',
      13,
      18.5,
      0.1,
      () => p.camera.zoomCity,
      (v) => (w().camera.zoomCity = v),
    );
    addRange(
      'Zoom sur route',
      12,
      17.5,
      0.1,
      () => p.camera.zoomRoad,
      (v) => (w().camera.zoomRoad = v),
    );
    addRange(
      'Zoom sur autoroute',
      11,
      17,
      0.1,
      () => p.camera.zoomMotorway,
      (v) => (w().camera.zoomMotorway = v),
    );
    section('Interface · couleurs (' + (m === 'night' ? 'nuit' : 'jour') + ')');
    const ui = p.ui,
      uiColor = (k) => (m === 'night' && ui.night?.[k]) || ui.day[k];
    for (const [k, label] of [
      ['bannerBg', 'Bandeau · fond'],
      ['bannerFg', 'Bandeau · texte'],
      ['bannerSub', 'Bandeau · texte secondaire'],
      ['bannerBg2', 'Bandeau · haut du dégradé'],
      ['bannerEdge', 'Bandeau · liseré lumineux'],
      ['surface', 'Surface'],
      ['surface2', 'Surface secondaire'],
      ['text', 'Texte'],
      ['text2', 'Texte secondaire'],
      ['line', 'Lignes'],
      ['accent', 'Action'],
      ['accentDeep', 'Action · relief'],
      ['accentFg', 'Action · texte'],
      ['eco', 'Économie · fond'],
      ['ecoInk', 'Économie · texte'],
      ['toll', 'Péage'],
      ['danger', 'Danger'],
    ])
      addColor(
        label,
        () => uiColor(k),
        (v) => ((w().ui[m] ||= {})[k] = v),
      );
    section('Interface · formes et texte');
    addSelect(
      'Police',
      ['Jakarta', 'Barlow', 'Inter', 'system-ui'],
      () => ui.font,
      (v) => (w().ui.font = v),
    );
    addRange(
      'Taille du texte ×',
      0.85,
      1.4,
      0.05,
      () => ui.textScale,
      (v) => (w().ui.textScale = v),
    );
    addRange(
      'Arrondi',
      0,
      28,
      1,
      () => ui.radius,
      (v) => (w().ui.radius = v),
    );
    addRange(
      'Arrondi des panneaux',
      0,
      36,
      1,
      () => ui.radiusLarge,
      (v) => (w().ui.radiusLarge = v),
    );
    addRange(
      'Flou du bandeau',
      0,
      30,
      1,
      () => ui.bannerBlur,
      (v) => (w().ui.bannerBlur = v),
    );
    addSelect(
      'Relief du bouton',
      ['0 4px 0', '0 2px 0', '0 0 0'],
      () => ui.lift,
      (v) => (w().ui.lift = v),
    );
    addSelect(
      'Ombre',
      ['0 2px 8px rgba(11,15,23,0.08)', '0 8px 28px rgba(0,0,0,0.14)', '0 2px 0 rgba(11,15,23,0.9)', 'none'],
      () => ui.shadow,
      (v) => (w().ui.shadow = v),
    );
    loadHistory();
  }

  /* ---------------- variantes : liste, enregistrement, historique ---------------- */
  async function loadVariants() {
    const list = await (await fetch('api/variants')).json();
    state.variants.clear();
    for (const v of list) state.variants.set(v.id, v.params);
    for (const side of ['left', 'right']) {
      const sel = $(side === 'left' ? 'variantLeft' : 'variantRight');
      sel.textContent = '';
      for (const v of list) sel.add(new Option(v.name, v.id));
      if (!state.variants.has(state[side])) state[side] = list[0]?.id;
      sel.value = state[side];
    }
  }
  async function save(id) {
    const body = JSON.stringify(workCopy(), null, 2);
    const res = await fetch('api/variants/' + id, { method: 'PUT', body });
    const out = await res.json();
    if (!res.ok) throw Error(out.error);
  }
  async function loadHistory() {
    const sel = $('history');
    sel.textContent = '';
    sel.add(new Option('—', ''));
    const list = await (await fetch('api/variants/' + editId() + '/history')).json();
    for (const h of list) {
      const o = new Option(h.at.replace('T', ' ').slice(0, 19), h.file);
      o.params = h.params;
      sel.add(o);
    }
  }
  function setEdit(side) {
    state.edit = side;
    for (const b of $('editSide').querySelectorAll('button'))
      b.setAttribute('aria-pressed', b.dataset.v === side);
    buildControls();
    refreshAll();
  }

  /* ---------------- commandes ---------------- */
  function segmented(id, key, after) {
    for (const b of $(id).querySelectorAll('button'))
      b.onclick = () => {
        state[key] = isNaN(Number(b.dataset.v)) ? b.dataset.v : Number(b.dataset.v);
        for (const o of $(id).querySelectorAll('button')) o.setAttribute('aria-pressed', o === b);
        after?.();
      };
  }
  function wire() {
    segmented('layout', 'layout', () => {
      $('swap').hidden = state.layout !== 'single';
      refreshAll();
    });
    segmented('screen', 'screen', refreshAll);
    segmented('ambiance', 'ambiance', () => (buildControls(), refreshAll()));
    segmented('rate', 'rate');
    segmented('editSide', 'edit', () => setEdit(state.edit));
    $('swap').onclick = () => {
      state.single = state.single === 'left' ? 'right' : 'left';
      refreshAll();
    };
    $('device').onchange = () => ((state.device = $('device').value), refreshAll());
    $('variantLeft').onchange = () => ((state.left = $('variantLeft').value), buildControls(), refreshAll());
    $('variantRight').onchange = () => (
      (state.right = $('variantRight').value), buildControls(), refreshAll()
    );
    $('play').onclick = () => {
      if (state.screen !== 'nav') segmentedClick('screen', 'nav');
      setPlaying(!state.playing);
    };
    for (const b of document.querySelectorAll('[data-place]'))
      b.onclick = () => {
        state.t = route[b.dataset.place] ?? 0;
        if (state.screen !== 'nav') segmentedClick('screen', 'nav');
        placeCamera(true);
        updateNavUi(true);
      };
    $('progress').oninput = () => {
      state.t = (Number($('progress').value) / 1000) * route.duration;
      placeCamera(true);
      updateNavUi(true);
    };
    $('save').onclick = async () => {
      try {
        await save(editId());
        const id = editId();
        state.variants.set(id, state.work.get(id));
        state.work.delete(id);
        $('status').textContent = 'Enregistré dans lab/variants/' + id + '.json (ancienne version gardée).';
        buildControls();
        refreshAll();
      } catch (e) {
        $('status').textContent = 'Échec : ' + e.message;
      }
    };
    $('saveAs').onclick = async () => {
      const id = (prompt('Identifiant du fichier (a-z, 0-9, tirets) :', editId() + '-v2') || '').trim();
      if (!id) return;
      const name = prompt('Nom affiché :', (params(editId()).name || id) + ' (v2)') || id;
      const copy = { ...clone(params(editId())), name };
      state.work.set(id, copy);
      try {
        const res = await fetch('api/variants/' + id, { method: 'PUT', body: JSON.stringify(copy, null, 2) });
        if (!res.ok) throw Error((await res.json()).error);
        state.work.delete(id);
        await loadVariants();
        state[state.edit] = id;
        $(state.edit === 'left' ? 'variantLeft' : 'variantRight').value = id;
        $('status').textContent = 'Nouvelle variante : lab/variants/' + id + '.json';
        buildControls();
        refreshAll();
      } catch (e) {
        state.work.delete(id);
        $('status').textContent = 'Échec : ' + e.message;
      }
    };
    $('revert').onclick = () => {
      state.work.delete(editId());
      $('status').textContent = 'Réglages annulés : version enregistrée.';
      buildControls();
      refreshAll();
    };
    $('history').onchange = () => {
      const o = $('history').selectedOptions[0];
      if (!o?.params) return;
      state.work.set(editId(), clone(o.params));
      $('status').textContent = 'Version du ' + o.text + ' chargée : « Enregistrer » pour la rétablir.';
      buildControls();
      refreshAll();
    };
  }
  function segmentedClick(id, value) {
    $(id).querySelector(`[data-v="${value}"]`).click();
  }

  /* ---------------- démarrage ---------------- */
  (async () => {
    await Promise.all([loadRoute(), loadVariants()]);
    frames.left = createFrame('left');
    frames.right = createFrame('right');
    wire();
    buildControls();
    refreshAll();
    // Attendre le premier dessin des deux cartes avant de placer le nom de rue (tuiles nécessaires).
    await Promise.all(Object.values(frames).map((f) => new Promise((r) => f.map.once('idle', r))));
    updateNavUi(true);
    window.labReady = true;
    requestAnimationFrame(loop);
  })().catch((e) => {
    document.body.insertAdjacentHTML(
      'afterbegin',
      `<p style="color:#b00;padding:8px">Erreur du labo : ${e.message}</p>`,
    );
    throw e;
  });
  /* ---------------- trafic simulé ----------------
   * Les tuiles TomTom demandent la clé de l'app : le labo pose un trafic fictif sur de vraies routes des
   * tuiles (une sur cinq environ, ralenti ou bouchon), avec le type de route TomTom correspondant. Le
   * style suit params.traffic : couleurs, et option « fit » (largeur selon le type de route, décalage
   * des deux sens seulement sur les grands axes) ; sans « fit », l'ancien rendu de l'app (trait fixe).
   */
  const ROAD_TYPE = {
    motorway: 'Motorway',
    trunk: 'Major road',
    primary: 'Major road',
    secondary: 'Secondary road',
    tertiary: 'Connecting road',
    minor: 'Local road',
    service: 'Minor local road',
  };
  function trafficFeatures(f) {
    const out = [],
      seen = new Set();
    for (const feat of f.map.querySourceFeatures('openmaptiles', { sourceLayer: 'transportation' })) {
      const type = ROAD_TYPE[feat.properties.class];
      if (!type || feat.geometry.type !== 'LineString') continue;
      const key = JSON.stringify(feat.geometry.coordinates[0]);
      if (seen.has(key)) continue;
      seen.add(key);
      const h =
        Math.abs(Math.round(feat.geometry.coordinates[0][0] * 1e5 + feat.geometry.coordinates[0][1] * 1e5)) %
        5;
      if (h) continue;
      out.push({
        type: 'Feature',
        properties: {
          road_type: type,
          jam: h === 0 && seen.size % 2 === 0,
          two_way: feat.properties.oneway !== 1,
        },
        geometry: feat.geometry,
      });
    }
    return { type: 'FeatureCollection', features: out };
  }
  function trafficLayers(p) {
    const T = p.traffic || {},
      w = p.route?.width || 12,
      fit = !!T.fit,
      share = [
        'match',
        ['get', 'road_type'],
        'Motorway',
        0.75,
        'Major road',
        0.62,
        ['Secondary road', 'Connecting road'],
        0.5,
        0.3,
      ],
      major = ['match', ['get', 'road_type'], ['Motorway', 'Major road'], 1, 0],
      side = ['case', ['get', 'two_way'], 1, 0],
      // Sans « fit » : rendu de l'app 0.8.76 (même largeur pour toute route, 0,6 × tracé, bord 0,5).
      k = fit ? share : 0.6,
      e = (edge) => (fit ? edge : edge && 0.5),
      curve = (edge) => [
        'interpolate',
        ['exponential', 1.2],
        ['zoom'],
        8,
        ['+', ['*', k, w * 0.12], e(edge) * 0.9],
        12,
        ['+', ['*', k, w * 0.26], e(edge) * 1.2],
        14,
        ['+', ['*', k, w * 0.52], e(edge) * 1.8],
        16,
        ['+', ['*', k, w * 0.88], e(edge) * 2.7],
        17,
        ['+', ['*', k, w], e(edge) * 3],
        20,
        ['+', ['*', k, w * 1.12], e(edge) * 3],
      ],
      offset = fit
        ? [
            'interpolate',
            ['exponential', 1.2],
            ['zoom'],
            12,
            ['*', side, major, share, w * 0.13],
            17,
            ['*', side, major, share, w * 0.5],
          ]
        : [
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
    const color = (a, b) => ['case', ['get', 'jam'], a, b];
    return [
      ['lab-traffic-edge', color(T.jamEdge || '#a5202d', T.slowEdge || '#b16d0c'), curve(0.4)],
      ['lab-traffic', color(T.jam || '#ed424d', T.slow || '#f59e24'), curve(0)],
    ].map(([id, c, width]) => ({
      id,
      type: 'line',
      source: 'lab-traffic',
      layout: { 'line-cap': 'round', 'line-join': 'round' },
      paint: { 'line-color': c, 'line-width': width, 'line-offset': offset },
    }));
  }
  function drawTraffic(frame) {
    const m = frame.map;
    for (const id of ['lab-traffic', 'lab-traffic-edge']) if (m.getLayer(id)) m.removeLayer(id);
    if (!state.traffic) return;
    const data = trafficFeatures(frame);
    if (m.getSource('lab-traffic')) m.getSource('lab-traffic').setData(data);
    else m.addSource('lab-traffic', { type: 'geojson', data });
    const before = m.getLayer('lab-route-glow')
      ? 'lab-route-glow'
      : m.getLayer('lab-route-casing')
        ? 'lab-route-casing'
        : undefined;
    for (const layer of trafficLayers(params(state[frame.side]))) m.addLayer(layer, before);
  }
  $('traffic').onclick = () => {
    state.traffic = !state.traffic;
    $('traffic').setAttribute('aria-pressed', state.traffic);
    for (const f of Object.values(frames)) if (f) drawTraffic(f);
  };
  // Après chaque déplacement et chaque changement de style, reposer le trafic sur les routes visibles.
  setTimeout(() => {
    for (const f of Object.values(frames))
      if (f) {
        f.map.on('moveend', () => state.traffic && drawTraffic(f));
        f.map.on(
          'styledata',
          () => state.traffic && !f.map.getLayer('lab-traffic') && f.map.isStyleLoaded() && drawTraffic(f),
        );
      }
  }, 0);
  window.lab = { state, frames, at, refreshAll, placeCamera, updateNavUi, drawTraffic };
})();
