"use strict";
const $ = (e) => document.getElementById(e),
  N = window.Native;
let profile = { ...HC.defaults },
  routes = [],
  reference = null,
  chosen = 0,
  endpoints = {
    origin: { lat: 43.2951, lon: -0.3708, label: "Pau · Place Royale" },
    destination: { lat: 43.4929, lon: -1.4748, label: "Bayonne · Centre" },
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
  let e = JSON.parse(localStorage.getItem("hc.profile") || "{}");
  profile = { ...profile, ...e };
  if (e.modelVersion !== HC.VERSION)
    for (let e of [
      "airDensity",
      "auxPower",
      "urbanStops",
      "lowSpeedLoss",
      "enginePower",
      "driveEfficiency",
      "highLoadLoss",
    ])
      profile[e] = HC.defaults[e];
} catch (e) {}
profile.modelVersion = HC.VERSION;
const colors = ["#218267", "#7569ac", "#4387b0", "#ae8538"];
const map = L.map("map", {
  zoomControl: false,
  attributionControl: true,
  rotate: true,
  bearing: 0,
  touchRotate: false,
  rotateControl: false,
  zoomAnimation: false,
  preferCanvas: true,
}).setView([43.36, -0.85], 9);
const tiles = L.tileLayer("https://tile.openstreetmap.org/{z}/{x}/{y}.png", {
  maxZoom: 19,
  attribution: "© OpenStreetMap",
  crossOrigin: false,
}).addTo(map);
let tileErrors = 0;
tiles.on("tileerror", () => {
  if (++tileErrors === 4)
    toast(
      "Fond de carte indisponible. Le tracé reste visible ; vérifie Internet.",
    );
});
let markers = L.layerGroup().addTo(map),
  userMarker = null,
  accuracyCircle = null;
const f = (e, t = 1) =>
  !Number.isFinite(e)
    ? "—"
    : Number(e).toLocaleString("fr-FR", {
        minimumFractionDigits: t,
        maximumFractionDigits: t,
      });
function mins(e) {
  let t = Math.max(1, Math.round(e / 60));
  return t >= 60
    ? Math.floor(t / 60) + " h " + String(t % 60).padStart(2, "0")
    : t + " min";
}
function meters(e) {
  return e >= 1e3
    ? f(e / 1e3, 1) + " km"
    : Math.round(Math.max(0, e) / 10) * 10 + " m";
}
function escapeText(e) {
  return String(e).replace(
    /[&<>"']/g,
    (e) =>
      ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[
        e
      ],
  );
}
function toast(e) {
  clearTimeout(toastTimer);
  $("toast").textContent = e;
  $("toast").hidden = false;
  toastTimer = setTimeout(() => ($("toast").hidden = true), 6e3);
}
function save() {
  try {
    localStorage.setItem("hc.profile", JSON.stringify(profile));
    let e = JSON.stringify(
      {
        routes,
        reference,
        endpoints,
        example,
        planKey: HC.rules(profile).key,
        modelVersion: HC.VERSION,
      },
      (e, t) => (e.startsWith("_") ? void 0 : t),
    );
    if (N) N.checkpointPlan(e);
    else localStorage.setItem("hc.last", e);
  } catch (e) {
    toast("Espace local insuffisant : le trajet ne sera pas conservé.");
  }
}
function request(e, t) {
  if (!N) return webRequest(e, t);
  return new Promise((a, n) => {
    let o = String(++nextId);
    const i = setTimeout(
      () => {
        pending.delete(o);
        n(Error("Le service met trop de temps à répondre. Réessaie."));
      },
      e === "localInstall" || e === "localImport" ? 72e5 : 13e4,
    );
    pending.set(o, { resolve: a, reject: n, timer: i });
    N.request(o, e, JSON.stringify(t));
  });
}
window.onResponse = (e, t, a) => {
  let n = pending.get(e);
  if (!n) return;
  clearTimeout(n.timer);
  pending.delete(e);
  t ? n.resolve(a) : n.reject(Error(a));
};
async function webRequest(e, t) {
  if (e !== "search") throw Error("Le moteur local nécessite l’APK Android.");
  let a = false;
  for (const e of [
    "https://data.geopf.fr/geocodage/search?limit=6&q=",
    "https://photon.komoot.io/api/?lang=fr&limit=6&q=",
  ]) {
    const n = new AbortController(),
      o = setTimeout(() => n.abort(), 13e3);
    try {
      const o = await fetch(e + encodeURIComponent(t.q), { signal: n.signal });
      if (!o.ok) throw Error("Recherche indisponible");
      const i = await o.json();
      if (!Array.isArray(i.features)) throw Error("Réponse invalide");
      i.features = i.features
        .filter(
          (e) =>
            e?.geometry?.type === "Point" &&
            e.properties &&
            Array.isArray(e.geometry.coordinates) &&
            e.geometry.coordinates.length >= 2 &&
            Number.isFinite(e.geometry.coordinates[0]) &&
            Number.isFinite(e.geometry.coordinates[1]) &&
            Math.abs(e.geometry.coordinates[0]) <= 180 &&
            Math.abs(e.geometry.coordinates[1]) <= 90,
        )
        .slice(0, 6);
      a = true;
      if (i.features.length) return i;
    } catch (e) {
    } finally {
      clearTimeout(o);
    }
  }
  if (a) return { type: "FeatureCollection", features: [] };
  throw Error("Recherche indisponible sur les deux services.");
}
const trafficService = window.HCTrafficEngine?.create({
  request,
  map,
  enabled: () => profile.useTraffic !== false,
});
const planner = HCLocalPlanner.create(request, trafficService);
window.onLocalProgress = (e) => {
  $("routeStatus").textContent = e;
  $("dataStatus").textContent = e;
};
function drawMarkers() {
  markers.clearLayers();
  if (document.body.classList.contains("home")) return;
  for (let [e, t] of Object.entries(endpoints))
    if (t && (!nav || e === "destination"))
      markers.addLayer(
        L.marker([t.lat, t.lon], {
          icon: L.divIcon({
            className:
              "point-marker " +
              (e === "destination" ? "destination-marker" : ""),
            html: e === "origin" ? "A" : "B",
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
  let e = routes.flatMap((e) => e.coordinates);
  map.fitBounds(L.latLngBounds(e), {
    paddingTopLeft:
      innerWidth >= 720
        ? [440, 100]
        : [
            30,
            document.body.classList.contains("home")
              ? 80
              : $("searchPanel").getBoundingClientRect().bottom + 12,
          ],
    paddingBottomRight:
      innerWidth >= 720
        ? [40, 40]
        : [
            40,
            (document.body.classList.contains("home")
              ? $("homePanel")
              : $("routePanel")
            ).getBoundingClientRect().height + 20,
          ],
    maxZoom: 15,
  });
}
function render() {
  routes = HC.comparisonRoutes(routes, reference, profile);
  routes.forEach((e) => (e.energy = HC.consumption(e, profile)));
  const e = routes.length > 0 && routes.every((e) => e.energy.complete);
  const t = HC.rules(profile).extreme;
  routes.sort(
    routes.every((e) => e.selectionVersion === HC.VERSION && e.selectionRole)
      ? (e, t) =>
          ({ economy: 0, compromise: 1, fast: 2 })[e.selectionRole] -
          { economy: 0, compromise: 1, fast: 2 }[t.selectionRole]
      : e
        ? (e, t) => e.energy.liters - t.energy.liters
        : (e, t) => e.seconds - t.seconds,
  );
  routes = routes.slice(0, 3);
  chosen = nav
    ? Math.max(0, routes.indexOf(nav.route))
    : Math.min(chosen, Math.max(0, routes.length - 1));
  updateModeUI();
  $("routeHint").textContent = HC.rules(profile).noHighways
    ? "Sans autoroute" + (HC.rules(profile).noTolls ? " · sans péage" : "")
    : profile.name +
      (profile.useTraffic === false
        ? " · sans trafic"
        : " · trafic partiel estimé");
  $("routeCount").textContent =
    routes.length + " trajet" + (routes.length > 1 ? "s" : "");
  $("routeStatus").textContent =
    (example ? "Démonstration locale · " : "") +
    (e
      ? t
        ? "Extremiling · énergie, relief et fluidité"
        : "Éco-routage · énergie, relief et fluidité"
      : "Données incomplètes · classement suspendu") +
    " · estimation provisoire · moteur local" +
    (routes.some((e) => e.provider?.includes("secours"))
      ? " · recherche de secours"
      : "") +
    (routes.length === 1 ? " · une seule route distincte disponible" : "") +
    (routes.every((e) => e.isBaseline)
      ? " · référence seule, recherche éco incomplète"
      : "");
  $("routeCards").replaceChildren();
  renderReference();
  let a = routes.reduce((e, t) => (e.seconds < t.seconds ? e : t), routes[0]);
  routes.forEach((t, a) => {
    let n =
      t.selectionVersion === HC.VERSION
        ? t.label
        : t.isBaseline
          ? "Le plus rapide"
          : t.mode === "extreme"
            ? "Extremiling"
            : "Éco";
    t.tag = n;
    if (!e) {
      t.color = "#87938c";
      t.rank = "pending";
    }
    let o = document.createElement("button");
    o.className = "route-card rank-" + t.rank + (a === chosen ? " active" : "");
    o.setAttribute("aria-pressed", String(a === chosen));
    let i = HC.savings(t, reference, profile),
      r = HC.costBreakdown(t, profile),
      s = i.available
        ? (i.euros < -0.005 ? "−" : "+") + f(Math.abs(i.euros), 2)
        : "—",
      l = t.isBaseline
        ? "référence"
        : !i.available
          ? r.complete
            ? i.baseline && !i.baseline.complete
              ? "réf. rapide à confirmer"
              : "gain à confirmer"
            : "péages à confirmer"
          : i.euros < -0.005
            ? "surcoût total estimé"
            : "gain total estimé";
    const c = t.routingMix
      ? t.routingMix.motorwayKm > 10 && t.routingMix.mainRoadKm > 10
        ? "Autoroute + grands axes"
        : t.routingMix.motorwayKm > 10
          ? "Autoroute dominante"
          : "Grands axes dominants"
      : "";
    const u = r.complete
      ? "Total " +
        f(r.totalEuros, 2) +
        " € · péages " +
        f(r.tollEuros, 2) +
        " €"
      : "Carburant " + f(r.fuelEuros, 2) + " € · péages à confirmer";
    o.innerHTML =
      '<span class="route-symbol">' +
      HCI(t.isBaseline ? "speed" : a === 0 ? "leaf" : "route") +
      '</span><span class="route-summary"><span class="route-tag">' +
      escapeText(n) +
      '</span><span class="route-info">' +
      mins(t.seconds) +
      " · " +
      f(t.km, 0) +
      " km" +
      (t.selectionReasons?.includes("no_worthwhile_compromise_same_as_fastest")
        ? " · identique au rapide"
        : t.sharedGeometry
          ? " · parcours commun"
          : "") +
      "</span>" +
      (c ? '<span class="route-mix-line">' + escapeText(c) + "</span>" : "") +
      '<span class="route-cost-line">' +
      escapeText(u) +
      "</span>" +
      (t.traffic
        ? '<span class="route-traffic-line">' +
          escapeText(
            t.traffic.observedKm > 0
              ? "Trafic partiel · +" +
                  Math.round(t.traffic.delaySeconds / 60) +
                  " min · +" +
                  f(t.traffic.extraLiters, 2) +
                  " L"
              : "Trafic non mesuré sur ce parcours",
          ) +
          "</span>"
        : "") +
      '</span><span class="route-price"><strong class="route-saving' +
      (i.available && i.euros < -0.005 ? " over-budget" : "") +
      '">' +
      s +
      (i.available ? " <small>€</small>" : "") +
      '</strong><span class="saving-label">' +
      l +
      '</span></span><span class="route-check" aria-hidden="true">' +
      (a === chosen ? HCI("check") : "") +
      "</span>";
    o.onclick = () => select(a);
    $("routeCards").append(o);
  });
  drawMarkers();
  drawLines();
  detail();
  $("navigate").disabled = !routes.length;
  $("demo").disabled = !routes.length;
}
function drawLines() {
  lines.forEach((e) => map.removeLayer(e));
  lines = [];
  if (document.body.classList.contains("home")) return;
  routes.forEach((e, t) => {
    if (nav && t !== chosen) return;
    let a = L.polyline(e.coordinates, {
      color: t === chosen ? (nav ? "#087dff" : "#2455ff") : "#929eae",
      weight: t === chosen ? (nav ? 12 : 7) : 4,
      adaptiveWeight: !!nav,
      haloColor: nav ? "#0753b8" : "#ffffff",
      opacity: t === chosen ? 1 : 0.55,
    }).addTo(map);
    a.on("click", () => {
      if (!nav) select(t);
    });
    lines.push(a);
  });
  if (lines[chosen]) lines[chosen].bringToFront();
}
function select(e) {
  chosen = e;
  [...$("routeCards").children].forEach((t, a) => {
    t.classList.toggle("active", e === a);
    t.setAttribute("aria-pressed", String(e === a));
    let n = t.querySelector?.(".route-check");
    if (n) n.innerHTML = e === a ? HCI("check") : "";
  });
  drawLines();
  detail();
}
function detail() {
  if (!routes.length) return;
  if (routes[chosen].nativeFuel) {
    let e = routes[chosen];
    $("selectedDetail").textContent =
      "≈ " +
      f(e.energy.per100) +
      " L/100 · estimation non validée · " +
      e.diagnostic.signals +
      " feux cartographiés" +
      (e.traffic
        ? " · trafic : " +
          Math.round(e.traffic.coverage * 100) +
          " % du parcours mesuré"
        : "");
    $("elevationButton").disabled = false;
    $("elevationButton").textContent =
      "↗ D+ affiché " + Math.round(e.elevation.ascent) + " m · diagnostic";
    return;
  }
  let e = routes[chosen],
    t = HC.savings(e, reference, profile),
    a = "≈ " + f(e.energy.per100) + " L/100";
  if (t.available) {
    let t = Math.round((e.seconds - reference.route.seconds) / 60);
    if (t > 0) a += " · +" + t + " min vs habituel";
    else if (t < 0) a += " · " + -t + " min de moins vs habituel";
  }
  a +=
    " · relief net " +
    (e.energy.reliefLiters >= 0 ? "+" : "−") +
    f(Math.abs(e.energy.reliefLiters), 2) +
    " L";
  a +=
    " · " + Math.round(e.energy.estimatedStops) + " arrêts équivalents estimés";
  $("selectedDetail").textContent = a;
  $("elevationButton").disabled = !e.energy.elevationKnown;
  $("elevationButton").textContent = e.energy.elevationKnown
    ? "↗ D+ " +
      Math.round(e.elevation.ascent) +
      " m · D− " +
      Math.round(e.elevation.descent) +
      " m · détail"
    : "Relief indisponible";
}
function renderReference() {
  if (!routes.length) {
    $("referenceNote").hidden = true;
    return;
  }
  $("referenceNote").hidden = false;
  if (!reference?.route) {
    $("referenceNote").textContent =
      "Trajet rapide de référence indisponible · économies non calculées";
    return;
  }
  const e = HC.costBreakdown(reference.route, profile);
  $("referenceNote").textContent = e.complete
    ? "Réf. Le plus rapide : " +
      f(e.totalEuros, 2) +
      " € = carburant " +
      f(e.fuelEuros, 2) +
      " € + péages " +
      f(e.tollEuros, 2) +
      " €"
    : "Réf. Le plus rapide : carburant " +
      f(e.fuelEuros, 2) +
      " € · péages à confirmer";
}
async function buildReference(e, t) {
  return planner.reference(e, t, profile);
}
async function calculate() {
  if (nav) return;
  if (locatingOrigin) {
    toast("Attends la position GPS avant de comparer.");
    return;
  }
  pick = null;
  $("mapPick").hidden = true;
  clearTimeout(toastTimer);
  $("toast").hidden = true;
  let e = ++calculationSerial;
  if (!endpoints.origin || !endpoints.destination) {
    toast("Sélectionne les deux lieux dans les résultats ou sur la carte.");
    return;
  }
  if (
    HC.distance(
      [endpoints.origin.lat, endpoints.origin.lon],
      [endpoints.destination.lat, endpoints.destination.lon],
    ) < 100
  ) {
    toast("Choisis deux points séparés d’au moins 100 mètres.");
    return;
  }
  let t = { ...endpoints.origin },
    a = { ...endpoints.destination };
  [
    "origin",
    "destination",
    "swap",
    "locateOrigin",
    "settingsButton",
    "modeToggle",
  ].forEach((e) => ($(e).disabled = true));
  $("calculate").disabled = true;
  $("calculate").textContent = "Calcul…";
  document.body.classList.add("calculating");
  $("routeStatus").textContent = "Recherche des routes économes…";
  $("navigate").disabled = true;
  $("demo").disabled = true;
  $("elevationButton").disabled = true;
  try {
    let n = await planner.plan(t, a, profile, (t) => {
      if (e === calculationSerial) $("routeStatus").textContent = t;
    });
    if (e !== calculationSerial) return;
    routes = n.routes;
    reference = n.reference;
    chosen = 0;
    example = false;
    render();
    save();
    fitRoutes();
    if (n.errors.length)
      toast(
        "Certaines variantes ont été écartées. " +
          routes.length +
          " corridor" +
          (routes.length > 1 ? "s" : "") +
          " conforme" +
          (routes.length > 1 ? "s" : "") +
          " proposé" +
          (routes.length > 1 ? "s" : "") +
          ".",
      );
  } catch (t) {
    if (e !== calculationSerial) return;
    toast(t.message);
    if (routes.length) render();
    $("routeStatus").textContent =
      (routes.length ? "Le trajet précédent reste affiché. " : "") + t.message;
    if (!routes.length) {
      $("routeCount").textContent = "0 trajet";
      $("selectedDetail").textContent = "";
      $("elevationButton").textContent = "Profil indisponible";
      $("elevationButton").disabled = true;
    }
    $("navigate").disabled = !routes.length;
  } finally {
    document.body.classList.remove("calculating");
    [
      "origin",
      "destination",
      "swap",
      "locateOrigin",
      "settingsButton",
      "modeToggle",
    ].forEach((e) => ($(e).disabled = false));
    $("calculate").disabled = false;
    $("calculate").innerHTML = "Comparer <span>" + HCI("arrow") + "</span>";
    $("demo").disabled = !routes.length;
  }
}
function invalidateRoutes() {
  ++calculationSerial;
  try {
    localStorage.removeItem("hc.last");
  } catch (e) {}
  reference = null;
  $("referenceNote").hidden = true;
  if (!routes.length) return;
  routes = [];
  chosen = 0;
  lines.forEach((e) => map.removeLayer(e));
  lines = [];
  $("routeCards").replaceChildren();
  $("selectedDetail").textContent = "";
  $("routeCount").textContent = "—";
  $("navigate").disabled = true;
  $("demo").disabled = true;
  $("elevationButton").disabled = true;
  $("routeStatus").textContent = "Appuie sur Comparer pour calculer ce trajet.";
}
function closeSearch() {
  ++searchSerial;
  clearTimeout(searchTimer);
  $("results").hidden = true;
}
function searchField(e) {
  invalidateRoutes();
  clearTimeout(searchTimer);
  endpoints[e] = null;
  let t = ++searchSerial;
  let a = $(e).value.trim();
  $("results").replaceChildren();
  $("results").hidden = false;
  let n = document.createElement("button");
  n.className = "result map-choice";
  n.innerHTML =
    '<span class="result-icon">' +
    HCI("map2d") +
    '</span><span class="result-copy">Choisir ' +
    (e === "origin" ? "le départ" : "l’arrivée") +
    " sur la carte</span>";
  n.onclick = () => {
    closeSearch();
    pick = e;
    $("mapPick").hidden = false;
    $("pickText").textContent =
      "Touche la carte pour choisir " +
      (e === "origin" ? "le départ" : "la destination");
  };
  $("results").append(n);
  if (a.length < 2) return;
  let o = document.createElement("div");
  o.className = "result search-status";
  o.textContent = "Recherche…";
  $("results").append(o);
  searchTimer = setTimeout(async () => {
    try {
      let n = await request("search", { q: a });
      if (t !== searchSerial) return;
      o.remove();
      if (!n.features?.length) {
        let e = document.createElement("div");
        e.className = "result";
        e.textContent =
          "Aucun lieu trouvé. Essaie une ville ou choisis sur la carte.";
        $("results").append(e);
      }
      for (let t of n.features || []) {
        let a = t.properties,
          n = t.geometry.coordinates;
        let o =
          a.label ||
          [
            a.name || a.street || a.city,
            a.housenumber,
            a.city,
            a.state,
            a.country,
          ]
            .filter((e, t, a) => e && a.indexOf(e) === t)
            .join(", ");
        let i = document.createElement("button");
        i.className = "result";
        i.innerHTML =
          '<span class="result-icon">' +
          HCI("pin") +
          '</span><span class="result-copy">' +
          escapeText(o) +
          '</span><span class="result-tail">' +
          HCI("chevron") +
          "</span>";
        i.onclick = () => {
          endpoints[e] = { lat: n[1], lon: n[0], label: o };
          $(e).value = o;
          closeSearch();
          drawMarkers();
          map.setView([n[1], n[0]], 13);
        };
        $("results").append(i);
      }
    } catch (e) {
      if (t === searchSerial) {
        o.remove();
        let e = document.createElement("div");
        e.className = "result";
        e.textContent =
          "Recherche indisponible : choisis un point sur la carte.";
        $("results").append(e);
      }
    }
  }, 600);
}
$("origin").oninput = () => searchField("origin");
$("destination").oninput = () => searchField("destination");
$("origin").onfocus = () => {
  if (!$("origin").value) searchField("origin");
};
$("destination").onfocus = () => {
  if (!$("destination").value) searchField("destination");
};
map.on("click", (e) => {
  if (!pick) {
    closeSearch();
    return;
  }
  let t = pick,
    a = f(e.latlng.lat, 5) + ", " + f(e.latlng.lng, 5);
  invalidateRoutes();
  endpoints[t] = { lat: e.latlng.lat, lon: e.latlng.lng, label: a };
  $(t).value = a;
  pick = null;
  $("mapPick").hidden = true;
  drawMarkers();
});
$("cancelPick").onclick = () => {
  pick = null;
  $("mapPick").hidden = true;
};
$("swap").onclick = () => {
  if (nav) return;
  invalidateRoutes();
  closeSearch();
  [endpoints.origin, endpoints.destination] = [
    endpoints.destination,
    endpoints.origin,
  ];
  [$("origin").value, $("destination").value] = [
    $("destination").value,
    $("origin").value,
  ];
  drawMarkers();
};
$("calculate").onclick = () => {
  closeSearch();
  $("origin").blur();
  $("destination").blur();
  calculate();
};
$("fit").onclick = () => {
  if (nav) {
    nav.follow = false;
    map.setBearing(0);
    map.fitBounds(L.latLngBounds(nav.route.coordinates), {
      paddingTopLeft: [30, $("navTop").getBoundingClientRect().bottom + 15],
      paddingBottomRight: [
        65,
        $("navBottom").getBoundingClientRect().height + 20,
      ],
    });
  } else fitRoutes();
};
function startGps() {
  if (N) N.startGps();
  else if (navigator.geolocation)
    navigator.geolocation.watchPosition(
      (e) =>
        onPosition({
          lat: e.coords.latitude,
          lon: e.coords.longitude,
          accuracy: e.coords.accuracy,
          speed: e.coords.speed == null ? null : e.coords.speed * 3.6,
          time: e.timestamp,
        }),
      (e) => onGpsError(e.message),
      { enableHighAccuracy: true, maximumAge: 0, timeout: 2e4 },
    );
}
let locatingOrigin = false;
$("locateOrigin").onclick = () => {
  invalidateRoutes();
  locatingOrigin = true;
  toast("Recherche de ta position GPS…");
  startGps();
  if (gps && Date.now() - gps.time < 15e3 && gps.accuracy <= 100) {
    endpoints.origin = { lat: gps.lat, lon: gps.lon, label: "Ma position" };
    $("origin").value = "Ma position";
    locatingOrigin = false;
    drawMarkers();
  }
};
$("recenter").onclick = () => {
  let e = nav?.lastPosition || gps;
  if (e)
    if (nav) {
      nav.follow = true;
      nav.manualZoom = null;
      nav.cameraZoom = null;
      nav.camera = new HCNavCamera();
      followCamera(nav.motion.sample(performance.now()) || e, null);
    } else centerPosition(e, 14);
  else {
    toast("Recherche du signal GPS…");
    startGps();
  }
};
function centerPosition(e, t) {
  map.setView([e.lat, e.lon], t);
  if (document.body.classList.contains("home")) {
    const e = map.getSize().y,
      t = 90,
      a = e - $("homePanel").getBoundingClientRect().height,
      n = t + Math.max(100, a - t) * 0.5;
    map.panBy([0, e / 2 - n], { animate: false });
  }
}
function turnSymbol(e) {
  const t = e.type;
  let a = "M12 21V3m-6 6 6-6 6 6";
  if ([12, 13].includes(t)) a = "M18 21V9a6 6 0 0 0-12 0v5m-4-4 4 4 4-4";
  else if ([9, 10, 11, 18, 20, 23].includes(t))
    a = "M6 21V10a4 4 0 0 1 4-4h10m-5-5 5 5-5 5";
  else if ([14, 15, 16, 19, 21, 24].includes(t))
    a = "M18 21V10a4 4 0 0 0-4-4H4m5-5L4 6l5 5";
  else if ([26, 27].includes(t)) a = "M12 21v-5a6 6 0 1 1 6-6h4m-4-4 4 4-4 4";
  else if ([4, 5, 6].includes(t)) return HCI("flag");
  return (
    '<svg viewBox="-1 -1 26 26" fill="none" stroke="currentColor" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round"><path d="' +
    a +
    '"/></svg>'
  );
}
function updateSpeedLimit(e = null, t = null) {
  const a = nav && !nav.arrived ? HCSpeedLimit.at(nav.route, e, t) : null,
    n = $("speedLimit");
  n.hidden = a == null;
  if (a != null) {
    n.textContent = String(a);
    n.setAttribute(
      "aria-label",
      "Limitation cartographiée : " + a + " kilomètres par heure",
    );
  }
}
function updateNavigationRoad() {
  if (!nav) return;
  nav.currentRoad = null;
  const e = nav.lastPosition;
  if (
    !e ||
    e.accuracy > 50 ||
    Date.now() - e.time > 15e3 ||
    !map.currentRoadAt
  ) {
    $("navRoad").hidden = true;
    return;
  }
  const t = map.currentRoadAt(
    [e.lat, e.lon],
    nav.motion.sample(performance.now())?.heading,
  );
  if (!t) {
    $("navRoad").hidden = true;
    return;
  }
  nav.currentRoad = t;
  $("navRoadRef").textContent = t.ref;
  $("navRoadRef").hidden = !t.ref;
  $("navRoadName").textContent = t.name || "Sur cette route";
  $("navRoad").hidden = false;
}
function updateNavigationInstruction(e, t, a) {
  if (!nav) return;
  const n = t > (nav.cruiseStep === a ? 4e3 : 5e3);
  nav.cruiseStep = n ? a : null;
  $("turnIcon").innerHTML = turnSymbol(n ? { type: 8 } : e);
  const o = nav.currentRoad,
    i = String(o?.ref || "").trim(),
    r = String(o?.name || "").trim();
  $("navTop").classList.toggle("cruise-instruction", n);
  $("turnDistance").textContent = n
    ? "Continue" + (i ? " sur " + i : r ? " sur " + r : "")
    : meters(t);
  $("instruction").textContent = n
    ? "Pendant " + meters(t) + (i || r ? "." : " sur le tracé.")
    : e.instruction || "Continue sur le tracé.";
}
function playVoice(e, t = false) {
  if (e && (t || profile.voice)) return HCGuidanceVoice.play(e, N);
  return false;
}
function speak(e) {
  playVoice(HCGuidanceVoice.status(e));
}
function startNavigation(e) {
  if (!routes.length) return;
  trace = HCRecorder.create(routes[chosen], e, profile);
  persistTrace();
  closeSearch();
  pick = null;
  $("mapPick").hidden = true;
  nav = {
    route: routes[chosen],
    demo: e,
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
  document.body.classList.remove("home");
  document.body.classList.add("navigation");
  nav.motion = new HCNavMotion(nav.route);
  nav.rerouting = new HCReroute();
  nav.rerouteProfile = { ...profile };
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
  if (map.setPitch) map.setPitch(55, true);
  startNavAnimation();
  $("navTip").textContent = nav.route.plan?.extreme
    ? "Objectif 60–70 km/h sur les routes adaptées, toujours dans la limite locale."
    : "Une conduite régulière évite les relances inutiles.";
  $("navTop").hidden = false;
  $("navBottom").hidden = false;
  $("navSpeedBubble").hidden = false;
  updateSpeedLimit();
  $("navRoad").hidden = true;
  $("navDriveMode").textContent = nav.route.isBaseline
    ? "Rapide"
    : nav.route.plan?.extreme
      ? "Extremiling"
      : nav.route.mode === "compromise"
        ? "Compromis"
        : "Éco";
  $("turnIcon").innerHTML = turnSymbol({ type: 8 });
  $("navWarning").hidden = true;
  drawLines();
  $("heading").innerHTML = HCI(nav.headingUp ? "nav" : "north");
  if (N) N.keepAwake(true);
  $("voice").innerHTML = HCI(profile.voice ? "sound" : "muted");
  $("navMode").textContent = e ? "DÉMO · POSITION SIMULÉE" : "GPS · EN ATTENTE";
  $("speed").textContent = "—";
  $("navTop").classList.remove("cruise-instruction");
  $("turnDistance").textContent = "—";
  $("instruction").textContent = "En attente de ta position…";
  updateMetrics(0);
  map.setView(nav.route.coordinates[0], 16, { animate: false });
  if (e) {
    speak("Mode démonstration. La position est simulée.");
    let e = 0;
    nav.timer = setInterval(() => {
      if (!nav) return;
      e +=
        (Math.min(
          nav.route.plan?.extreme ? 65 : 90,
          (nav.route.km / nav.route.seconds) * 3600,
        ) /
          3.6) *
        0.9;
      let t = nav.route.cumulative,
        a = t.findIndex((t) => t >= e);
      if (a < 1) a = t.length - 1;
      let n = HC.pointAt(nav.route, e);
      positionForNav(
        {
          lat: n[0],
          lon: n[1],
          accuracy: 3,
          speed: Math.min(
            nav.route.plan?.extreme ? 65 : 90,
            (nav.route.km / nav.route.seconds) * 3600,
          ),
          time: Date.now(),
        },
        true,
      );
      if (e >= t.at(-1)) clearInterval(nav.timer);
    }, 900);
  } else {
    startGps();
    scheduleNavigationTraffic(nav, 2e3);
    nav.timer = setInterval(() => {
      if (nav && !nav.demo && Date.now() - nav.lastGps > 18e3) {
        $("navMode").textContent = "GPS · SIGNAL PERDU";
        $("speed").textContent = "—";
        warning("Signal GPS absent. Les distances ne sont plus actualisées.");
      }
    }, 3e3);
  }
}
async function recalculateNavigation(e, t = false) {
  const a = nav;
  if (!a || a.demo || a.arrived || a.rerouting.busy) return;
  a.rerouting.begin();
  HCGuidanceVoice.stop(N);
  $("turnDistance").textContent = "Recalcul…";
  $("instruction").textContent = "Recherche depuis ta position actuelle";
  warning("Recalcul en cours · continue de suivre la route en sécurité.");
  const n = { lat: e.lat, lon: e.lon, label: "Ma position" },
    o = { ...a.destination },
    i = a.motion.sample(performance.now())?.heading;
  let r = false;
  try {
    const e = await planner.reroute(
      n,
      o,
      a.rerouteProfile,
      !!a.route.isBaseline,
      i,
      a.route.mode,
      a.route.routingStrategy,
    );
    if (nav !== a || a.arrived || (!t && !a.offRoute)) return;
    const s = a.lastPosition;
    if (!s || s.accuracy > 30 || Date.now() - s.time > 6e3)
      throw Error(
        "En attente d’une position GPS précise pour reprendre le guidage.",
      );
    const l = new HCNavMotion(e),
      c = l.match(s);
    if (!c)
      throw Error(
        "Tu as continué à avancer : le recalcul repartira de ta nouvelle position.",
      );
    l.push(s, c, performance.now());
    a.completedKm += a.progress / 1e3;
    a.route = e;
    a.camera = new HCNavCamera();
    a.motion = l;
    a.progress = c.progress;
    a.last = c.index;
    a.lastMatch = c;
    updateSpeedLimit(s, c);
    a.step = 0;
    a.cruiseStep = null;
    a.currentRoad = null;
    a.announced = new Set();
    a.offRoute = false;
    a.bilanGain = { available: false };
    a.rerouted = true;
    a.trafficEstimate = e.traffic || null;
    $("navTrafficNotice").hidden = true;
    e.energy = HC.consumption(e, a.rerouteProfile);
    e.rank = e.isBaseline ? "red" : "green";
    e.selectionVersion = HC.VERSION;
    routes = [e];
    chosen = 0;
    reference = null;
    endpoints.origin = n;
    endpoints.destination = o;
    $("origin").value = "Ma position";
    if (trace) {
      trace.events.push({
        type: "reroute",
        time: Date.now(),
        from: n,
        km: e.km,
        litersEstimated: e.energy?.liters,
        reason: t ? "traffic_requested" : "off_route",
      });
      persistTrace();
    }
    drawMarkers();
    drawLines();
    save();
    warning("");
    updateMetrics(c.progress);
    $("turnDistance").textContent = "Trajet actualisé";
    $("instruction").textContent = "Suis le nouveau tracé.";
    speak("Itinéraire recalculé.");
    r = true;
  } catch (e) {
    if (nav === a && !a.arrived && (t || a.offRoute)) {
      warning(
        e.message +
          (t
            ? " Le trajet actuel reste conservé."
            : " Nouvelle tentative automatique."),
      );
      $("turnDistance").textContent = "Recalcul en attente";
      $("instruction").textContent =
        "Ta position reste suivie. Vérifie la route devant toi.";
    }
  } finally {
    a.rerouting.finish(performance.now(), r);
    if (t) {
      $("trafficRecalculate").disabled = false;
      $("navTrafficRecalculate").disabled = false;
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
  $("navTrafficNotice").hidden = true;
  nav = null;
  if (map.setNavigationMode) map.setNavigationMode(false);
  map.setBearing(0);
  if (N) {
    N.stopGps();
    N.keepAwake(false);
  }
  document.body.classList.remove("navigation");
  drawMarkers();
  drawLines();
  $("navTop").hidden = true;
  $("navBottom").hidden = true;
  $("navSpeedBubble").hidden = true;
  updateSpeedLimit();
  $("navRoad").hidden = true;
  $("navOptions").close();
  $("stepsDialog").close();
  if (routes.length) render();
  fitRoutes();
}
function warning(e) {
  $("navWarning").textContent = e;
  $("navWarning").hidden = !e;
}
function updateMetrics(e) {
  let t = nav.route,
    a = t.cumulative.at(-1),
    n = Math.max(0, 1 - e / Math.max(1, a)),
    o = nav.trafficEstimate || t.traffic,
    i = t.originalSeconds || t.seconds,
    r = i * n;
  if (o && window.HCTrafficEngine)
    r =
      Math.max(0, o.baseSeconds - HCTrafficEngine.baseTimeAt(t, e)) +
      (o.sections || []).reduce(
        (t, a) =>
          t +
          a.delaySeconds *
            Math.max(0, Math.min(1, (a.to - e) / Math.max(1, a.to - a.from))),
        0,
      );
  $("remainingTime").textContent = o?.closedAhead
    ? "Fermeture signalée"
    : mins(r);
  $("remainingKm").textContent = f(t.km * n) + " km";
  let s = new Date(Date.now() + r * 1e3);
  $("arrival").textContent = o?.closedAhead
    ? "À vérifier"
    : s.toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" }) +
      (nav.demo ? " · démo" : "");
}
function scheduleNavigationTraffic(e, t = 18e4) {
  clearTimeout(e.trafficTimer);
  if (
    nav === e &&
    !e.demo &&
    !e.arrived &&
    !e.trafficPaused &&
    profile.useTraffic !== false
  )
    e.trafficTimer = setTimeout(() => checkNavigationTraffic(e), t);
}
async function checkNavigationTraffic(e = nav) {
  if (
    !e ||
    nav !== e ||
    e.demo ||
    e.arrived ||
    e.trafficPaused ||
    !trafficService
  )
    return;
  try {
    const t = e.lastPosition;
    if (!t || t.accuracy > 40 || Date.now() - t.time > 15e3 || e.rerouting.busy)
      return;
    await trafficService.refresh([e.route], e.progress, 6);
    if (nav !== e || e.arrived || e.trafficPaused) return;
    const a = trafficService.estimate(e.route, e.rerouteProfile, e.progress);
    e.trafficEstimate = a;
    updateMetrics(e.progress);
    const n = a.delaySeconds - (e.trafficNoticeDelay || 0);
    if (
      (a.closedAhead || Math.abs(n) >= 90) &&
      Date.now() - (e.trafficDismissedAt || 0) > 6e5
    ) {
      $("navTrafficMessage").textContent = a.closedAhead
        ? "Fermeture signalée devant toi"
        : n > 0
          ? "Trafic plus chargé · environ +" +
            Math.max(1, Math.round(n / 60)) +
            " min"
          : "Trafic en amélioration · environ " +
            Math.max(1, Math.round(-n / 60)) +
            " min de moins";
      $("navTrafficNotice").hidden = false;
      e.trafficNoticeDelay = a.delaySeconds;
    }
  } finally {
    scheduleNavigationTraffic(e);
  }
}
function recalculateForTraffic() {
  const e = nav,
    t = e?.lastPosition;
  if (!e || e.demo || e.rerouting.busy) return;
  if (!t || t.accuracy > 30 || Date.now() - t.time > 15e3) {
    toast("Attends une position GPS récente et précise pour recalculer.");
    return;
  }
  $("navOptions").close();
  $("trafficRecalculate").disabled = true;
  $("navTrafficRecalculate").disabled = true;
  recalculateNavigation(t, true);
}
$("navTrafficRecalculate").onclick = recalculateForTraffic;
$("trafficRecalculate").onclick = recalculateForTraffic;
$("navTrafficDismiss").onclick = () => {
  $("navTrafficNotice").hidden = true;
  if (nav) nav.trafficDismissedAt = Date.now();
};
$("trafficRoutingEnabled").checked = profile.useTraffic !== false;
$("trafficRoutingEnabled").onchange = () => {
  profile.useTraffic = $("trafficRoutingEnabled").checked;
  save();
  if (nav)
    if (profile.useTraffic) scheduleNavigationTraffic(nav, 0);
    else {
      clearTimeout(nav.trafficTimer);
      nav.trafficEstimate = null;
      $("navTrafficNotice").hidden = true;
    }
  toast("Préférence enregistrée. Les nouveaux calculs utiliseront ce choix.");
};
window.onPosition = (e) => {
  if (nav && !nav.demo) recordPosition(e);
  gps = e;
  if (locatingOrigin && e.accuracy <= 100) {
    endpoints.origin = { lat: e.lat, lon: e.lon, label: "Ma position" };
    $("origin").value = "Ma position";
    locatingOrigin = false;
    drawMarkers();
    map.setView([e.lat, e.lon], 14);
    toast("Départ défini sur ta position.");
  }
  if (nav && !nav.demo) positionForNav(e, false);
  else if (!nav) showUser(e);
};
function showUser(e) {
  if (!userMarker)
    userMarker = L.marker([e.lat, e.lon], {
      rotateWithView: true,
      icon: L.divIcon({
        className: "vehicle-marker",
        html: '<svg viewBox="0 0 60 64" aria-label="Position sur la route"><path d="M30 11 L52 47 Q55 53 49 53 L30 47 L11 53 Q5 53 8 47Z" fill="#1555a2" stroke="#d4e2ef" stroke-width="1" stroke-linejoin="round"/><path d="M30 6 Q32 6 34 10 L52 42 Q55 48 49 48 L30 42 L11 48 Q5 48 8 42 L26 10 Q28 6 30 6Z" fill="#1689ff" stroke="#ffffff" stroke-width="2.2" stroke-linejoin="round"/><path d="M30 8 L30 41 L10 46Z" fill="#39b9ff"/><path d="M30 8 L50 43" fill="none" stroke="#9bddff" stroke-width="1" stroke-linecap="round"/></svg>',
        iconSize: [60, 64],
        iconAnchor: [30, 32],
      }),
    }).addTo(map);
  else userMarker.setLatLng([e.lat, e.lon]);
  if (!nav && Number.isFinite(e.bearing) && e.speed >= 8 && e.accuracy <= 35)
    userMarker.setRotation((e.bearing * Math.PI) / 180);
  if (nav) {
    if (accuracyCircle) {
      map.removeLayer(accuracyCircle);
      accuracyCircle = null;
    }
    return;
  }
  if (!accuracyCircle)
    accuracyCircle = L.circle([e.lat, e.lon], {
      radius: Math.min(e.accuracy, 500),
      color: "#2455ff",
      weight: 1,
      fillOpacity: 0.08,
    }).addTo(map);
  else
    accuracyCircle
      .setLatLng([e.lat, e.lon])
      .setRadius(Math.min(e.accuracy, 500));
}
function startNavAnimation() {
  const e = nav;
  function t(a) {
    if (nav !== e) return;
    const n = e.motion.sample(a);
    if (!e.demo && Date.now() - e.lastGps > 6e3 && !$("speedLimit").hidden)
      $("speedLimit").hidden = true;
    if (n) {
      showUser(n);
      userMarker.setRotation((n.heading * Math.PI) / 180);
      if (e.follow) followCamera(n, null, a);
    }
    e.frame = requestAnimationFrame(t);
  }
  e.frame = requestAnimationFrame(t);
}
function positionForNav(e, t) {
  if (t) recordPosition(e);
  if (!nav || nav.arrived) return;
  if (nav.motion.lastFixTime && e.time && e.time <= nav.motion.lastFixTime)
    return;
  nav.lastGps = Date.now();
  nav.lastPosition = e;
  $("navMode").textContent = t
    ? "DÉMO · POSITION SIMULÉE"
    : "GPS · ±" + Math.round(e.accuracy) + " m";
  $("speed").textContent = e.speed == null ? "—" : Math.round(e.speed);
  updateNavigationRoad();
  if (!t && e.accuracy > 50) {
    nav.rerouting.observe(e, false, performance.now());
    updateSpeedLimit();
    warning("Position imprécise. Le guidage attend un meilleur signal GPS.");
    return;
  }
  let a = nav.route,
    n = nav.motion.match(e);
  updateSpeedLimit(e, n);
  if (!n) {
    const a = performance.now(),
      n = nav.motion.rawHeading(e, nav.motion.sample(a));
    nav.roadMatch = map.roadMatch?.(e, n, nav.roadMatch) || null;
    nav.motion.push(e, null, a, nav.roadMatch);
    const o = !t && nav.rerouting.observe(e, false, a);
    nav.offRoute = nav.rerouting.confirmed || nav.rerouting.busy;
    if (nav.offRoute) {
      warning(
        nav.rerouting.busy
          ? "Recalcul en cours depuis ta position…"
          : "Itinéraire quitté · recherche du nouveau trajet…",
      );
      $("turnDistance").textContent = nav.rerouting.busy
        ? "Recalcul…"
        : "Trajet à actualiser";
      $("instruction").textContent = "Continue de suivre la route en sécurité.";
    } else warning("");
    if (o) recalculateNavigation(e);
    return;
  }
  nav.rerouting.observe(e, true, performance.now());
  nav.offRoute = false;
  nav.roadMatch = null;
  warning("");
  nav.last = n.index;
  nav.progress = n.progress;
  updateMetrics(n.progress);
  nav.lastMatch = n;
  nav.motion.push(e, n, performance.now());
  let o = a.cumulative.at(-1);
  if (
    o - n.progress < 45 &&
    HC.distance([e.lat, e.lon], a.coordinates.at(-1)) < 65
  ) {
    nav.arrived = true;
    updateSpeedLimit();
    if (trace) {
      trace.finishedAt = new Date().toISOString();
      persistTrace();
    }
    clearInterval(nav.timer);
    $("turnIcon").innerHTML = HCI("flag");
    $("turnDistance").textContent = "Arrivée";
    $("instruction").textContent = "Tu es à destination.";
    $("remainingTime").textContent = "0 min";
    $("remainingKm").textContent = "0 km";
    speak("Vous êtes arrivé à destination.");
    if (N) {
      N.stopGps();
      N.keepAwake(false);
    }
    return;
  }
  let i = 0;
  for (let e = 0; e < a.steps.length; e++)
    if (a.cumulative[a.steps[e].begin] <= n.progress + 8) i = e;
    else break;
  let r = Math.min(i + 1, a.steps.length - 1),
    s = a.steps[r];
  let l = Math.max(0, a.cumulative[s.begin] - n.progress);
  nav.step = r;
  updateNavigationInstruction(s, l, r);
  if (profile.voice) {
    const t = HCGuidanceVoice.cue(s, l, e.speed, r, nav.announced);
    if (t) playVoice(t.id);
  }
}
window.onGpsError = (e) => {
  toast(e);
  if (nav && !nav.demo) warning(e);
};
window.onVoiceError = () =>
  toast("Annonce audio indisponible. Le guidage visuel reste actif.");
window.onBackground = () => {
  HCGuidanceVoice.stop(N);
  if (trace && nav) {
    trace.events.push({ type: "background", time: Date.now() });
    persistTrace();
  }
  if (nav && nav.demo) {
    stopNavigation();
    toast("Démo arrêtée pendant que l’app était en arrière-plan.");
  } else if (nav) {
    $("navMode").textContent = "GPS · REPRISE EN ATTENTE";
    nav.lastGps = 0;
  }
};
function beginNavZoom() {
  if (!nav || nav.zooming) return;
  nav.zooming = true;
  nav.resumeAfterZoom = nav.follow;
  nav.follow = false;
}
function endNavZoom() {
  if (!nav || !nav.zooming) return;
  nav.manualZoom = map.getZoom ? map.getZoom() : nav.cameraZoom;
  nav.cameraZoom = nav.manualZoom;
  nav.zooming = false;
  nav.follow = nav.resumeAfterZoom;
  nav.cameraTime = null;
}
map.on("touchstart", (e) => {
  if ((e?.originalEvent?.touches?.length || e?.points?.length || 0) >= 2)
    beginNavZoom();
});
map.on("wheel", () => beginNavZoom());
map.on("dragstart", () => {
  if (nav && !nav.zooming) nav.follow = false;
});
map.on("zoomstart", (e) => {
  if (nav && e?.originalEvent) beginNavZoom();
});
map.on("zoomend", endNavZoom);
map.on("touchend", (e) => {
  if (
    nav?.zooming &&
    !e?.originalEvent?.touches?.length &&
    !map.m?.isZooming?.()
  )
    endNavZoom();
});
$("navigate").onclick = () => startNavigation(false);
$("demo").onclick = () => startNavigation(true);
$("stopNav").onclick = stopNavigation;
$("voice").onclick = () => {
  profile.voice = !profile.voice;
  $("voice").innerHTML = HCI(profile.voice ? "sound" : "muted");
  HCGuidanceVoice.stop(N);
  save();
};
$("voicePreview").onclick = () => playVoice("preview", true);
$("stepsButton").onclick = () => {
  $("stepsList").innerHTML = nav.route.steps
    .map(
      (e, t) =>
        '<div class="step-item"><span class="step-index">' +
        (t + 1) +
        "</span><div>" +
        escapeText(e.instruction) +
        "<small>" +
        f(e.length, 2) +
        " km</small></div></div>",
    )
    .join("");
  $("stepsDialog").showModal();
};
$("settingsButton").onclick = () => {
  $("vehicleName").value = profile.name;
  $("baseConsumption").value = profile.base;
  $("fuelPrice").value = profile.price;
  $("vehicleMass").value = profile.mass;
  $("referenceMass").value = profile.calibrationMass;
  $("tollClass").value = String(profile.tollClass || 1);
  $("avoidTolls").checked = profile.noTolls;
  $("avoidHighways").checked = profile.noHighways;
  $("extremeOption").checked = profile.extreme;
  syncOptionControls();
  closeSearch();
  $("settings").showModal();
};
$("profileForm").onsubmit = (e) => {
  e.preventDefault();
  let t = {
    ...profile,
    name: $("vehicleName").value.trim(),
    base: Number($("baseConsumption").value),
    price: Number($("fuelPrice").value),
    tollClass: Number($("tollClass").value),
    mass: Number($("vehicleMass").value),
    calibrationMass: Number($("referenceMass").value),
    extreme: $("extremeOption").checked,
  };
  t.noHighways = t.extreme ? profile.noHighways : $("avoidHighways").checked;
  t.noTolls = $("avoidTolls").checked;
  let a = HC.calibratedEfficiency(t);
  if (!Number.isFinite(a) || a <= 0 || a >= 0.55) {
    toast(
      "Consommation de référence incompatible avec les paramètres physiques. Vérifie la valeur et la masse lors de la mesure.",
    );
    return;
  }
  if (nav) stopNavigation();
  let n = HC.rules(profile).key !== HC.rules(t).key;
  profile = t;
  if (n) invalidateRoutes();
  else {
    chosen = 0;
    render();
  }
  updateModeUI();
  save();
  $("settings").close();
  if (n)
    toast(
      "Options enregistrées. Appuie sur Comparer pour recalculer un trajet conforme.",
    );
};
$("model").onclick = () => $("info").showModal();
document
  .querySelectorAll("[data-close]")
  .forEach((e) => (e.onclick = () => $(e.dataset.close).close()));
window.handleBack = () => {
  let e = [...document.querySelectorAll("dialog")].find((e) => e.open);
  if (e) {
    e.close();
    return;
  }
  if (nav) {
    stopNavigation();
    return;
  }
  closeSearch();
  pick = null;
  $("mapPick").hidden = true;
};
async function init() {
  try {
    let e = N
      ? (await request("planLoad", {})).plan
      : JSON.parse(localStorage.getItem("hc.last") || "null");
    if (e?.endpoints?.origin && e?.endpoints?.destination) {
      endpoints = e.endpoints;
      example = !!e.example;
      if (
        e.modelVersion === HC.VERSION &&
        e.planKey === HC.rules(profile).key
      ) {
        routes = e.routes || [];
        reference = e.reference || null;
        for (const e of [
          ...routes,
          ...(reference?.route ? [reference.route] : []),
        ])
          if (
            e.traffic &&
            (profile.useTraffic === false ||
              Date.now() - e.traffic.updatedAt > 9e5)
          ) {
            e.seconds = e.originalSeconds || e.traffic.baseSeconds;
            e.traffic = null;
          }
      }
    } else example = false;
    $("origin").value = endpoints.origin.label;
    $("destination").value = endpoints.destination.label;
    routes = routes.filter(
      (e) => HC.allowed(e, profile) && HC.consumption(e, profile).complete,
    );
    render();
    if (!routes.length)
      $("routeStatus").textContent =
        "Nouveau moteur prêt. Appuie sur Comparer pour chercher les corridors économes.";
    setTimeout(() => {
      if (!nav) fitRoutes();
    }, 250);
  } catch (e) {
    toast("Choisis un départ et une arrivée, puis Comparer.");
    $("routeStatus").textContent = "Appuie sur Comparer pour commencer.";
  }
}
function updateModeUI() {
  let e = !!profile.extreme;
  $("modeToggle").innerHTML =
    HCI("leaf") + "<span>" + (e ? "Extremiling · 70" : "Éco") + "</span>";
  $("modeToggle").classList.toggle("extreme", e);
  document.body.classList.toggle("extremiling", e);
}
function syncOptionControls() {
  const e = $("extremeOption").checked;
  if (e) $("avoidHighways").checked = true;
  $("avoidHighways").disabled = e;
  $("avoidTolls").disabled = false;
}
$("extremeOption").onchange = () => {
  if (!$("extremeOption").checked)
    $("avoidHighways").checked = profile.noHighways;
  syncOptionControls();
};
$("avoidHighways").onchange = syncOptionControls;
$("modeToggle").onclick = () => {
  if (nav || $("calculate").disabled) return;
  profile.extreme = !profile.extreme;
  invalidateRoutes();
  save();
  updateModeUI();
  toast(
    profile.extreme
      ? "Extremiling : maximum 70 km/h sur axes adaptés, sans autoroute. Appuie sur Comparer."
      : "Mode Éco activé. Appuie sur Comparer.",
  );
};
function directionFor(e, t) {
  if (Number.isFinite(e.heading)) return e.heading;
  if (t && nav) return nav.motion.pose(t.progress).heading;
  return nav?.heading || 0;
}
function updateVehicleDirection(e, t) {
  if (userMarker) userMarker.setRotation((directionFor(e, t) * Math.PI) / 180);
}
function followCamera(e, t, a = performance.now()) {
  if (!nav || !nav.follow) return;
  const n = t ? nav.motion.pose(t.progress) : e,
    o = nav.headingUp ? directionFor(n, t) : 0;
  const i = nav.cameraTime == null ? 1e3 : Math.min(100, a - nav.cameraTime);
  nav.cameraTime = a;
  if (nav.heading == null) nav.heading = o;
  else
    nav.heading =
      (nav.heading +
        HC.angleDelta(nav.heading, o) * (1 - Math.exp(-i / 180)) +
        360) %
      360;
  const r = $("navTop").getBoundingClientRect().bottom + 8,
    s = $("navBottom").getBoundingClientRect().top - 75,
    l = Math.max(160, s - r),
    c = map.getSize();
  const u = nav.camera.update({
    route: nav.route,
    progress: n.snapped ? n.progress : nav.progress,
    speed: nav.lastPosition?.speed,
    offRoute: nav.offRoute || !n.snapped,
    latitude: n.lat,
    width: c.x || innerWidth,
    height: l,
    manualZoom: nav.manualZoom,
    now: a,
  });
  nav.cameraZoom = u.zoom;
  const d = {
    top: r + l * 0.8,
    bottom: Math.max(0, c.y - s),
    left: 0,
    right: 0,
  };
  if (map.setNavView)
    map.setNavView([n.lat, n.lon], u.zoom, nav.heading, d, u.pitch);
  else {
    map.setBearing(-nav.heading);
    map.setView([n.lat, n.lon], u.zoom, { animate: false });
    map.panBy([0, c.y / 2 - (r + l * 0.9)], { animate: false });
  }
}
$("heading").onclick = () => {
  if (!nav) {
    map.setBearing(0);
    return;
  }
  nav.headingUp = !nav.headingUp;
  profile.headingUp = nav.headingUp;
  nav.heading = null;
  nav.follow = true;
  $("heading").innerHTML = HCI(nav.headingUp ? "nav" : "north");
  if (nav.lastPosition)
    followCamera(
      nav.motion.sample(performance.now()) || nav.lastPosition,
      null,
    );
  else map.setBearing(0);
  save();
};
$("elevationButton").onclick = () => {
  let e = routes[chosen],
    t = e.elevation;
  if (e.nativeFuel) {
    showDiagnostic();
    return;
  }
  if (t?.status !== "ready") return;
  $("elevationSummary").innerHTML =
    "<div><strong>" +
    Math.round(t.ascent) +
    " m</strong><small>Dénivelé positif</small></div><div><strong>" +
    Math.round(t.descent) +
    " m</strong><small>Dénivelé négatif</small></div><div><strong>" +
    Math.round(t.max) +
    " m</strong><small>Altitude max.</small></div>";
  let a = 340,
    n = 135,
    o = 10,
    i = Math.max(20, t.max - t.min),
    r = t.samples.at(-1).distance;
  let s = t.samples.map((e) => [
    o + (e.distance / r) * (a - 2 * o),
    n - o - ((e.height - t.min) / i) * (n - 2 * o),
  ]);
  let l = s
    .map((e, t) => (t ? "L" : "M") + e.map((e) => e.toFixed(1)).join(","))
    .join(" ");
  $("elevationChart").innerHTML =
    '<svg viewBox="0 0 ' +
    a +
    " " +
    n +
    '" role="img" aria-label="Profil d’altitude du trajet"><path d="' +
    l +
    " L " +
    (a - o) +
    "," +
    (n - o) +
    " L " +
    o +
    "," +
    (n - o) +
    ' Z" fill="#e0edcc"/><path d="' +
    l +
    '" fill="none" stroke="#218267" stroke-width="2"/></svg><div class="chart-labels"><span>0 km · ' +
    Math.round(t.min) +
    " m min.</span><span>" +
    f(e.km) +
    " km</span></div>";
  $("elevationImpact").textContent =
    "Relief net : " +
    (e.energy.reliefLiters >= 0 ? "+" : "−") +
    f(Math.abs(e.energy.reliefLiters), 2) +
    " L par rapport à la même route aplatie. " +
    (e.energy.reliefLiters > 0
      ? "Cela équivaut à environ " +
        f(e.energy.reliefLiters / (e.energy.flatLiters / e.km), 1) +
        " km supplémentaires sur le plat. "
      : "") +
    "Montées à plus de 4 % ≈ " +
    f(e.energy.steepKm) +
    " km. Ville ≈ " +
    f(e.roads.urbanKm) +
    " km ; " +
    Math.round(e.energy.estimatedStops) +
    " arrêts équivalents estimés. Petites routes ≈ " +
    f(e.roads.smallKm) +
    " km ; secteurs sinueux ≈ " +
    f(e.energy.curvyKm) +
    " km. Échantillons tous les " +
    t.spacing +
    " m environ. Sensibilité aux arrêts : " +
    f(e.energy.range[0]) +
    "–" +
    f(e.energy.range[1]) +
    " L, hors autres incertitudes.";
  $("elevationDialog").showModal();
};
const measureOverlays = () => {
  const e = nav
    ? $("navBottom")
    : document.body.classList.contains("home")
      ? $("homePanel")
      : $("routePanel");
  document.documentElement.style.setProperty(
    "--overlay-height",
    e.getBoundingClientRect().height + "px",
  );
  document.documentElement.style.setProperty(
    "--nav-top-height",
    $("navTop").getBoundingClientRect().bottom + "px",
  );
};
const observer = new ResizeObserver(measureOverlays);
observer.observe($("routePanel"));
observer.observe($("navBottom"));
observer.observe($("navTop"));
init();
let trace = null,
  lastTraceSave = 0;
try {
  trace = JSON.parse(localStorage.getItem("hc.trace") || "null");
} catch (e) {}
function persistTrace() {
  if (!trace) return;
  try {
    let e = JSON.stringify(trace);
    if (N) N.checkpointTrace(e);
    else localStorage.setItem("hc.trace", e);
    lastTraceSave = Date.now();
  } catch (e) {
    toast(
      "Trace trop volumineuse pour la sauvegarde automatique : exporte-la.",
    );
  }
}
function recordPosition(e) {
  if (HCRecorder.append(trace, e) && Date.now() - lastTraceSave > 15e3)
    persistTrace();
}
function exportContent(e, t, a) {
  if (N) N.exportFile(e, t, a);
  else {
    let n = document.createElement("a");
    n.href = URL.createObjectURL(new Blob([a], { type: t }));
    n.download = e;
    n.click();
    setTimeout(() => URL.revokeObjectURL(n.href), 1e3);
  }
}
window.onExportSaved = (e) =>
  toast(e ? "Fichier enregistré." : "Export annulé.");
function showDiagnostic() {
  let e = nav?.route || routes[chosen];
  if (!e) {
    $("diagnosticBody").textContent =
      "Aucun trajet calculé. Tu peux exporter la dernière trace GPS conservée.";
    $("diagnostic").showModal();
    return;
  }
  const t = e.diagnostic;
  let a = Object.entries(t.classes)
    .map(
      ([e, t]) =>
        "<tr><td>" + escapeText(e) + "</td><td>" + f(t) + " km</td></tr>",
    )
    .join("");
  $("diagnosticBody").innerHTML =
    "<p><strong>" +
    escapeText(e.label) +
    "</strong> · " +
    f(e.km) +
    " km · ≈ " +
    f(HC.consumption(e, profile).liters) +
    " L</p><p>D+ affiché : " +
    Math.round(t.displayedAscent) +
    " m<br>D+ utilisé dans le calcul : " +
    Math.round(t.modeledAscent) +
    " m</p><p>" +
    t.signals +
    " feux et " +
    t.stops +
    " stops cartographiés. Ils ne constituent pas des arrêts réellement observés.</p><p>Ville identifiée par classes de rues : ≈ " +
    f(e.roads.urbanKm) +
    " km. Ce comptage ne couvre pas toutes les traversées urbaines.</p><table>" +
    a +
    "</table><p>Carburant et économies provisoires. Rendement constant ; anticipation des virages sur le tracé complet ; relief imparfait. Les numéros de départementales et largeurs ne sont pas disponibles.</p>";
  $("diagnostic").showModal();
}
$("diagnosticButton").onclick = showDiagnostic;
$("exportPlan").onclick = () => {
  if (!routes.length) {
    toast("Calcule un trajet avant de l’exporter.");
    return;
  }
  exportContent(
    "hypercruise-trajets.json",
    "application/json",
    JSON.stringify(
      {
        schema: "hypercruise-plan-1",
        exportedAt: new Date().toISOString(),
        profile,
        endpoints,
        routes,
        reference,
        engine: "local-0.8.7",
        fuelIsEstimated: true,
      },
      (e, t) => (e.startsWith("_") ? void 0 : t),
      2,
    ),
  );
};
$("exportTrace").onclick = () => {
  if (!trace?.points?.length) {
    toast("Aucune trace : lance le guidage GPS ou la démo.");
    return;
  }
  persistTrace();
  exportContent(
    "hypercruise-trace" + (trace.simulated ? "-DEMO" : "") + ".json",
    "application/json",
    JSON.stringify(trace, null, 2),
  );
};
$("exportGpx").onclick = () => {
  if (!trace?.points?.length) {
    toast("Aucune trace à exporter.");
    return;
  }
  exportContent(
    "hypercruise-trace" + (trace.simulated ? "-DEMO" : "") + ".gpx",
    "application/gpx+xml",
    HCRecorder.gpx(trace),
  );
};
async function installMaps(e) {
  if (!N) {
    toast("Installation disponible dans l’APK.");
    return;
  }
  $("installData").disabled = true;
  $("importMaps").disabled = true;
  const t = e === "localImport" ? "importMaps" : "installData";
  $(t).setAttribute("aria-busy", "true");
  const a = $("calculate").disabled;
  $("calculate").disabled = true;
  try {
    const t = await request(e, {});
    $("dataStatus").textContent = dataLabel(t);
    $("routeStatus").textContent = "Données prêtes. Appuie sur Comparer.";
    toast("Données installées. Tu peux comparer les routes.");
  } catch (e) {
    $("dataStatus").textContent = e.message;
    toast(e.message);
  } finally {
    $(t).setAttribute("aria-busy", "false");
    $("installData").disabled = false;
    $("importMaps").disabled = false;
    $("calculate").disabled = a;
  }
}
$("installData").onclick = () => installMaps("localInstall");
$("importMaps").onclick = () => installMaps("localImport");
function dataLabel(e) {
  return e.complete
    ? "France métropolitaine et Corse prêtes · calcul local"
    : e.ready
      ? `${e.installed || 2}/${e.tiles || 10} cartes installées · compléter la France`
      : "France métropolitaine et Corse · environ 1,13 Go à installer";
}
if (N)
  request("localStatus", {})
    .then((e) => {
      if (!e.ready)
        $("routeStatus").textContent =
          "Installe les cartes dans les réglages avant de comparer.";
      $("dataStatus").textContent = dataLabel(e);
    })
    .catch((e) => {
      $("dataStatus").textContent = e.message;
    });
if (N)
  request("traceLoad", {})
    .then((e) => {
      if (!nav && e.trace?.schema === "hypercruise-drive-1") trace = e.trace;
    })
    .catch(() => {});
if (window.HCTraffic) {
  const e = HCTraffic.create({ map, request });
  const t = window.HCTomTom?.create({
    map,
    request,
    onState: () => e.redraw(),
  });
  const a = window.onBackground;
  window.onBackground = () => {
    if (nav) {
      nav.trafficPaused = true;
      clearTimeout(nav.trafficTimer);
    }
    e.pause();
    t?.pause();
    if (a) a();
  };
  window.onForeground = () => {
    e.resume();
    t?.resume();
    if (nav) {
      nav.trafficPaused = false;
      scheduleNavigationTraffic(nav, 2e3);
    }
  };
}
