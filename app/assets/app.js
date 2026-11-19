'use strict';
// Version du cache de planification : un plan enregistré par une autre version est recalculé.
const PLANNER_CACHE_VERSION = '0.8.90';
const $ = (id) => document.getElementById(id),
  N = window.Native;
let profile = { ...HC.defaults },
  routes = [],
  reference = null,
  chosen = 0,
  endpoints = {
    origin: { lat: 43.2951, lon: -0.3708, label: 'Pau · Place Royale' },
    destination: { lat: 43.4929, lon: -1.4748, label: 'Bayonne · Centre' },
  },
  nav = null,
  gps = null,
  pick = null,
  lines = [],
  pending = new Map(),
  nextId = 0,
  toastTimer,
  searchTimer,
  searchSerial = 0,
  calculationSerial = 0,
  example = true;
try {
  let saved = JSON.parse(localStorage.getItem('hc.profile') || '{}');
  profile = { ...profile, ...saved };
  if (saved.modelVersion !== HC.VERSION)
    for (let key of [
      'airDensity',
      'auxPower',
      'urbanStops',
      'lowSpeedLoss',
      'enginePower',
      'driveEfficiency',
      'highLoadLoss',
    ])
      profile[key] = HC.defaults[key];
} catch (_) {}
profile.modelVersion = HC.VERSION;
const colors = ['#218267', '#7569ac', '#4387b0', '#ae8538'];
const map = L.map('map', {
  zoomControl: false,
  attributionControl: true,
  rotate: true,
  bearing: 0,
  touchRotate: false,
  rotateControl: false,
  zoomAnimation: false,
  preferCanvas: true,
}).setView([43.36, -0.85], 9);
const tiles = L.tileLayer('https://tile.openstreetmap.org/{z}/{x}/{y}.png', {
  maxZoom: 19,
  attribution: '© OpenStreetMap',
  crossOrigin: false,
}).addTo(map);
let tileErrors = 0;
tiles.on('tileerror', () => {
  if (++tileErrors === 4) toast('Fond de carte indisponible. Le tracé reste visible ; vérifie Internet.');
});
let markers = L.layerGroup().addTo(map),
  userMarker = null,
  accuracyCircle = null;
const f = (n, d = 1) =>
  !Number.isFinite(n)
    ? '—'
    : Number(n).toLocaleString('fr-FR', { minimumFractionDigits: d, maximumFractionDigits: d });
function mins(s) {
  let m = Math.max(1, Math.round(s / 60));
  return m >= 60 ? Math.floor(m / 60) + ' h ' + String(m % 60).padStart(2, '0') : m + ' min';
}
function meters(m) {
  return m >= 1000 ? f(m / 1000, 1) + ' km' : Math.round(Math.max(0, m) / 10) * 10 + ' m';
}
function escapeText(s) {
  return String(s).replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c],
  );
}
function toast(t) {
  clearTimeout(toastTimer);
  $('toast').textContent = t;
  $('toast').hidden = false;
  toastTimer = setTimeout(() => ($('toast').hidden = true), 6000);
}
function save() {
  try {
    localStorage.setItem('hc.profile', JSON.stringify(profile));
    const payload = {
        routes,
        reference,
        endpoints,
        example,
        plannerVersion: PLANNER_CACHE_VERSION,
        planKey: HC.rules(profile).key,
        modelVersion: HC.VERSION,
        compromiseOptions: compromiseState.options.slice(),
        compromiseRound: compromiseState.round,
      },
      encode = () => JSON.stringify(payload, (key, value) => (key.startsWith('_') ? undefined : value));
    let value = encode();
    while (value.length > (N ? 14000000 : 3500000) && payload.compromiseOptions.length) {
      payload.compromiseOptions.pop();
      value = encode();
    }
    if (N) N.checkpointPlan(value);
    else localStorage.setItem('hc.last', value);
  } catch (_) {
    toast('Espace local insuffisant : le trajet ne sera pas conservé.');
  }
}
function request(kind, payload) {
  if (!N) return webRequest(kind, payload);
  return new Promise((resolve, reject) => {
    let id = String(++nextId);
    const timer = setTimeout(
      () => {
        pending.delete(id);
        reject(Error('Le service met trop de temps à répondre. Réessaie.'));
      },
      kind === 'localInstall' || kind === 'localImport' ? 7200000 : 130000,
    );
    pending.set(id, { resolve, reject, timer });
    N.request(id, kind, JSON.stringify(payload));
  });
}
window.onResponse = (id, ok, result) => {
  let p = pending.get(id);
  if (!p) return;
  clearTimeout(p.timer);
  pending.delete(id);
  ok ? p.resolve(result) : p.reject(Error(result));
};
async function webRequest(kind, p) {
  if (kind !== 'search') throw Error('Le moteur local nécessite l’APK Android.');
  let answered = false;
  for (const base of [
    'https://data.geopf.fr/geocodage/search?limit=6&q=',
    'https://photon.komoot.io/api/?lang=fr&limit=6&q=',
  ]) {
    const controller = new AbortController(),
      timer = setTimeout(() => controller.abort(), 13000);
    try {
      const response = await fetch(base + encodeURIComponent(p.q), { signal: controller.signal });
      if (!response.ok) throw Error('Recherche indisponible');
      const data = await response.json();
      if (!Array.isArray(data.features)) throw Error('Réponse invalide');
      data.features = data.features
        .filter(
          (f) =>
            f?.geometry?.type === 'Point' &&
            f.properties &&
            Array.isArray(f.geometry.coordinates) &&
            f.geometry.coordinates.length >= 2 &&
            Number.isFinite(f.geometry.coordinates[0]) &&
            Number.isFinite(f.geometry.coordinates[1]) &&
            Math.abs(f.geometry.coordinates[0]) <= 180 &&
            Math.abs(f.geometry.coordinates[1]) <= 90,
        )
        .slice(0, 6);
      answered = true;
      if (data.features.length) return data;
    } catch (_) {
    } finally {
      clearTimeout(timer);
    }
  }
  if (answered) return { type: 'FeatureCollection', features: [] };
  throw Error('Recherche indisponible sur les deux services.');
}

const trafficService = window.HCTrafficEngine?.create({
  request,
  map,
  enabled: () => profile.useTraffic !== false,
});
const planner = HCLocalPlanner.create(request, trafficService);
let compromiseState = {
  open: false,
  busy: false,
  searched: false,
  round: 0,
  visible: 3,
  options: [],
  progress: '',
  token: 0,
};
window.onLocalProgress = (text) => {
  $('routeStatus').textContent = text;
  $('dataStatus').textContent = text;
};
function drawMarkers() {
  markers.clearLayers();
  if (document.body.classList.contains('home')) {
    // Accueil : Maison et Travail épinglés dans leur couleur (mêmes que leurs cartes).
    for (const [key, icon, label] of [
      ['home', 'home', 'Maison'],
      ['work', 'work', 'Travail'],
    ]) {
      const p = typeof places !== 'undefined' && places?.[key];
      if (!p || !Number.isFinite(p.lat) || !Number.isFinite(p.lon)) continue;
      markers.addLayer(
        L.marker([p.lat, p.lon], {
          icon: L.divIcon({
            className: 'place-pin place-pin-' + key,
            html: '<span>' + HCI(icon) + '</span><em>' + label + '</em>',
            iconSize: [80, 64],
            iconAnchor: [40, 44],
          }),
        }),
      );
    }
    return;
  }
  for (let [field, p] of Object.entries(endpoints))
    if (p && (!nav || field === 'destination'))
      markers.addLayer(
        L.marker([p.lat, p.lon], {
          icon: L.divIcon({
            className: 'point-marker ' + (field === 'destination' ? 'destination-marker' : ''),
            html: field === 'origin' ? 'A' : 'B',
            iconSize: [30, 30],
            iconAnchor: [15, 15],
          }),
        }),
      );
}
function fitRoutes() {
  map.setBearing(0);
  if (!routes.length) {
    map.setView(gps ? [gps.lat, gps.lon] : [43.2951, -0.3708], gps ? 14 : 12);
    return;
  }
  let pts = routes.flatMap((r) => r.coordinates);
  map.fitBounds(L.latLngBounds(pts), {
    paddingTopLeft:
      innerWidth >= 720
        ? [440, 100]
        : [
            30,
            document.body.classList.contains('home')
              ? 80
              : $('searchPanel').getBoundingClientRect().bottom + 12,
          ],
    paddingBottomRight:
      innerWidth >= 720
        ? [40, 40]
        : [
            40,
            (document.body.classList.contains('home')
              ? $('homePanel')
              : $('routePanel')
            ).getBoundingClientRect().height + 20,
          ],
    maxZoom: 15,
  });
}
function render() {
  routes = HC.comparisonRoutes(routes, reference, profile);
  routes.forEach((r) => (r.energy = HC.consumption(r, profile)));
  const complete = routes.length > 0 && routes.every((r) => r.energy.complete);
  const extreme = HC.rules(profile).extreme;
  routes.sort(
    routes.every((r) => r.selectionVersion === HC.VERSION && r.selectionRole)
      ? (a, b) =>
          ({ economy: 0, compromise: 1, variant: 2, fast: 3 })[a.selectionRole] -
          { economy: 0, compromise: 1, variant: 2, fast: 3 }[b.selectionRole]
      : complete
        ? (a, b) => a.energy.liters - b.energy.liters
        : (a, b) => a.seconds - b.seconds,
  );
  routes = routes.slice(0, 3);
  chosen = nav ? Math.max(0, routes.indexOf(nav.route)) : Math.min(chosen, Math.max(0, routes.length - 1));
  updateModeUI();
  $('routeHint').textContent =
    (HC.rules(profile).noHighways
      ? 'Sans autoroute' + (HC.rules(profile).noTolls ? ' · sans péage' : '')
      : profile.name + (profile.useTraffic === false ? ' · sans trafic' : ' · trafic partiel estimé')) +
    (profile.forceMainAxes ? ' · gros axes prioritaires' : '');
  $('routeCount').textContent = routes.length + ' trajet' + (routes.length > 1 ? 's' : '');
  routeWarnings = [
    example && 'démonstration locale',
    !complete && 'données incomplètes · classement suspendu',
    routes.some((r) => r.provider?.includes('secours')) && 'recherche de secours',
    routes.length === 1 && 'une seule route distincte disponible',
    routes.every((r) => r.isBaseline) && 'référence seule, recherche éco incomplète',
  ].filter(Boolean);
  $('routeStatus').textContent =
    (example ? 'Démonstration locale · ' : '') +
    (complete
      ? extreme
        ? 'Extremiling · énergie, relief et fluidité'
        : 'Éco-routage · énergie, relief et fluidité'
      : 'Données incomplètes · classement suspendu') +
    ' · estimation provisoire · moteur local' +
    (routes.some((r) => r.provider?.includes('secours')) ? ' · recherche de secours' : '') +
    (routes.length === 1 ? ' · une seule route distincte disponible' : '') +
    (routes.every((r) => r.isBaseline) ? ' · référence seule, recherche éco incomplète' : '');
  $('routeCards').replaceChildren();
  renderReference();
  let fastest = routes.reduce((a, b) => (a.seconds < b.seconds ? a : b), routes[0]);
  routes.forEach((r, i) => {
    let tag =
      r.selectionVersion === HC.VERSION
        ? r.label
        : r.isBaseline
          ? 'Le plus rapide'
          : r.mode === 'extreme'
            ? 'Extremiling'
            : 'Éco';
    r.tag = tag;
    if (!complete) {
      r.color = '#87938c';
      r.rank = 'pending';
    }
    let b = document.createElement('button');
    const role = routeRole(r);
    b.className = 'route-card role-' + role + ' rank-' + r.rank + (i === chosen ? ' active' : '');
    b.setAttribute('aria-pressed', String(i === chosen));
    let gain = HC.savings(r, reference, profile),
      cost = HC.costBreakdown(r, profile),
      amount = gain.available ? (gain.euros < -0.005 ? '−' : '+') + f(Math.abs(gain.euros), 2) : '—',
      gainLabel = r.isBaseline
        ? 'référence'
        : !gain.available
          ? cost.complete
            ? gain.baseline && !gain.baseline.complete
              ? 'réf. rapide à confirmer'
              : 'gain à confirmer'
            : 'péages à confirmer'
          : gain.euros < -0.005
            ? 'surcoût total estimé'
            : r.selectionRole === 'variant'
              ? 'écart estimé · variante'
              : 'gain total estimé';
    const freeKm = window.HCTollReport?.summary(r).freeMotorwayKm || 0;
    const mixLine =
      (r.routingMix
        ? r.routingMix.motorwayKm > 10 && r.routingMix.mainRoadKm > 10
          ? 'Autoroute + grands axes'
          : r.routingMix.motorwayKm > 10
            ? 'Autoroute dominante'
            : 'Grands axes dominants'
        : '') + (freeKm >= 1 ? ' · ' + f(freeKm, 0) + ' km d’autoroute sans péage cartographié' : '');
    const extremeLine = r.extremiling
      ? r.extremiling.fallback
        ? 'Solution Éco conservée · aucun gain supplémentaire vérifié'
        : r.extremiling.comparisonComplete
          ? 'Plus sobre qu’Éco · −' + f(r.extremiling.extraSavingEuros, 2) + ' € estimés'
          : 'Comparaison Éco à confirmer'
      : '';
    const costLine = cost.complete
      ? 'Total ' + f(cost.totalEuros, 2) + ' € · péages ' + f(cost.tollEuros, 2) + ' €'
      : 'Carburant ' + f(cost.fuelEuros, 2) + ' € · péages à confirmer';
    b.innerHTML =
      '<span class="route-symbol">' +
      HCI(role === 'fast' ? 'speed' : role === 'comp' ? 'balance' : role === 'eco' ? 'leaf' : 'route') +
      '</span><span class="route-summary"><span class="route-tag">' +
      escapeText(tag) +
      '</span><span class="route-info">' +
      mins(r.seconds) +
      ' · ' +
      f(r.km, 0) +
      ' km' +
      (r.selectionReasons?.includes('no_worthwhile_compromise_same_as_fastest')
        ? ' · identique au rapide'
        : r.sharedGeometry
          ? ' · parcours commun'
          : '') +
      '</span>' +
      (mixLine ? '<span class="route-mix-line">' + escapeText(mixLine) + '</span>' : '') +
      '<span class="route-cost-line">' +
      escapeText(costLine) +
      '</span>' +
      (extremeLine ? '<span class="route-mix-line">' + escapeText(extremeLine) + '</span>' : '') +
      (r.traffic
        ? '<span class="route-traffic-line">' +
          escapeText(
            r.traffic.observedKm > 0
              ? 'Trafic partiel · +' +
                  Math.round(r.traffic.delaySeconds / 60) +
                  ' min · +' +
                  f(r.traffic.extraLiters, 2) +
                  ' L'
              : 'Trafic non mesuré sur ce parcours',
          ) +
          '</span>'
        : '') +
      '</span><span class="route-price"><strong class="route-saving' +
      (gain.available && gain.euros < -0.005 ? ' over-budget' : '') +
      '">' +
      amount +
      (gain.available ? ' <small>€</small>' : '') +
      '</strong><span class="saving-label">' +
      gainLabel +
      '</span></span><span class="route-check" aria-hidden="true">' +
      (i === chosen ? HCI('check') : '') +
      '</span>';
    if (r.selectionRole === 'compromise') {
      b.setAttribute('aria-expanded', String(compromiseState.open));
      b.setAttribute('aria-controls', 'compromiseChoices');
      b.querySelector('.route-summary').insertAdjacentHTML(
        'beforeend',
        '<span class="compromise-expand">' +
          escapeText(r.compromiseChoice?.label || 'Compromis') +
          ' · autres compromis<span class="compromise-expand-caret" aria-hidden="true">' +
          HCI('chevron') +
          '</span></span>',
      );
      const group = document.createElement('section');
      group.className = 'compromise-group';
      const panel = document.createElement('div');
      panel.id = 'compromiseChoices';
      panel.className = 'compromise-choices';
      b.onclick = () => openCompromises(i);
      group.append(b, panel);
      $('routeCards').append(group);
    } else {
      b.onclick = () => select(i);
      $('routeCards').append(b);
    }
  });
  renderCompromiseExplorer();
  renderCompromiseChoices();
  drawMarkers();
  drawLines();
  detail();
  $('navigate').disabled = !routes.length;
  $('demo').disabled = !routes.length;
}
let dangerMap = null;
function syncDangerMap(progress = null) {
  dangerMap ||= window.HCDangerMap?.create(map);
  dangerMap?.set(
    !document.body.classList.contains('home') && profile.dangerZones !== false && (!nav || !nav.arrived)
      ? nav?.route || routes[chosen] || null
      : null,
    nav ? (progress ?? nav.progress) : null,
  );
}
// Puce du mode en guidage : même couleur que le rôle choisi (Rapide rouge, Compromis jaune, sinon vert).
function syncDriveModeRole() {
  const text = $('navDriveMode').textContent;
  const chip = $('navDriveMode').closest('.nav-eco-chip'),
    role =
      text === 'Rapide' ? 'fast' : text === 'Compromis' ? 'comp' : text === 'Variante' ? 'variant' : 'eco';
  chip.dataset.role = role;
  const icon = chip.querySelector('[data-icon]');
  if (icon) icon.innerHTML = HCI({ fast: 'speed', comp: 'balance', variant: 'route', eco: 'leaf' }[role]);
}
// Rôle d'un itinéraire pour l'interface : Éco vert, Compromis jaune, Rapide rouge ; la variante est neutre.
function routeRole(r) {
  if (!r) return 'variant';
  if (r.isBaseline) return 'fast';
  if (r.selectionRole === 'compromise') return 'comp';
  if (r.selectionRole === 'variant') return 'variant';
  return 'eco';
}
function roleColor(role) {
  const css = getComputedStyle(document.documentElement),
    v = (n, d) => css.getPropertyValue(n).trim() || d;
  return {
    eco: v('--hc-eco', '#16a34a'),
    comp: v('--hc-comp', '#eab308'),
    fast: v('--hc-fast', '#dc2626'),
    variant: v('--hc-text2', '#5f5b74'),
  }[role];
}
function drawLines() {
  syncDangerMap();
  map.setNavigationArrows?.(nav && !nav.arrived ? nav.route : null, nav?.progress || 0);
  map.setRouteTrafficObservations?.(trafficService?.snapshot?.() || []);
  lines.forEach((l) => map.removeLayer(l));
  lines = [];
  if (document.body.classList.contains('home')) return;
  routes.forEach((r, i) => {
    if (nav && i !== chosen) return;
    // Tracé : réglages validés au labo (hc-params.js, route). En guidage : épaisseur, bord et halo de la
    // variante ; à l'aperçu des itinéraires : tracé fin, alternatives grises.
    const R = window.HCParams?.route || {},
      night = document.body.dataset.theme === 'night',
      look = (night && R.night) || R.day || {};
    let l = L.polyline(r.coordinates, {
      // Comparaison : chaque tracé dans la couleur de son rôle. Guidage : tracé validé (hc-params).
      // Guidage : une seule couleur, le bleu validé (hc-params). Essai du 2026-11-19 : à la couleur du
      // mode, le vert et le jaune se confondent avec les routes secondaires et tertiaires du fond, et le
      // rouge avec les bouchons. La couleur du mode est dans la barre du bas.
      color: nav
        ? look.color || (night ? '#3d7bff' : '#0850f8')
        : r.rank === 'pending'
          ? night
            ? '#74859b'
            : '#929eae'
          : roleColor(routeRole(r)),
      weight: i === chosen ? (nav ? R.width || 12 : 7) : 4,
      adaptiveWeight: !!nav,
      haloExtra: nav && R.casingWidth ? (2 * R.casingWidth) / 3 : undefined,
      glow: nav && i === chosen ? R.glow : null,
      routeTraffic: i === chosen,
      haloColor: look.casing || (night ? '#e8eef8' : '#ffffff'),
      opacity: i === chosen ? 1 : nav ? 0.55 : 0.7,
    }).addTo(map);
    l.on('click', () => {
      if (!nav) select(i);
    });
    lines.push(l);
  });
  if (lines[chosen]) lines[chosen].bringToFront();
}
function select(i) {
  chosen = i;
  if (routes[i]?.selectionRole !== 'compromise') {
    compromiseState.open = false;
    renderCompromiseChoices();
  }
  [...$('routeCards').querySelectorAll('.route-card')].forEach((b, j) => {
    b.classList.toggle('active', i === j);
    b.setAttribute('aria-pressed', String(i === j));
    let check = b.querySelector?.('.route-check');
    if (check) check.innerHTML = i === j ? HCI('check') : '';
  });
  drawLines();
  detail();
}
function detail() {
  if (!routes.length) return;
  if (routes[chosen].nativeFuel) {
    let r = routes[chosen];
    $('selectedDetail').textContent =
      '≈ ' +
      f(r.energy.per100) +
      ' L/100 · estimation non validée · ' +
      r.diagnostic.signals +
      ' feux cartographiés' +
      (r.traffic ? ' · trafic : ' + Math.round(r.traffic.coverage * 100) + ' % du parcours mesuré' : '');
    $('elevationButton').disabled = false;
    $('elevationButton').textContent = '↗ D+ affiché ' + Math.round(r.elevation.ascent) + ' m · diagnostic';
    return;
  }
  let r = routes[chosen],
    gain = HC.savings(r, reference, profile),
    t = '≈ ' + f(r.energy.per100) + ' L/100';
  if (gain.available) {
    let extra = Math.round((r.seconds - reference.route.seconds) / 60);
    if (extra > 0) t += ' · +' + extra + ' min vs habituel';
    else if (extra < 0) t += ' · ' + -extra + ' min de moins vs habituel';
  }
  t +=
    ' · relief net ' +
    (r.energy.reliefLiters >= 0 ? '+' : '−') +
    f(Math.abs(r.energy.reliefLiters), 2) +
    ' L';
  t += ' · ' + Math.round(r.energy.estimatedStops) + ' arrêts équivalents estimés';
  $('selectedDetail').textContent = t;
  $('elevationButton').disabled = !r.energy.elevationKnown;
  $('elevationButton').textContent = r.energy.elevationKnown
    ? '↗ D+ ' + Math.round(r.elevation.ascent) + ' m · D− ' + Math.round(r.elevation.descent) + ' m · détail'
    : 'Relief indisponible';
}
$('navTollDetails').onclick = () => {
  $('navOptions').close();
  $('tollDetails').click();
};
$('tollDetails').onclick = () => {
  const r = nav?.route || routes[chosen];
  if (!r) return;
  const q = HCTolls.quote(r, { vehicleClass: Number(profile.tollClass || 1) }),
    report = HCTollReport.summary(r),
    total = $('tollTotal');
  total.textContent = q.complete
    ? 'Péages estimés : ' + f(q.euros, 2) + ' €'
    : 'Péages à confirmer · ' +
      (q.reason || 'Données incomplètes') +
      (q.charges?.length ? ' · paiements ci-dessous partiels' : '');
  $('tollCharges').replaceChildren();
  for (const c of q.charges || []) {
    const row = document.createElement('div');
    row.className = 'toll-charge';
    const text = document.createElement('span');
    text.textContent = c.label || 'Barrière de péage';
    const price = document.createElement('strong');
    price.textContent = f(c.cents / 100, 2) + ' €';
    row.append(text, price);
    if (c.source?.startsWith('https://')) {
      const a = document.createElement('a');
      a.href = c.source;
      a.textContent = 'Source tarifaire';
      a.target = '_blank';
      a.rel = 'noopener';
      row.append(a);
    }
    $('tollCharges').append(row);
  }
  if (!q.charges?.length) {
    const p = document.createElement('p');
    p.textContent = q.complete
      ? 'Aucun paiement de péage identifié sur ce tracé.'
      : 'Aucun total fiable disponible pour ce tracé.';
    $('tollCharges').append(p);
  }
  $('tollSections').replaceChildren();
  for (const sec of report.sections.filter((s) => s.km >= 0.1)) {
    const row = document.createElement('p');
    row.className = 'toll-section';
    row.textContent =
      (sec.road || (sec.roadClass === 'motorway' ? 'Autoroute' : 'Voie rapide')) +
      ' · du km ' +
      f(sec.from / 1000, 1) +
      ' au km ' +
      f(sec.to / 1000, 1) +
      ' · ' +
      (sec.paid ? 'portion payante' : 'sans péage cartographié');
    row.dataset.paid = String(sec.paid);
    $('tollSections').append(row);
  }
  $('tollCoverage').textContent =
    HCTollData.coverage.verifiedPairCount.toLocaleString('fr-FR') +
    ' couples entrée/sortie · ' +
    HCTollData.coverage.supportedPlazas +
    ' / ' +
    HCTollData.stations.length +
    ' emplacements raccordés · données ' +
    HCTollData.checkedAt;
  $('tollDialog').showModal();
};
function renderReference() {
  if (!routes.length) {
    $('referenceNote').hidden = true;
    return;
  }
  $('referenceNote').hidden = false;
  if (!reference?.route) {
    $('referenceNote').textContent = 'Trajet rapide de référence indisponible · économies non calculées';
    return;
  }
  const cost = HC.costBreakdown(reference.route, profile);
  $('referenceNote').textContent = cost.complete
    ? 'Réf. Le plus rapide : ' +
      f(cost.totalEuros, 2) +
      ' € = carburant ' +
      f(cost.fuelEuros, 2) +
      ' € + péages ' +
      f(cost.tollEuros, 2) +
      ' €'
    : 'Réf. Le plus rapide : carburant ' + f(cost.fuelEuros, 2) + ' € · péages à confirmer';
}
async function buildReference(from, to) {
  return planner.reference(from, to, profile);
}
async function calculate() {
  if (nav) return;
  if (locatingOrigin) {
    toast('Attends la position GPS avant de comparer.');
    return;
  }
  calculationError = null;
  pick = null;
  $('mapPick').hidden = true;
  clearTimeout(toastTimer);
  $('toast').hidden = true;
  let serial = ++calculationSerial;
  resetCompromiseChoices();
  if (!endpoints.origin || !endpoints.destination) {
    toast('Sélectionne les deux lieux dans les résultats ou sur la carte.');
    return;
  }
  if (
    HC.distance(
      [endpoints.origin.lat, endpoints.origin.lon],
      [endpoints.destination.lat, endpoints.destination.lon],
    ) < 100
  ) {
    toast('Choisis deux points séparés d’au moins 100 mètres.');
    return;
  }
  let from = { ...endpoints.origin },
    to = { ...endpoints.destination };
  ['origin', 'destination', 'swap', 'locateOrigin', 'settingsButton', 'modeToggle'].forEach(
    (id) => ($(id).disabled = true),
  );
  $('calculate').disabled = true;
  $('calculate').textContent = 'Calcul…';
  document.body.classList.add('calculating');
  $('routeStatus').textContent = 'Recherche des routes économes…';
  $('navigate').disabled = true;
  $('demo').disabled = true;
  $('elevationButton').disabled = true;
  try {
    let result = await planner.plan(
      from,
      to,
      profile,
      (text) => {
        if (serial === calculationSerial && !routes[0]?.partial) $('routeStatus').textContent = text;
      },
      // Rapide est connu en quelques secondes : on l'affiche, et on peut déjà partir avec,
      // pendant que les itinéraires économes sont cherchés. Aucun gain affiché à ce stade.
      (partial) => {
        if (serial !== calculationSerial || nav) return;
        routes = partial.routes;
        reference = partial.reference;
        resetCompromiseChoices();
        chosen = 0;
        example = false;
        render();
        $('routeStatus').textContent = 'Le plus rapide est prêt · recherche des itinéraires économes…';
        $('navigate').disabled = false;
        window.onPartialRoutes?.();
      },
    );
    if (serial !== calculationSerial) return;
    // Guidage lancé sur l'affichage partiel : on garde ce trajet, le résultat final est ignoré.
    if (nav) return;
    routes = result.routes;
    reference = result.reference;
    resetCompromiseChoices(result.compromiseOptions || []);
    chosen = 0;
    example = false;
    render();
    save();
    fitRoutes();
    if (result.errors.length)
      toast(
        'Certaines variantes ont été écartées. ' +
          routes.length +
          ' corridor' +
          (routes.length > 1 ? 's' : '') +
          ' conforme' +
          (routes.length > 1 ? 's' : '') +
          ' proposé' +
          (routes.length > 1 ? 's' : '') +
          '.',
      );
  } catch (e) {
    if (serial !== calculationSerial || e.cancelled) return;
    calculationError = e.message;
    toast(e.message);
    if (routes.length) render();
    $('routeStatus').textContent = (routes.length ? 'Le trajet précédent reste affiché. ' : '') + e.message;
    if (!routes.length) {
      $('routeCount').textContent = '0 trajet';
      $('selectedDetail').textContent = '';
      $('elevationButton').textContent = 'Profil indisponible';
      $('elevationButton').disabled = true;
    }
    $('navigate').disabled = !routes.length;
  } finally {
    document.body.classList.remove('calculating');
    ['origin', 'destination', 'swap', 'locateOrigin', 'settingsButton', 'modeToggle'].forEach(
      (id) => ($(id).disabled = false),
    );
    $('calculate').disabled = false;
    $('calculate').innerHTML = 'Comparer <span>' + HCI('arrow') + '</span>';
    $('demo').disabled = !routes.length;
  }
}
function invalidateRoutes() {
  ++calculationSerial;
  planner.cancel();
  resetCompromiseChoices();
  try {
    localStorage.removeItem('hc.last');
  } catch (_) {}
  reference = null;
  $('referenceNote').hidden = true;
  if (!routes.length) return;
  routes = [];
  chosen = 0;
  lines.forEach((l) => map.removeLayer(l));
  lines = [];
  $('routeCards').replaceChildren();
  $('selectedDetail').textContent = '';
  $('routeCount').textContent = '—';
  $('navigate').disabled = true;
  $('demo').disabled = true;
  $('elevationButton').disabled = true;
  $('routeStatus').textContent = 'Appuie sur Comparer pour calculer ce trajet.';
}
function closeSearch() {
  ++searchSerial;
  clearTimeout(searchTimer);
  $('results').hidden = true;
}
function searchField(field) {
  invalidateRoutes();
  clearTimeout(searchTimer);
  endpoints[field] = null;
  let serial = ++searchSerial;
  let text = $(field).value.trim();
  $('results').replaceChildren();
  $('results').hidden = false;
  let mapChoice = document.createElement('button');
  mapChoice.className = 'result map-choice';
  mapChoice.innerHTML =
    '<span class="result-icon">' +
    HCI('map2d') +
    '</span><span class="result-copy">Choisir ' +
    (field === 'origin' ? 'le départ' : 'l’arrivée') +
    ' sur la carte</span>';
  mapChoice.onclick = () => {
    closeSearch();
    pick = field;
    $('mapPick').hidden = false;
    $('pickText').textContent =
      'Touche la carte pour choisir ' + (field === 'origin' ? 'le départ' : 'la destination');
  };
  if (field === 'destination' && text.length < 2 && window.renderSearchShortcuts) {
    window.renderSearchShortcuts(mapChoice.onclick);
    return;
  }
  $('results').append(mapChoice);
  if (text.length < 2) return;
  let status = document.createElement('div');
  status.className = 'result search-status';
  status.textContent = 'Recherche…';
  $('results').append(status);
  searchTimer = setTimeout(async () => {
    try {
      let data = await request('search', { q: text });
      if (serial !== searchSerial) return;
      status.remove();
      if (!data.features?.length) {
        let no = document.createElement('div');
        no.className = 'result';
        no.textContent = 'Aucun lieu trouvé. Essaie une ville ou choisis sur la carte.';
        $('results').append(no);
      }
      for (let place of data.features || []) {
        let p = place.properties,
          c = place.geometry.coordinates;
        let label =
          p.label ||
          [p.name || p.street || p.city, p.housenumber, p.city, p.state, p.country]
            .filter((x, i, a) => x && a.indexOf(x) === i)
            .join(', ');
        let b = document.createElement('button');
        b.className = 'result';
        const known = window.searchResultExtras?.({ lat: c[1], lon: c[0] }) || null,
          parts = label.split(/,\s*/),
          head = parts[0],
          start = head.toLowerCase().indexOf(text.toLowerCase());
        const title =
          start >= 0
            ? escapeText(head.slice(0, start)) +
              '<mark>' +
              escapeText(head.slice(start, start + text.length)) +
              '</mark>' +
              escapeText(head.slice(start + text.length))
            : escapeText(head);
        b.innerHTML =
          '<span class="result-icon' +
          (known ? ' known ' + known.color : '') +
          '">' +
          HCI('pin') +
          '</span><span class="result-copy"><b>' +
          title +
          '</b><small>' +
          escapeText(known?.sub || parts.slice(1).join(' · ')) +
          '</small></span><span class="result-tail' +
          (known?.gain ? ' gain' : '') +
          '">' +
          escapeText(known?.gain || known?.km || window.searchDistance?.({ lat: c[1], lon: c[0] }) || '') +
          '</span>';
        if (known) b.dataset.known = '1';
        b.onclick = () => {
          endpoints[field] = { lat: c[1], lon: c[0], label };
          $(field).value = label;
          closeSearch();
          window.updateTripSummary?.();
          drawMarkers();
          map.setView([c[1], c[0]], 13);
        };
        $('results').append(b);
      }
      // Un lieu déjà visité remonte en tête.
      const firstKnown = $('results').querySelector('[data-known]');
      if (firstKnown) $('results').prepend(firstKnown);
      $('results').append(mapChoice);
    } catch (e) {
      if (serial === searchSerial) {
        status.remove();
        let msg = document.createElement('div');
        msg.className = 'result';
        msg.textContent = 'Recherche indisponible : choisis un point sur la carte.';
        $('results').append(msg);
      }
    }
  }, 600);
}
$('origin').oninput = () => searchField('origin');
$('destination').oninput = () => searchField('destination');
$('origin').onfocus = () => {
  if (!$('origin').value) searchField('origin');
};
$('destination').onfocus = () => {
  if (!$('destination').value) searchField('destination');
};
map.on('click', (e) => {
  if (!pick) {
    closeSearch();
    return;
  }
  let field = pick,
    label = f(e.latlng.lat, 5) + ', ' + f(e.latlng.lng, 5);
  invalidateRoutes();
  endpoints[field] = { lat: e.latlng.lat, lon: e.latlng.lng, label };
  $(field).value = label;
  pick = null;
  $('mapPick').hidden = true;
  drawMarkers();
  window.updateTripSummary?.();
});
$('cancelPick').onclick = () => {
  pick = null;
  $('mapPick').hidden = true;
};
$('swap').onclick = () => {
  if (nav) return;
  invalidateRoutes();
  closeSearch();
  [endpoints.origin, endpoints.destination] = [endpoints.destination, endpoints.origin];
  [$('origin').value, $('destination').value] = [$('destination').value, $('origin').value];
  drawMarkers();
};
$('calculate').onclick = () => {
  closeSearch();
  $('origin').blur();
  $('destination').blur();
  calculate();
};
$('fit').onclick = () => {
  if (nav) {
    releaseNavigationCamera();
    map.setBearing(0);
    map.fitBounds(L.latLngBounds(nav.route.coordinates), {
      paddingTopLeft: [30, $('navTop').getBoundingClientRect().bottom + 15],
      paddingBottomRight: [65, $('navBottom').getBoundingClientRect().height + 20],
    });
  } else fitRoutes();
};
function startGps() {
  if (N) N.startGps();
  else if (navigator.geolocation)
    navigator.geolocation.watchPosition(
      (p) =>
        onPosition({
          lat: p.coords.latitude,
          lon: p.coords.longitude,
          accuracy: p.coords.accuracy,
          speed: p.coords.speed == null ? null : p.coords.speed * 3.6,
          bearing: p.coords.heading,
          time: p.timestamp,
        }),
      (e) => onGpsError(e.message),
      { enableHighAccuracy: true, maximumAge: 0, timeout: 20000 },
    );
}
let locatingOrigin = false;
// Dernière erreur de calcul (null si le dernier calcul a abouti) et avertissements du classement affiché.
let calculationError = null,
  routeWarnings = [];
$('locateOrigin').onclick = () => {
  invalidateRoutes();
  locatingOrigin = true;
  toast('Recherche de ta position GPS…');
  startGps();
  if (gps && Date.now() - gps.time < 15000 && gps.accuracy <= 100) {
    endpoints.origin = { lat: gps.lat, lon: gps.lon, label: 'Ma position' };
    $('origin').value = 'Ma position';
    locatingOrigin = false;
    drawMarkers();
  }
};
$('recenter').onclick = () => {
  let pos = nav?.lastPosition || gps;
  if (pos) {
    if (nav) {
      nav.follow = true;
      map.setFreeCamera?.(false);
      $('recenter').dataset.following = 'true';
      nav.heading = null;
      nav.manualZoom = null;
      nav.cameraZoom = null;
      nav.camera = new HCNavCamera();
      followCamera(nav.motion.sample(performance.now()) || pos, null);
    } else centerPosition(pos, 14);
  } else {
    toast('Recherche du signal GPS…');
    startGps();
  }
};
function centerPosition(p, zoom) {
  map.setView([p.lat, p.lon], zoom);
  if (document.body.classList.contains('home')) {
    const h = map.getSize().y,
      top = 90,
      bottom = h - $('homePanel').getBoundingClientRect().height,
      target = top + Math.max(100, bottom - top) * 0.5;
    map.panBy([0, h / 2 - target], { animate: false });
  }
}
function turnSymbol(s) {
  const roundabout = window.HCNavPolicy?.roundabout(s);
  if (roundabout) return roundabout;
  if (window.HCNavPolicy && ![4, 5, 6].includes(s.type))
    return (
      '<svg viewBox="-1 -1 26 26" fill="none" stroke="currentColor" stroke-width="3.2" stroke-linecap="round" stroke-linejoin="round"><path d="' +
      HCNavPolicy.path(s) +
      '"/></svg>'
    );
  const t = s.type;
  let path = 'M12 21V3m-6 6 6-6 6 6';
  if ([12, 13].includes(t)) path = 'M18 21V9a6 6 0 0 0-12 0v5m-4-4 4 4 4-4';
  else if ([9, 10, 11, 18, 20, 23].includes(t)) path = 'M6 21V10a4 4 0 0 1 4-4h10m-5-5 5 5-5 5';
  else if ([14, 15, 16, 19, 21, 24].includes(t)) path = 'M18 21V10a4 4 0 0 0-4-4H4m5-5L4 6l5 5';
  else if ([26, 27].includes(t)) path = 'M12 21v-5a6 6 0 1 1 6-6h4m-4-4 4 4-4 4';
  else if ([4, 5, 6].includes(t)) return HCI('flag');
  return (
    '<svg viewBox="-1 -1 26 26" fill="none" stroke="currentColor" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"><path d="' +
    path +
    '"/></svg>'
  );
}
function updateDangerZone(p = null, match = null) {
  syncDangerMap(match?.progress ?? null);
  const notice = $('dangerNotice');
  if (!notice) return;
  const value =
    nav && !nav.arrived && profile.dangerZones !== false
      ? window.HCDangerZones?.current(nav.route, p, match)
      : null;
  notice.hidden = !value;
  if (value) {
    $('dangerRemaining').textContent = window.HCDangerZones.label(value);
    $('dangerContext').textContent = value.approximate ? 'Localisation approximative' : 'Contrôles possibles';
    notice.dataset.active = String(value.active);
    notice.style.top = $('navTop').getBoundingClientRect().bottom + 9 + 'px';
  }
}
$('dangerEnabled').checked = profile.dangerZones !== false;
$('dangerEnabled').onchange = () => {
  profile.dangerZones = $('dangerEnabled').checked;
  save();
  updateDangerZone();
};
function updateSpeedFeedback(p = null, match = null) {
  const bubble = $('navSpeedBubble'),
    policy = window.HCNavPolicy,
    meta = nav && !nav.arrived && p && match ? HCSpeedLimit.metadataAt?.(nav.route, p, match) : null,
    value = policy
      ? policy.feedback(nav && !nav.arrived ? nav.route : null, p, match, meta)
      : { state: 'neutral', label: '', description: 'Vitesse GPS' };
  if (bubble.dataset.speedState !== value.state) bubble.dataset.speedState = value.state;
  bubble.setAttribute('aria-label', value.description);
  $('speedAdvice').textContent = value.label;
  $('speedAdvice').hidden = !value.label;
}
function updateSpeedLimit(p = null, match = null) {
  if (p && nav) p = { ...p, travelHeading: nav.travelHeading?.heading(p.time) };
  window.updateAppearance?.(p, match);
  updateDangerZone(p, match);
  const value = nav && !nav.arrived ? HCSpeedLimit.at(nav.route, p, match) : null,
    el = $('speedLimit');
  el.hidden = value == null;
  if (value != null) {
    el.textContent = String(value);
    el.setAttribute('aria-label', 'Limitation cartographiée : ' + value + ' kilomètres par heure');
  }
  updateSpeedFeedback(p, match);
}
function updateNavigationRoad() {
  if (!nav) return;
  nav.currentRoad = null;
  const p = nav.lastPosition;
  if (!p || p.accuracy > 50 || Date.now() - p.time > 15000 || !map.currentRoadAt) {
    $('navRoad').hidden = true;
    return;
  }
  const road = map.currentRoadAt([p.lat, p.lon], nav.motion.sample(performance.now())?.heading);
  if (!road) {
    $('navRoad').hidden = true;
    return;
  }
  nav.currentRoad = road;
  $('navRoadRef').textContent = road.ref;
  $('navRoadRef').hidden = !road.ref;
  $('navRoadName').textContent = road.name || 'Sur cette route';
  $('navRoad').hidden = false;
}
// Only the HUD changes on long stretches: maneuver selection, voice and camera keep their real distance.
function updateNavigationInstruction(step, distance, index) {
  if (!nav) return;
  const cruise = distance > (nav.cruiseStep === index ? 4000 : 5000);
  nav.cruiseStep = cruise ? index : null;
  $('turnIcon').innerHTML = turnSymbol(cruise ? { type: 8 } : step);
  const road = nav.currentRoad,
    ref = String(road?.ref || '').trim(),
    name = String(road?.name || '').trim();
  $('navTop').classList.toggle('cruise-instruction', cruise);
  $('turnDistance').textContent = cruise
    ? 'Continue' + (ref ? ' sur ' + ref : name ? ' sur ' + name : '')
    : meters(distance);
  $('instruction').textContent = cruise
    ? 'Pendant ' + meters(distance) + (ref || name ? '.' : ' sur le tracé.')
    : step.instruction || 'Continue sur le tracé.';
}
function playVoice(id, preview = false) {
  if (id && (preview || profile.voice)) return HCGuidanceVoice.play(id, N);
  return false;
}
function speak(t) {
  playVoice(HCGuidanceVoice.status(t));
}
/**
 * Vitesse de la démo à cette distance du départ : la vitesse conseillée par le guidage pour la
 * limitation du tronçon (comme un conducteur qui suit les conseils). Limitation inconnue : vitesse
 * moyenne du trajet, plafonnée comme avant.
 */
function demoSpeed(route, progress) {
  const average = Math.min(route.plan?.extreme ? 65 : 90, (route.km / route.seconds) * 3600),
    row = route.speedLimits?.find((s) => progress >= s.from && progress < s.to);
  if (!(row?.value >= 5 && row.value <= 150) || !window.HCNavPolicy) return average;
  const expressway = !!route.roads?.segments?.find((s) => progress >= s.from && progress < s.to)?.expressway,
    advice = HCNavPolicy.target(
      row.value,
      route,
      Number.isFinite(row.comfortCap) ? row.comfortCap : Infinity,
      expressway,
    );
  return advice > 0 ? Math.min(advice, row.value) : average;
}
function startNavigation(demo) {
  if (!routes.length) return;
  // Départ sur la carte Rapide pendant la recherche des économes : cette recherche ne servira plus,
  // on libère le moteur pour un éventuel recalcul.
  if (document.body.classList.contains('calculating')) planner.cancel();
  compromiseState.token++;
  compromiseState.busy = false;
  compromiseState.open = false;
  window.HCNavPolicy?.apply(routes[chosen]);
  trace = HCRecorder.create(routes[chosen], demo, profile);
  persistTrace();
  closeSearch();
  pick = null;
  $('mapPick').hidden = true;
  nav = {
    route: routes[chosen],
    demo,
    progress: 0,
    last: null,
    step: 0,
    announced: new Set(),
    follow: true,
    headingUp: profile.headingUp,
    heading: null,
    lastPosition: null,
    lastMatch: null,
    offRoute: false,
    arrived: false,
    timer: null,
    lastGps: Date.now(),
  };
  document.body.classList.remove('home');
  document.body.classList.add('navigation');
  nav.motion = new HCNavMotion(nav.route);
  nav.travelHeading = new HCTravelHeading();
  nav.rerouting = new HCReroute();
  nav.rerouteProfile = { ...profile };
  nav.drivingMode = HCReroutePolicy.intent(nav.route);
  nav.destination = { ...endpoints.destination };
  nav.completedKm = 0;
  nav.trafficEstimate = nav.route.traffic || null;
  nav.trafficNoticeDelay = nav.trafficEstimate?.delaySeconds || 0;
  nav.trafficPaused = false;
  nav.cameraZoom = null;
  nav.camera = new HCNavCamera();
  nav.manualZoom = null;
  nav.zooming = false;
  nav.roadMatch = null;
  nav.cameraTime = null;
  drawMarkers();
  if (map.setNavigationMode) map.setNavigationMode(true);
  $('recenter').dataset.following = 'true';
  if (map.setPitch) map.setPitch(55, true);
  startNavAnimation();
  $('navTip').textContent = nav.route.extremiling
    ? 'Allure adaptée à la route ; solution Éco conservée si elle reste plus avantageuse.'
    : nav.route.plan?.extreme
      ? 'Objectif 60–70 km/h sur les routes adaptées, toujours dans la limite locale.'
      : 'Une conduite régulière évite les relances inutiles.';
  $('navTop').hidden = false;
  $('navBottom').hidden = false;
  $('navSpeedBubble').hidden = false;
  updateSpeedLimit();
  $('navRoad').hidden = true;
  $('navDriveMode').textContent = nav.route.isBaseline
    ? 'Rapide'
    : nav.route.extremiling || nav.route.plan?.extreme
      ? 'Extremiling'
      : nav.route.selectionRole === 'variant'
        ? 'Variante'
        : nav.route.mode === 'compromise'
          ? 'Compromis'
          : 'Éco';
  syncDriveModeRole();
  $('turnIcon').innerHTML = turnSymbol({ type: 8 });
  $('navWarning').hidden = true;
  drawLines();
  $('heading').innerHTML = HCI(nav.headingUp ? 'nav' : 'north');
  if (N) N.keepAwake(true);
  // Guidage réel : le service Android garde GPS et voix actifs écran éteint (absent des faux ponts).
  if (N && !demo) N.setNavigating?.(true);
  $('voice').innerHTML = HCI(profile.voice ? 'sound' : 'muted');
  $('navMode').textContent = demo ? 'Démo · position simulée' : 'GPS · en attente';
  $('speed').textContent = '—';
  $('navTop').classList.remove('cruise-instruction');
  $('turnDistance').textContent = '—';
  $('instruction').textContent = 'En attente de ta position…';
  updateMetrics(0);
  map.setView(nav.route.coordinates[0], 16, { animate: false });
  if (demo) {
    speak('Mode démonstration. La position est simulée.');
    let progress = 0;
    nav.timer = setInterval(() => {
      if (!nav) return;
      const speed = demoSpeed(nav.route, progress);
      progress += (speed / 3.6) * 0.9;
      let c = nav.route.cumulative,
        i = c.findIndex((x) => x >= progress);
      if (i < 1) i = c.length - 1;
      let p = HC.pointAt(nav.route, progress);
      positionForNav(
        {
          lat: p[0],
          lon: p[1],
          accuracy: 3,
          speed,
          time: Date.now(),
        },
        true,
      );
      if (progress >= c.at(-1)) {
        clearInterval(nav.timer);
      }
    }, 900);
  } else {
    startGps();
    scheduleNavigationTraffic(nav, 2000);
    nav.timer = setInterval(() => {
      if (nav && !nav.demo && Date.now() - nav.lastGps > 18000) {
        $('navMode').textContent = 'GPS · SIGNAL PERDU';
        $('speed').textContent = '—';
        warning('Signal GPS absent. Les distances ne sont plus actualisées.');
      }
    }, 3000);
  }
}
async function recalculateNavigation(p, manualTraffic = false, reason = null) {
  const session = nav;
  if (!session || session.demo || session.arrived || session.rerouting.busy) return;
  session.rerouting.begin();
  HCGuidanceVoice.stop(N);
  $('turnDistance').textContent = 'Recalcul…';
  $('instruction').textContent = 'Recherche depuis ta position actuelle';
  warning('Recalcul en cours · continue de suivre la route en sécurité.');
  const from = { lat: p.lat, lon: p.lon, label: 'Ma position' },
    destination = { ...session.destination },
    heading = session.travelHeading.heading(p.time);
  let success = false,
    retryDelay = 10000;
  try {
    const next = await planner.reroute(
      from,
      destination,
      session.rerouteProfile,
      session.forceFast ?? !!session.route.isBaseline,
      heading,
      session.drivingMode || HCReroutePolicy.intent(session.route),
      session.route.routingStrategy,
      { route: session.route, progress: session.progress },
    );
    if (nav !== session || session.arrived || (!manualTraffic && !session.offRoute)) return;
    const latest = session.lastPosition;
    if (!latest || latest.accuracy > 30 || Date.now() - latest.time > 6000)
      throw Error('En attente d’une position GPS précise pour reprendre le guidage.');
    const motion = new HCNavMotion(next),
      match = motion.match(latest, session.travelHeading.heading(latest.time));
    if (!match) {
      // La voiture a dépassé le début du tracé calculé, ou celui-ci part à contresens du cap :
      // on ne l'adopte pas (pas de demi-tour imposé) et on relance vite depuis la position actuelle.
      retryDelay = 1500;
      throw Error('Tu as continué à avancer : le recalcul repart de ta nouvelle position.');
    }
    motion.push(latest, match, performance.now());
    session.completedKm += session.progress / 1000;
    session.route = next;
    session.camera = new HCNavCamera();
    session.motion = motion;
    session.progress = match.progress;
    session.last = match.index;
    session.lastMatch = match;
    updateSpeedLimit(latest, match);
    session.step = 0;
    session.cruiseStep = null;
    session.currentRoad = null;
    session.announced = new Set();
    session.offRoute = false;
    session.bilanGain = { available: false };
    session.rerouted = true;
    session.trafficEstimate = next.traffic || null;
    $('navTrafficNotice').hidden = true;
    next.energy = HC.consumption(next, session.rerouteProfile);
    next.rank = next.isBaseline ? 'red' : next.selectionRole === 'compromise' ? 'orange' : 'green';
    next.selectionVersion = HC.VERSION;
    $('navDriveMode').textContent =
      session.drivingMode === 'compromise'
        ? 'Compromis'
        : session.drivingMode === 'extreme'
          ? 'Extremiling'
          : next.isBaseline || session.drivingMode === 'fast'
            ? 'Rapide'
            : 'Éco';
    syncDriveModeRole();
    resetCompromiseChoices();
    routes = [next];
    chosen = 0;
    reference = null;
    endpoints.origin = from;
    endpoints.destination = destination;
    $('origin').value = 'Ma position';
    if (trace) {
      trace.events.push({
        type: 'reroute',
        time: Date.now(),
        from,
        km: next.km,
        litersEstimated: next.energy?.liters,
        reason: reason || (manualTraffic ? 'traffic_requested' : 'off_route'),
      });
      persistTrace();
    }
    drawMarkers();
    drawLines();
    save();
    warning('');
    updateMetrics(match.progress);
    $('turnDistance').textContent = 'Trajet actualisé';
    $('instruction').textContent = 'Suis le nouveau tracé.';
    speak('Itinéraire recalculé.');
    success = true;
  } catch (e) {
    if (nav === session && !session.arrived && (manualTraffic || session.offRoute)) {
      warning(
        e.message +
          (manualTraffic ? ' Le trajet actuel reste conservé.' : ' Nouvelle tentative automatique.'),
      );
      $('turnDistance').textContent = 'Recalcul en attente';
      $('instruction').textContent = 'Ta position reste suivie. Vérifie la route devant toi.';
    }
  } finally {
    session.rerouting.finish(performance.now(), success, retryDelay);
    if (manualTraffic) {
      $('trafficRecalculate').disabled = false;
      $('navTrafficRecalculate').disabled = false;
    }
  }
}
function stopNavigation() {
  if (!nav) return;
  HCGuidanceVoice.stop(N);
  if (nav.frame) cancelAnimationFrame(nav.frame);
  if (trace) {
    trace.finishedAt = new Date().toISOString();
    persistTrace();
  }
  clearInterval(nav.timer);
  clearTimeout(nav.trafficTimer);
  $('navTrafficNotice').hidden = true;
  nav = null;
  if (map.setNavigationMode) map.setNavigationMode(false);
  map.setBearing(0);
  if (N) {
    N.stopGps();
    N.keepAwake(false);
    N.setNavigating?.(false);
  }
  document.body.classList.remove('navigation');
  drawMarkers();
  drawLines();
  $('navTop').hidden = true;
  $('navBottom').hidden = true;
  $('navSpeedBubble').hidden = true;
  updateSpeedLimit();
  $('navRoad').hidden = true;
  $('navOptions').close();
  $('stepsDialog').close();
  if (routes.length) render();
  fitRoutes();
}
function warning(text) {
  $('navWarning').textContent = text;
  $('navWarning').hidden = !text;
}
function updateMetrics(progress) {
  map.setNavigationArrows?.(nav && !nav.arrived ? nav.route : null, progress);
  let r = nav.route,
    total = r.cumulative.at(-1),
    remaining = Math.max(0, 1 - progress / Math.max(1, total)),
    t = nav.trafficEstimate || r.traffic,
    base = r.originalSeconds || r.seconds,
    secs = base * remaining;
  if (t && window.HCTrafficEngine) {
    secs =
      Math.max(0, t.baseSeconds - HCTrafficEngine.baseTimeAt(r, progress)) +
      (t.sections || []).reduce(
        (n, s) =>
          n + s.delaySeconds * Math.max(0, Math.min(1, (s.to - progress) / Math.max(1, s.to - s.from))),
        0,
      );
  }
  $('remainingTime').textContent = t?.closedAhead ? 'Fermeture signalée' : mins(secs);
  $('remainingKm').textContent = f(r.km * remaining, 0) + ' km';
  let arrival = new Date(Date.now() + secs * 1000);
  $('arrival').textContent = t?.closedAhead
    ? 'À vérifier'
    : arrival.toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' });
}
function scheduleNavigationTraffic(session, delay = 180000) {
  clearTimeout(session.trafficTimer);
  if (
    nav === session &&
    !session.demo &&
    !session.arrived &&
    !session.trafficPaused &&
    profile.useTraffic !== false
  )
    session.trafficTimer = setTimeout(() => checkNavigationTraffic(session), delay);
}
async function checkNavigationTraffic(session = nav) {
  if (
    !session ||
    nav !== session ||
    session.demo ||
    session.arrived ||
    session.trafficPaused ||
    !trafficService
  )
    return;
  try {
    const p = session.lastPosition;
    if (!p || p.accuracy > 40 || Date.now() - p.time > 15000 || session.rerouting.busy) return;
    await trafficService.refresh([session.route], session.progress, 6);
    if (nav !== session || session.arrived || session.trafficPaused) return;
    map.setRouteTrafficObservations?.(trafficService.snapshot());
    const next = trafficService.estimate(session.route, session.rerouteProfile, session.progress);
    session.trafficEstimate = next;
    updateMetrics(session.progress);
    const delta = next.delaySeconds - (session.trafficNoticeDelay || 0);
    if (
      (next.closedAhead || Math.abs(delta) >= 90) &&
      Date.now() - (session.trafficDismissedAt || 0) > 600000
    ) {
      $('navTrafficMessage').textContent = next.closedAhead
        ? 'Fermeture signalée devant toi'
        : delta > 0
          ? 'Trafic plus chargé · environ +' + Math.max(1, Math.round(delta / 60)) + ' min'
          : 'Trafic en amélioration · environ ' + Math.max(1, Math.round(-delta / 60)) + ' min de moins';
      $('navTrafficNotice').hidden = false;
      session.trafficNoticeDelay = next.delaySeconds;
    }
  } finally {
    scheduleNavigationTraffic(session);
  }
}
function recalculateForTraffic() {
  const session = nav,
    p = session?.lastPosition;
  if (!session || session.demo || session.rerouting.busy) return;
  if (!p || p.accuracy > 30 || Date.now() - p.time > 15000) {
    toast('Attends une position GPS récente et précise pour recalculer.');
    return;
  }
  $('navOptions').close();
  $('trafficRecalculate').disabled = true;
  $('navTrafficRecalculate').disabled = true;
  recalculateNavigation(p, true);
}
$('navTrafficRecalculate').onclick = recalculateForTraffic;
$('trafficRecalculate').onclick = recalculateForTraffic;
$('navTrafficDismiss').onclick = () => {
  $('navTrafficNotice').hidden = true;
  if (nav) nav.trafficDismissedAt = Date.now();
};
$('trafficRoutingEnabled').checked = profile.useTraffic !== false;
$('trafficRoutingEnabled').onchange = () => {
  profile.useTraffic = $('trafficRoutingEnabled').checked;
  save();
  if (nav) {
    if (profile.useTraffic) scheduleNavigationTraffic(nav, 0);
    else {
      clearTimeout(nav.trafficTimer);
      nav.trafficEstimate = null;
      $('navTrafficNotice').hidden = true;
    }
  }
  toast('Préférence enregistrée. Les nouveaux calculs utiliseront ce choix.');
};

window.onPosition = (p) => {
  if (nav && !nav.demo) recordPosition(p);
  gps = p;
  if (locatingOrigin && p.accuracy <= 100) {
    endpoints.origin = { lat: p.lat, lon: p.lon, label: 'Ma position' };
    $('origin').value = 'Ma position';
    locatingOrigin = false;
    drawMarkers();
    map.setView([p.lat, p.lon], 14);
    toast('Départ défini sur ta position.');
  }
  if (nav && !nav.demo) positionForNav(p, false);
  else if (!nav) showUser(p);
};
function showUser(p) {
  if (!userMarker) {
    // Position : pastille en relief (hc-params : ui.vehicle), debout face à l'écran et dessinée selon
    // l'inclinaison de la carte ; elle tourne avec la carte.
    const V = window.HCParams?.ui?.vehicle || {},
      size = V.size || 64,
      svg = () =>
        window.HCVehicleSvg
          ? HCVehicleSvg(
              V.shape,
              size,
              Math.round((map.getPitch?.() ?? 0) / 2) * 2,
              window.HCParams?.route?.day?.color,
            )
          : '';
    userMarker = L.marker([p.lat, p.lon], {
      rotateWithView: true,
      pitchAlignment: 'viewport',
      icon: L.divIcon({
        className: 'vehicle-marker',
        html: svg(),
        iconSize: [size, size],
        iconAnchor: [size / 2, size / 2],
      }),
    }).addTo(map);
    userMarker.redraw = () => userMarker.setHtml?.(svg());
    map.m?.on?.('pitch', () => userMarker?.redraw?.());
  } else userMarker.setLatLng([p.lat, p.lon]);
  if (!nav && Number.isFinite(p.bearing) && p.speed >= 8 && p.accuracy <= 35)
    userMarker.setRotation((p.bearing * Math.PI) / 180);
  if (nav) {
    if (accuracyCircle) {
      map.removeLayer(accuracyCircle);
      accuracyCircle = null;
    }
    return;
  }
  if (!accuracyCircle)
    accuracyCircle = L.circle([p.lat, p.lon], {
      radius: Math.min(p.accuracy, 500),
      color: '#2455ff',
      weight: 1,
      fillOpacity: 0.08,
    }).addTo(map);
  else accuracyCircle.setLatLng([p.lat, p.lon]).setRadius(Math.min(p.accuracy, 500));
}
function startNavAnimation() {
  const session = nav;
  function frame(now) {
    if (nav !== session) return;
    const pose = session.motion.sample(now);
    if (!session.demo && Date.now() - session.lastGps > 6000) {
      $('speedLimit').hidden = true;
      updateDangerZone();
      if ($('navSpeedBubble').dataset.speedState !== 'neutral') updateSpeedFeedback();
    }
    if (pose) {
      showUser(pose);
      userMarker.setRotation((pose.heading * Math.PI) / 180);
      if (session.follow) followCamera(pose, null, now);
    }
    session.frame = requestAnimationFrame(frame);
  }
  session.frame = requestAnimationFrame(frame);
}
function positionForNav(p, demo) {
  if (demo) recordPosition(p);
  if (!nav || nav.arrived) return;
  if (nav.motion.lastFixTime && p.time && p.time <= nav.motion.lastFixTime) return;
  nav.travelHeading.observe(p);
  nav.lastGps = Date.now();
  nav.lastPosition = p;
  $('navMode').textContent = demo ? 'Démo · position simulée' : 'GPS · ±' + Math.round(p.accuracy) + ' m';
  $('speed').textContent = p.speed == null ? '—' : Math.round(p.speed);
  updateNavigationRoad();
  if (!demo && p.accuracy > 50) {
    nav.rerouting.observe(p, false, performance.now());
    updateSpeedLimit();
    warning('Position imprécise. Le guidage attend un meilleur signal GPS.');
    return;
  }
  let r = nav.route,
    m = nav.motion.match(p, demo ? undefined : nav.travelHeading.heading(p.time));
  updateSpeedLimit(p, m);
  if (!m) {
    const now = performance.now(),
      heading = nav.travelHeading.heading(p.time) ?? nav.motion.rawHeading(p, nav.motion.sample(now));
    nav.roadMatch = map.roadMatch?.(p, heading, nav.roadMatch) || null;
    nav.motion.push(p, null, now, nav.roadMatch);
    const retry = !demo && nav.rerouting.observe(p, false, now);
    nav.offRoute = nav.rerouting.confirmed || nav.rerouting.busy;
    if (nav.offRoute) {
      warning(
        nav.rerouting.busy
          ? 'Recalcul en cours depuis ta position…'
          : 'Itinéraire quitté · recherche du nouveau trajet…',
      );
      $('turnDistance').textContent = nav.rerouting.busy ? 'Recalcul…' : 'Trajet à actualiser';
      $('instruction').textContent = 'Continue de suivre la route en sécurité.';
    } else warning('');
    if (retry) recalculateNavigation(p);
    return;
  }
  nav.rerouting.observe(p, true, performance.now());
  nav.offRoute = false;
  nav.roadMatch = null;
  warning('');
  nav.last = m.index;
  nav.progress = m.progress;
  updateMetrics(m.progress);
  nav.lastMatch = m;
  nav.motion.push(p, m, performance.now());
  let total = r.cumulative.at(-1);
  if (total - m.progress < 45 && HC.distance([p.lat, p.lon], r.coordinates.at(-1)) < 65) {
    nav.arrived = true;
    updateSpeedLimit();
    if (trace) {
      trace.finishedAt = new Date().toISOString();
      persistTrace();
    }
    clearInterval(nav.timer);
    $('turnIcon').innerHTML = HCI('flag');
    $('turnDistance').textContent = 'Arrivée';
    $('instruction').textContent = 'Tu es à destination.';
    $('remainingTime').textContent = '0 min';
    $('remainingKm').textContent = '0 km';
    speak('Vous êtes arrivé à destination.');
    if (N) {
      N.stopGps();
      N.keepAwake(false);
      N.setNavigating?.(false);
    }
    window.onNavigationArrived?.(nav);
    return;
  }
  let current = 0;
  for (let i = 0; i < r.steps.length; i++) {
    if (r.cumulative[r.steps[i].begin] <= m.progress + 8) current = i;
    else break;
  }
  let next = Math.min(current + 1, r.steps.length - 1),
    step = r.steps[next];
  let distance = Math.max(0, r.cumulative[step.begin] - m.progress);
  nav.step = next;
  updateNavigationInstruction(step, distance, next);
  if (profile.voice) {
    const cue = HCGuidanceVoice.cue(step, distance, p.speed, next, nav.announced);
    if (cue) playVoice(cue.id);
  }
}
window.onGpsError = (t) => {
  locatingOrigin = false;
  toast(t);
  if (nav && !nav.demo) warning(t);
};
window.onNotice = (t) => toast(t);
window.onVoiceError = () => toast('Annonce audio indisponible. Le guidage visuel reste actif.');
window.onBackground = () => {
  HCGuidanceVoice.stop(N);
  if (trace && nav) {
    trace.events.push({ type: 'background', time: Date.now() });
    persistTrace();
  }
  if (nav && nav.demo) {
    stopNavigation();
    toast('Démo arrêtée pendant que l’app était en arrière-plan.');
  } else if (nav) {
    $('navMode').textContent = 'GPS · reprise en attente';
    nav.lastGps = 0;
  }
};
function releaseNavigationCamera() {
  if (!nav) return;
  nav.follow = false;
  nav.resumeAfterZoom = false;
  nav.cameraTime = null;
  map.setFreeCamera?.(true);
  $('recenter').dataset.following = 'false';
}
function beginNavZoom() {
  if (!nav) return;
  releaseNavigationCamera();
  nav.zooming = true;
}
function endNavZoom() {
  if (!nav || !nav.zooming) return;
  nav.manualZoom = map.getZoom ? map.getZoom() : nav.cameraZoom;
  nav.cameraZoom = nav.manualZoom;
  nav.zooming = false;
  nav.follow = false;
  nav.cameraTime = null;
}
map.on('mousedown', releaseNavigationCamera);
map.on('touchstart', (e) => {
  releaseNavigationCamera();
  if ((e?.originalEvent?.touches?.length || e?.points?.length || 0) >= 2) beginNavZoom();
});
map.on('wheel', () => beginNavZoom());
map.on('dragstart', releaseNavigationCamera);
for (const gesture of ['rotatestart', 'pitchstart'])
  map.on(gesture, (e) => {
    if (e?.originalEvent) releaseNavigationCamera();
  });
map.on('zoomstart', (e) => {
  if (nav && e?.originalEvent) beginNavZoom();
});
map.on('zoomend', endNavZoom);
map.on('touchend', (e) => {
  if (nav?.zooming && !e?.originalEvent?.touches?.length && !map.m?.isZooming?.()) endNavZoom();
});
$('navigate').onclick = () => startNavigation(false);
$('demo').onclick = () => startNavigation(true);
$('stopNav').onclick = stopNavigation;
$('voice').onclick = () => {
  profile.voice = !profile.voice;
  $('voice').innerHTML = HCI(profile.voice ? 'sound' : 'muted');
  HCGuidanceVoice.stop(N);
  save();
};
$('voicePreview').onclick = () => playVoice('preview', true);
$('stepsButton').onclick = () => {
  // Feuille de route : flèche de manœuvre, étape en cours surlignée, étapes passées atténuées.
  const now = nav.step || 0;
  $('stepsSummary').innerHTML =
    '<div><small>Arrivée</small><b>' +
    escapeText($('arrival').textContent.replace(/ · .*/, '')) +
    '</b></div><div><small>Reste</small><b>' +
    escapeText($('remainingKm').textContent) +
    '</b></div><div><small>Étapes</small><b>' +
    Math.max(0, nav.route.steps.length - now) +
    '</b></div>';
  $('stepsList').innerHTML = nav.route.steps
    .map(
      (s, i) =>
        '<div class="step-item' +
        (i === now ? ' now' : i < now ? ' done' : '') +
        '"><span class="step-symbol">' +
        turnSymbol(s) +
        '</span><div>' +
        escapeText(s.instruction) +
        '</div><b class="step-distance">' +
        f(s.length, s.length < 10 ? 1 : 0) +
        ' km</b></div>',
    )
    .join('');
  $('stepsDialog').showModal();
  $('stepsList').querySelector('.now')?.scrollIntoView({ block: 'center' });
};
$('settingsButton').onclick = () => {
  $('vehicleName').value = profile.name;
  $('baseConsumption').value = profile.base;
  $('fuelPrice').value = profile.price;
  $('vehicleMass').value = profile.mass;
  $('referenceMass').value = profile.calibrationMass;
  $('tollClass').value = String(profile.tollClass || 1);
  $('avoidTolls').checked = profile.noTolls;
  $('avoidHighways').checked = profile.noHighways;
  $('extremeOption').checked = profile.extreme;
  $('forceMainAxes').checked = !!profile.forceMainAxes;
  syncOptionControls();
  closeSearch();
  $('settings').showModal();
};
$('profileForm').onsubmit = (e) => {
  e.preventDefault();
  let next = {
    ...profile,
    name: $('vehicleName').value.trim(),
    base: Number($('baseConsumption').value),
    price: Number($('fuelPrice').value),
    tollClass: Number($('tollClass').value),
    mass: Number($('vehicleMass').value),
    calibrationMass: Number($('referenceMass').value),
    extreme: $('extremeOption').checked,
    forceMainAxes: $('forceMainAxes').checked,
  };
  next.noHighways = $('avoidHighways').checked;
  next.noTolls = $('avoidTolls').checked;
  let efficiency = HC.calibratedEfficiency(next);
  if (!Number.isFinite(efficiency) || efficiency <= 0 || efficiency >= 0.55) {
    toast(
      'Consommation de référence incompatible avec les paramètres physiques. Vérifie la valeur et la masse lors de la mesure.',
    );
    return;
  }
  let changed = HC.rules(profile).key !== HC.rules(next).key;
  // Un réglage qui ne change pas les règles de calcul (nom, prix…) ne coupe pas le guidage.
  if (nav && changed) stopNavigation();
  profile = next;
  if (changed) invalidateRoutes();
  else if (!nav) {
    chosen = 0;
    render();
  }
  updateModeUI();
  save();
  $('settings').close();
  if (changed) toast('Options enregistrées. Appuie sur Comparer pour recalculer un trajet conforme.');
};
$('model').onclick = () => $('info').showModal();
document.querySelectorAll('[data-close]').forEach((b) => (b.onclick = () => $(b.dataset.close).close()));
window.handleBack = () => {
  let d = [...document.querySelectorAll('dialog')].find((x) => x.open);
  if (d) {
    d.close();
    return;
  }
  if (nav) {
    // Un geste Retour involontaire ne doit pas terminer le trajet : il faut le répéter.
    if (!nav.demo && Date.now() - (nav.backPressedAt || 0) > 3000) {
      nav.backPressedAt = Date.now();
      toast('Appuie encore sur Retour pour arrêter le guidage.');
      return;
    }
    stopNavigation();
    return;
  }
  closeSearch();
  pick = null;
  $('mapPick').hidden = true;
};
async function init() {
  try {
    let stored = null;
    try {
      stored = N
        ? (await request('planLoad', {})).plan
        : JSON.parse(localStorage.getItem('hc.last') || 'null');
    } catch (_) {
      // Sauvegarde absente ou illisible : on repart des lieux par défaut, affichés tels quels.
    }
    if (stored?.endpoints?.origin && stored?.endpoints?.destination) {
      endpoints = stored.endpoints;
      example = !!stored.example;
      if (
        stored.plannerVersion === PLANNER_CACHE_VERSION &&
        stored.modelVersion === HC.VERSION &&
        stored.planKey === HC.rules(profile).key
      ) {
        routes = stored.routes || [];
        reference = stored.reference || null;
        resetCompromiseChoices(stored.compromiseOptions || []);
        compromiseState.round = stored.compromiseRound || 0;
        for (const r of [
          ...routes,
          ...compromiseState.options,
          ...(reference?.route ? [reference.route] : []),
        ])
          if (r.traffic && (profile.useTraffic === false || Date.now() - r.traffic.updatedAt > 900000)) {
            r.seconds = r.originalSeconds || r.traffic.baseSeconds;
            r.traffic = null;
          }
      }
    } else {
      example = false;
    }
    $('origin').value = endpoints.origin.label;
    $('destination').value = endpoints.destination.label;
    routes = routes.filter((r) => HC.allowed(r, profile) && HC.consumption(r, profile).complete);
    render();
    if (!routes.length)
      $('routeStatus').textContent =
        'Nouveau moteur prêt. Appuie sur Comparer pour chercher les corridors économes.';
    setTimeout(() => {
      if (!nav) fitRoutes();
    }, 250);
  } catch (e) {
    toast('Choisis un départ et une arrivée, puis Comparer.');
    $('routeStatus').textContent = 'Appuie sur Comparer pour commencer.';
  }
}

function updateModeUI() {
  let extreme = !!profile.extreme;
  $('modeToggle').innerHTML = HCI('leaf') + '<span>' + (extreme ? 'Extremiling' : 'Éco') + '</span>';
  $('modeToggle').classList.toggle('extreme', extreme);
  document.body.classList.toggle('extremiling', extreme);
}
function syncOptionControls() {
  $('avoidHighways').disabled = false;
  $('avoidTolls').disabled = false;
}
$('extremeOption').onchange = syncOptionControls;
$('avoidHighways').onchange = syncOptionControls;
$('modeToggle').onclick = () => {
  if (nav || $('calculate').disabled) return;
  profile.extreme = !profile.extreme;
  invalidateRoutes();
  save();
  updateModeUI();
  toast(
    profile.extreme
      ? 'Extremiling : recherche renforcée à partir d’Éco, allure adaptée. Appuie sur Comparer.'
      : 'Mode Éco activé. Appuie sur Comparer.',
  );
};
function directionFor(p, m) {
  if (Number.isFinite(p.heading)) return p.heading;
  if (m && nav) return nav.motion.pose(m.progress).heading;
  return nav?.heading || 0;
}
function updateVehicleDirection(p, m) {
  if (userMarker) userMarker.setRotation((directionFor(p, m) * Math.PI) / 180);
}
function followCamera(p, m, now = performance.now()) {
  if (!nav || !nav.follow) return;
  const pose = m ? nav.motion.pose(m.progress) : p;
  // Cap de la caméra (0.8.86, retour de Théo sur les grands virages) : on vise ≈ 1,8 s de route devant
  // (18 à 70 m) au lieu du petit segment sous le véhicule. Dans une courbe faite de nombreux segments,
  // le cap varie alors d'un seul mouvement continu ; la flèche du véhicule garde le cap exact.
  let heading = nav.headingUp ? directionFor(pose, m) : 0;
  if (nav.headingUp && pose.snapped && Number.isFinite(pose.progress) && nav.route?.cumulative) {
    const total = nav.route.cumulative.at(-1),
      v = Math.max(5, (nav.lastPosition?.speed || 30) / 3.6),
      look = Math.max(18, Math.min(70, v * 1.8)),
      a = HC.pointAt(nav.route, Math.max(0, pose.progress - 6)),
      b = HC.pointAt(nav.route, Math.min(total, pose.progress + look));
    if (HC.distance(a, b) > 5) heading = HC.bearing(a, b);
  }
  const dt = nav.cameraTime == null ? 1000 : Math.min(100, now - nav.cameraTime);
  nav.cameraTime = now;
  if (nav.heading == null) nav.heading = heading;
  else {
    // Lissage doux et rotation plafonnée (≈ 70°/s) : pas de coup de fouet dans les épingles.
    const step = HC.angleDelta(nav.heading, heading) * (1 - Math.exp(-dt / 320)),
      limit = 0.07 * dt;
    nav.heading = (nav.heading + Math.max(-limit, Math.min(limit, step)) + 360) % 360;
  }
  const top = $('navTop').getBoundingClientRect().bottom + 8,
    bottom = $('navBottom').getBoundingClientRect().top - 75,
    available = Math.max(160, bottom - top),
    size = map.getSize();
  const camera = nav.camera.update({
    route: nav.route,
    progress: pose.snapped ? pose.progress : nav.progress,
    speed: nav.lastPosition?.speed,
    offRoute: nav.offRoute || !pose.snapped,
    latitude: pose.lat,
    width: size.x || innerWidth,
    height: available,
    manualZoom: nav.manualZoom,
    now,
  });
  nav.cameraZoom = camera.zoom;
  // 90% of the unobscured map, above the street-name and speed overlays.
  const padding = { top: top + available * 0.8, bottom: Math.max(0, size.y - bottom), left: 0, right: 0 };
  if (map.setNavView) map.setNavView([pose.lat, pose.lon], camera.zoom, nav.heading, padding, camera.pitch);
  else {
    map.setBearing(-nav.heading);
    map.setView([pose.lat, pose.lon], camera.zoom, { animate: false });
    map.panBy([0, size.y / 2 - (top + available * 0.9)], { animate: false });
  }
}
$('heading').onclick = () => {
  if (!nav) {
    map.setBearing(0);
    return;
  }
  nav.headingUp = !nav.headingUp;
  profile.headingUp = nav.headingUp;
  nav.heading = null;
  nav.follow = true;
  map.setFreeCamera?.(false);
  $('recenter').dataset.following = 'true';
  $('heading').innerHTML = HCI(nav.headingUp ? 'nav' : 'north');
  if (nav.lastPosition) followCamera(nav.motion.sample(performance.now()) || nav.lastPosition, null);
  else map.setBearing(0);
  save();
};
$('elevationButton').onclick = () => {
  let r = routes[chosen],
    e = r.elevation;
  if (r.nativeFuel) {
    showDiagnostic();
    return;
  }
  if (e?.status !== 'ready') return;
  $('elevationSummary').innerHTML =
    '<div><strong>' +
    Math.round(e.ascent) +
    ' m</strong><small>Dénivelé positif</small></div><div><strong>' +
    Math.round(e.descent) +
    ' m</strong><small>Dénivelé négatif</small></div><div><strong>' +
    Math.round(e.max) +
    ' m</strong><small>Altitude max.</small></div>';
  let W = 340,
    H = 135,
    pad = 10,
    span = Math.max(20, e.max - e.min),
    total = e.samples.at(-1).distance;
  let points = e.samples.map((p) => [
    pad + (p.distance / total) * (W - 2 * pad),
    H - pad - ((p.height - e.min) / span) * (H - 2 * pad),
  ]);
  let path = points.map((p, i) => (i ? 'L' : 'M') + p.map((x) => x.toFixed(1)).join(',')).join(' ');
  $('elevationChart').innerHTML =
    '<svg viewBox="0 0 ' +
    W +
    ' ' +
    H +
    '" role="img" aria-label="Profil d’altitude du trajet"><path d="' +
    path +
    ' L ' +
    (W - pad) +
    ',' +
    (H - pad) +
    ' L ' +
    pad +
    ',' +
    (H - pad) +
    ' Z" fill="#e0edcc"/><path d="' +
    path +
    '" fill="none" stroke="#218267" stroke-width="2"/></svg><div class="chart-labels"><span>0 km · ' +
    Math.round(e.min) +
    ' m min.</span><span>' +
    f(r.km) +
    ' km</span></div>';
  $('elevationImpact').textContent =
    'Relief net : ' +
    (r.energy.reliefLiters >= 0 ? '+' : '−') +
    f(Math.abs(r.energy.reliefLiters), 2) +
    ' L par rapport à la même route aplatie. ' +
    (r.energy.reliefLiters > 0
      ? 'Cela équivaut à environ ' +
        f(r.energy.reliefLiters / (r.energy.flatLiters / r.km), 1) +
        ' km supplémentaires sur le plat. '
      : '') +
    'Montées à plus de 4 % ≈ ' +
    f(r.energy.steepKm) +
    ' km. Ville ≈ ' +
    f(r.roads.urbanKm) +
    ' km ; ' +
    Math.round(r.energy.estimatedStops) +
    ' arrêts équivalents estimés. Petites routes ≈ ' +
    f(r.roads.smallKm) +
    ' km ; secteurs sinueux ≈ ' +
    f(r.energy.curvyKm) +
    ' km. Échantillons tous les ' +
    e.spacing +
    ' m environ. Sensibilité aux arrêts : ' +
    f(r.energy.range[0]) +
    '–' +
    f(r.energy.range[1]) +
    ' L, hors autres incertitudes.';
  $('elevationDialog').showModal();
};

const measureOverlays = () => {
  const header = document.querySelector('.floating-header').getBoundingClientRect(),
    panel = $('searchPanel'),
    last = panel.querySelectorAll('.search-line')[1];
  if (header.height)
    document.documentElement.style.setProperty('--planner-top', Math.ceil(header.bottom + 12) + 'px');
  if (last && panel.getBoundingClientRect().height)
    document.documentElement.style.setProperty(
      '--suggestions-top',
      Math.ceil(last.getBoundingClientRect().bottom - panel.getBoundingClientRect().top + 8) + 'px',
    );
  const el = nav
    ? $('navBottom')
    : document.body.classList.contains('home')
      ? $('homePanel')
      : $('routePanel');
  document.documentElement.style.setProperty('--overlay-height', el.getBoundingClientRect().height + 'px');
  document.documentElement.style.setProperty(
    '--nav-top-height',
    $('navTop').getBoundingClientRect().bottom + 'px',
  );
};
const observer = new ResizeObserver(measureOverlays);
observer.observe($('routePanel'));
observer.observe($('navBottom'));
observer.observe($('navTop'));
observer.observe($('searchPanel'));
observer.observe(document.querySelector('.floating-header'));
init();

let trace = null,
  lastTraceSave = 0;
try {
  trace = JSON.parse(localStorage.getItem('hc.trace') || 'null');
} catch (_) {}
function persistTrace() {
  if (!trace) return;
  try {
    let content = JSON.stringify(trace);
    if (N) N.checkpointTrace(content);
    else localStorage.setItem('hc.trace', content);
    lastTraceSave = Date.now();
  } catch (_) {
    toast('Trace trop volumineuse pour la sauvegarde automatique : exporte-la.');
  }
}
function recordPosition(p) {
  if (HCRecorder.append(trace, p) && Date.now() - lastTraceSave > 15000) persistTrace();
}
function exportContent(name, mime, text) {
  if (N) N.exportFile(name, mime, text);
  else {
    let a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([text], { type: mime }));
    a.download = name;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }
}
window.onExportSaved = (ok) => toast(ok ? 'Fichier enregistré.' : 'Export annulé.');
function showDiagnostic() {
  let r = nav?.route || routes[chosen];
  if (!r) {
    $('diagnosticBody').textContent =
      'Aucun trajet calculé. Tu peux exporter la dernière trace GPS conservée.';
    $('diagnostic').showModal();
    return;
  }
  const d = r.diagnostic;
  let parts = Object.entries(d.classes)
    .map(([name, km]) => '<tr><td>' + escapeText(name) + '</td><td>' + f(km) + ' km</td></tr>')
    .join('');
  $('diagnosticBody').innerHTML =
    '<p><strong>' +
    escapeText(r.label) +
    '</strong> · ' +
    f(r.km) +
    ' km · ≈ ' +
    f(HC.consumption(r, profile).liters) +
    ' L</p><p>D+ affiché : ' +
    Math.round(d.displayedAscent) +
    ' m<br>D+ utilisé dans le calcul : ' +
    Math.round(d.modeledAscent) +
    ' m</p><p>' +
    d.signals +
    ' feux et ' +
    d.stops +
    ' stops cartographiés. Ils ne constituent pas des arrêts réellement observés.</p><p>Ville identifiée par classes de rues : ≈ ' +
    f(r.roads.urbanKm) +
    ' km. Ce comptage ne couvre pas toutes les traversées urbaines.</p><table>' +
    parts +
    '</table><p>Carburant et économies provisoires. Rendement constant ; anticipation des virages sur le tracé complet ; relief imparfait. Les numéros de départementales et largeurs ne sont pas disponibles.</p>';
  $('diagnostic').showModal();
}
$('diagnosticButton').onclick = showDiagnostic;
$('exportPlan').onclick = () => {
  if (!routes.length) {
    toast('Calcule un trajet avant de l’exporter.');
    return;
  }
  exportContent(
    'hypercruise-trajets.json',
    'application/json',
    JSON.stringify(
      {
        schema: 'hypercruise-plan-1',
        exportedAt: new Date().toISOString(),
        profile,
        endpoints,
        routes,
        reference,
        engine: 'local-' + PLANNER_CACHE_VERSION,
        fuelIsEstimated: true,
      },
      (key, value) => (key.startsWith('_') ? undefined : value),
      2,
    ),
  );
};
$('exportTrace').onclick = () => {
  if (!trace?.points?.length) {
    toast('Aucune trace : lance le guidage GPS ou la démo.');
    return;
  }
  persistTrace();
  exportContent(
    'hypercruise-trace' + (trace.simulated ? '-DEMO' : '') + '.json',
    'application/json',
    JSON.stringify(trace, null, 2),
  );
};
$('exportGpx').onclick = () => {
  if (!trace?.points?.length) {
    toast('Aucune trace à exporter.');
    return;
  }
  exportContent(
    'hypercruise-trace' + (trace.simulated ? '-DEMO' : '') + '.gpx',
    'application/gpx+xml',
    HCRecorder.gpx(trace),
  );
};
async function installMaps(kind) {
  if (!N) {
    toast('Installation disponible dans l’APK.');
    return;
  }
  $('installData').disabled = true;
  $('importMaps').disabled = true;
  const activeDataButton = kind === 'localImport' ? 'importMaps' : 'installData';
  $(activeDataButton).setAttribute('aria-busy', 'true');
  const previouslyDisabled = $('calculate').disabled;
  $('calculate').disabled = true;
  try {
    const s = await request(kind, {});
    $('dataStatus').textContent = dataLabel(s);
    $('routeStatus').textContent = 'Données prêtes. Appuie sur Comparer.';
    toast('Données installées. Tu peux comparer les routes.');
  } catch (e) {
    $('dataStatus').textContent = e.message;
    toast(e.message);
  } finally {
    $(activeDataButton).setAttribute('aria-busy', 'false');
    $('installData').disabled = false;
    $('importMaps').disabled = false;
    $('calculate').disabled = previouslyDisabled;
  }
}
$('installData').onclick = () => installMaps('localInstall');
$('importMaps').onclick = () => installMaps('localImport');
function dataLabel(s) {
  return s.complete
    ? 'France métropolitaine et Corse prêtes · calcul local'
    : s.ready
      ? `${s.installed || 2}/${s.tiles || 10} cartes installées · compléter la France`
      : 'France métropolitaine et Corse · environ 1,13 Go à installer';
}
if (N)
  request('localStatus', {})
    .then((s) => {
      if (!s.ready) $('routeStatus').textContent = 'Installe les cartes dans les réglages avant de comparer.';
      $('dataStatus').textContent = dataLabel(s);
    })
    .catch((e) => {
      $('dataStatus').textContent = e.message;
    });

if (N)
  request('traceLoad', {})
    .then((value) => {
      if (!nav && value.trace?.schema === 'hypercruise-drive-1') trace = value.trace;
    })
    .catch(() => {});

// Map display stays independent from the bounded local traffic estimates used by the planner.
if (window.HCTraffic) {
  const traffic = HCTraffic.create({ map, request });
  const extended = window.HCTomTom?.create({ map, request, onState: () => traffic.redraw() });
  const background = window.onBackground;
  window.onBackground = () => {
    if (nav) {
      nav.trafficPaused = true;
      clearTimeout(nav.trafficTimer);
    }
    traffic.pause();
    extended?.pause();
    if (background) background();
  };
  window.onForeground = () => {
    traffic.resume();
    extended?.resume();
    if (nav) {
      nav.trafficPaused = false;
      scheduleNavigationTraffic(nav, 2000);
    }
  };
}

function resetCompromiseChoices(options = []) {
  compromiseState = {
    open: false,
    busy: false,
    searched: false,
    round: 0,
    visible: 3,
    options,
    progress: '',
    token: (compromiseState?.token || 0) + 1,
  };
}
function sameCompromise(a, b) {
  return a && b && !HCSelector.distinct({ active: a, normal: a }, { active: b, normal: b });
}
function compromiseIndex() {
  return routes.findIndex((r) => r.selectionRole === 'compromise');
}
function openCompromises(i) {
  select(i);
  compromiseState.open = !compromiseState.open;
  renderCompromiseChoices();
  if (compromiseState.open && !compromiseState.searched) searchCompromises();
}
function renderCompromiseChoices() {
  let panel = $('compromiseChoices');
  if (!panel) return;
  panel.hidden = !compromiseState.open;
  panel.replaceChildren();
  const index = compromiseIndex(),
    main = index >= 0 ? document.querySelector('.compromise-group > .route-card') : null;
  if (main) main.setAttribute('aria-expanded', String(compromiseState.open));
  if (!compromiseState.open) return;
  const head = document.createElement('p');
  head.className = 'compromise-caption';
  const ref = reference?.route && HC.costBreakdown(reference.route, profile);
  const central = compromiseState.options.some((r) => r.compromiseChoice?.recommended);
  head.innerHTML =
    '<img src="mascot.png" alt="" /><span>' +
    (ref?.complete && ref.tollEuros > 0
      ? central
        ? 'Équilibré : un vrai mélange proche de la moitié des péages.'
        : 'Pas encore de compromis proche de la moitié des péages. Voici les variantes connues.'
      : 'Plusieurs équilibres entre durée, carburant et confort.') +
    '</span>';
  panel.append(head);
  const comparable = !!reference?.route && routes.some((r) => r.selectionRole === 'economy');
  const available = comparable ? compromiseState.options : [],
    shown = available.slice(0, compromiseState.visible);
  for (const option of shown) {
    const q = HC.costBreakdown(option, profile),
      choice = option.compromiseChoice || {},
      selected = index === chosen && index >= 0 && sameCompromise(option, routes[index]);
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'compromise-option' + (selected ? ' selected' : '');
    button.setAttribute('aria-pressed', String(selected));
    button.dataset.choice = choice.id || 'alternative';
    // Jauge : où se place ce compromis entre l'Éco (aucun péage) et le Rapide (tous les péages).
    const share =
      q.complete && ref?.complete && ref.tollEuros > 0
        ? Math.max(0, Math.min(1, q.tollEuros / ref.tollEuros))
        : null;
    const ecoRoute = routes.find((r) => r.selectionRole === 'economy'),
      saved = ecoRoute ? Math.round((ecoRoute.seconds - option.seconds) / 60) : null;
    button.innerHTML =
      '<span class="compromise-option-copy"><strong>' +
      escapeText(choice.label || 'Autre compromis') +
      (choice.recommended ? ' <small class="compromise-recommended">Conseillé</small>' : '') +
      '</strong><span>' +
      mins(option.seconds) +
      (saved > 0 ? ' · ' + saved + ' min de moins que l’Éco' : ' · ' + f(option.km, 0) + ' km') +
      '</span><small>' +
      (reference?.route && option.seconds > reference.route.seconds
        ? '+' + Math.round((option.seconds - reference.route.seconds) / 60) + ' min vs Rapide'
        : 'Durée estimée') +
      '</small>' +
      (share == null
        ? ''
        : '<span class="compromise-gauge" aria-hidden="true"><i style="width:' +
          Math.round(share * 100) +
          '%"></i></span>') +
      '</span><span class="compromise-option-cost"><strong>' +
      (q.complete ? f(q.tollEuros, 2) + ' €' : '—') +
      '</strong><small>' +
      (q.complete ? 'de péage' : 'péages à confirmer') +
      '</small><span>' +
      (q.complete ? 'Total ' + f(q.totalEuros, 2) + ' €' : 'Carburant ' + f(q.fuelEuros, 2) + ' €') +
      '</span></span><span class="compromise-option-check" aria-hidden="true">' +
      (selected ? HCI('check') : '') +
      '</span>';
    button.onclick = () => chooseCompromise(option);
    panel.append(button);
  }
  const status = document.createElement('p');
  status.className = 'compromise-status';
  status.setAttribute('role', 'status');
  status.setAttribute('aria-live', 'polite');
  status.textContent = !comparable
    ? 'Recalcule l’itinéraire pour comparer d’autres compromis.'
    : compromiseState.busy
      ? compromiseState.progress || 'Recherche d’autres compromis…'
      : !available.length
        ? 'Aucun autre compromis utile vérifié pour le moment.'
        : 'Coût total = carburant + péages estimés. Les tracés sont distincts.';
  panel.append(status);
  if (!comparable) return;
  if (compromiseState.busy) {
    panel.setAttribute('aria-busy', 'true');
  } else panel.removeAttribute('aria-busy');
  const more = document.createElement('button');
  more.type = 'button';
  more.className = 'compromise-more';
  more.disabled = compromiseState.busy;
  more.classList.toggle('busy', compromiseState.busy);
  more.innerHTML =
    '<span class="compromise-more-icon">' +
    HCI(available.length > shown.length ? 'list' : 'search') +
    '</span><span>' +
    (available.length > shown.length
      ? 'Voir ' +
        (available.length - shown.length) +
        ' autre' +
        (available.length - shown.length > 1 ? 's' : '')
      : compromiseState.busy
        ? 'Je cherche…'
        : 'Chercher d’autres compromis') +
    '</span>';
  more.onclick = () => {
    if (available.length > shown.length) {
      compromiseState.visible += 3;
      renderCompromiseChoices();
    } else searchCompromises();
  };
  panel.append(more);
}
function renderCompromiseExplorer() {
  if (
    HC.rules(profile).extreme ||
    compromiseIndex() >= 0 ||
    !reference?.route ||
    !routes.some((r) => r.selectionRole === 'economy')
  )
    return;
  const group = document.createElement('section');
  group.className = 'compromise-explorer';
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'compromise-more compromise-start';
  button.innerHTML =
    '<span class="compromise-start-icon">' +
    HCI('balance') +
    '</span><span class="compromise-start-copy"><b>Trouver un compromis</b><small>Moins de péages que le Rapide, plus rapide que l’Éco</small></span><span class="compromise-start-tail">' +
    HCI('chevron') +
    '</span>';
  button.setAttribute('aria-expanded', String(compromiseState.open));
  button.setAttribute('aria-controls', 'compromiseChoices');
  button.onclick = () => {
    compromiseState.open = !compromiseState.open;
    renderCompromiseChoices();
    button.setAttribute('aria-expanded', String(compromiseState.open));
    if (compromiseState.open && !compromiseState.searched) searchCompromises();
  };
  const panel = document.createElement('div');
  panel.id = 'compromiseChoices';
  panel.className = 'compromise-choices';
  group.append(button, panel);
  $('routeCards').append(group);
}
function chooseCompromise(option) {
  if (nav) return;
  let index = compromiseIndex();
  if (index < 0) {
    index = routes.findIndex((r) => r.selectionRole === 'variant');
    if (index < 0) index = routes.length;
    routes[index] = option;
  } else routes[index] = option;
  chosen = index;
  render();
  chosen = compromiseIndex();
  select(chosen);
  save();
  const active = document.querySelector('.compromise-option[aria-pressed="true"]');
  active?.focus({ preventScroll: true });
}
// auto : lancée seule après un calcul (Théo : « priorise les compromis aux variantes ») ; la liste
// reste fermée, le compromis trouvé prend la place de la variante.
async function searchCompromises(auto = false) {
  if (compromiseState.busy || nav || HC.rules(profile).extreme) return;
  const eco = routes.find((r) => r.selectionRole === 'economy');
  if (!eco || !reference?.route) return;
  const anchor = reference.route;
  if (
    HC.distance(anchor.coordinates[0], [endpoints.origin.lat, endpoints.origin.lon]) > 300 ||
    HC.distance(anchor.coordinates.at(-1), [endpoints.destination.lat, endpoints.destination.lon]) > 300
  ) {
    // Recherche automatique : silencieuse (le message ne concerne qu'une demande explicite).
    if (!auto) toast('Recalcule l’itinéraire avant de rechercher des compromis pour ces lieux.');
    return;
  }
  const state = compromiseState,
    serial = calculationSerial,
    token = state.token,
    context = { eco, reference, options: state.options, round: state.round };
  state.busy = true;
  state.searched = true;
  if (!auto) state.open = true;
  renderCompromiseChoices();
  const endpointsKey = JSON.stringify([endpoints.origin, endpoints.destination]),
    profileKey = HC.rules(profile).key;
  const stale = () =>
    JSON.stringify([endpoints.origin, endpoints.destination]) !== endpointsKey ||
    HC.rules(profile).key !== profileKey ||
    state !== compromiseState ||
    serial !== calculationSerial ||
    !!nav ||
    state.token !== token;
  try {
    const result = await HCCompromise.search(
      request,
      trafficService,
      { ...endpoints.origin },
      { ...endpoints.destination },
      { ...profile },
      context,
      (text) => {
        if (!stale()) {
          state.progress = text;
          const el = document.querySelector('.compromise-status');
          if (el) el.textContent = text;
        }
      },
      stale,
    );
    if (stale()) return;
    state.options = result.options;
    state.round++;
    state.progress = '';
    // Un compromis passe avant une variante : le conseillé, sinon le moins cher, prend sa place. La
    // variante ne reste que s'il n'y a pas de compromis (moins de trois vrais résultats).
    const hasVariant = routes.some((r) => r.selectionRole === 'variant'),
      cheapest = state.options
        .slice()
        .sort(
          (a, b) =>
            (HC.costBreakdown(a, profile).totalEuros ?? Infinity) -
            (HC.costBreakdown(b, profile).totalEuros ?? Infinity),
        )[0],
      recommended =
        state.options.find((r) => r.compromiseChoice?.recommended) || (hasVariant ? cheapest : null),
      current = routes[chosen];
    if (recommended && compromiseIndex() < 0 && current?.selectionRole !== 'variant') {
      const index = routes.findIndex((r) => r.selectionRole === 'variant');
      if (index >= 0) routes[index] = recommended;
      else routes.push(recommended);
      const selected = current,
        opened = state.open;
      render();
      chosen = routes.findIndex((r) => sameCompromise(r, selected));
      if (chosen >= 0) select(chosen);
      state.open = opened;
      renderCompromiseChoices();
    }
    save();
  } catch (e) {
    if (!stale()) toast('Recherche interrompue. Ton trajet sélectionné reste disponible.');
  } finally {
    if (state === compromiseState) {
      state.busy = false;
      if (stale()) state.searched = false;
      if (!nav) renderCompromiseChoices();
    }
  }
}
