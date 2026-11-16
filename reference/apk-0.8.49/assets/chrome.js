"use strict";
const UIStore = {
  read(e, t) {
    try {
      return JSON.parse(localStorage.getItem(e) || "null") ?? t;
    } catch (e) {
      return t;
    }
  },
  write(e, t) {
    try {
      localStorage.setItem(e, JSON.stringify(t));
      return true;
    } catch (e) {
      toast("Sauvegarde locale indisponible.");
      return false;
    }
  },
};
let destinations = UIStore.read("hc.destinations", []),
  places = UIStore.read("hc.places", {}),
  completedTrips = UIStore.read("hc.completed", []),
  monthlyGoal = UIStore.read("hc.goal", 40),
  pendingPlace = null;
if (!Array.isArray(destinations)) destinations = [];
if (!Array.isArray(completedTrips)) completedTrips = [];
if (!places || typeof places !== "object") places = {};
if (!Number.isFinite(monthlyGoal) || monthlyGoal < 1) monthlyGoal = 40;
function closePanels() {
  document.querySelectorAll("dialog[open]").forEach((e) => e.close());
}
function openPlanner() {
  setPlannerCollapsed(false);
  closePanels();
  document.body.classList.remove("home");
  drawMarkers();
  drawLines();
  measureOverlays();
  setTimeout(() => {
    $("destination").focus();
    $("destination").select?.();
  }, 100);
}
function goHome() {
  if (nav) return;
  $("origin").blur();
  $("destination").blur();
  document.body.classList.remove("editing-trip");
  closeSearch();
  pick = null;
  $("mapPick").hidden = true;
  document.body.classList.add("home");
  drawMarkers();
  drawLines();
  $("resumeRoutes").hidden = !routes.length;
  measureOverlays();
}
function modal(e) {
  closeSearch();
  $("origin").blur();
  $("destination").blur();
  document.body.classList.remove("editing-trip");
  closePanels();
  $(e).showModal();
  $(e).scrollTop = 0;
}
function rememberDestination() {
  const e = endpoints.destination;
  if (!e || !Number.isFinite(e.lat) || !Number.isFinite(e.lon)) return;
  destinations = [
    { ...e, at: new Date().toISOString() },
    ...destinations.filter(
      (t) => HC.distance([t.lat, t.lon], [e.lat, e.lon]) > 70,
    ),
  ].slice(0, 20);
  UIStore.write("hc.destinations", destinations);
}
function useDestination(e) {
  setPlannerCollapsed(false);
  if ($("calculate").disabled) {
    toast("Attends la fin du calcul.");
    return;
  }
  if (!e || !Number.isFinite(e.lat) || !Number.isFinite(e.lon)) return;
  invalidateRoutes();
  endpoints.destination = { ...e };
  $("destination").value = e.label;
  closePanels();
  document.body.classList.remove("home");
  drawMarkers();
  map.setView([e.lat, e.lon], 13);
  measureOverlays();
}
function showHistory(e = false) {
  $("historyTitle").textContent = e
    ? "Mes trajets terminés"
    : "Mes destinations";
  $("historyBody").replaceChildren();
  const t = e ? [...completedTrips].reverse() : destinations;
  if (!t.length) {
    const t = document.createElement("div");
    t.className = "empty-state";
    t.innerHTML =
      HCI("route") +
      "<strong>" +
      (e ? "Ton premier trajet t’attend" : "On part où ?") +
      "</strong>" +
      (e
        ? "Les trajets GPS arrivés à destination apparaîtront ici."
        : "Tes destinations apparaîtront après une comparaison. Tu peux aussi enregistrer Maison et Travail.");
    $("historyBody").append(t);
  }
  for (const n of t) {
    const t = document.createElement("button");
    t.className = "history-item";
    const o = document.createElement("span");
    o.className = "history-icon";
    o.innerHTML = HCI("history");
    const i = document.createElement("span");
    i.className = "history-copy";
    const a = document.createElement("span");
    a.textContent = n.label;
    const s = document.createElement("small");
    s.textContent = e
      ? new Date(n.at).toLocaleDateString("fr-FR") +
        " · " +
        f(n.km) +
        " km · " +
        f(n.saving, 2) +
        " € estimés"
      : "Choisir cette destination";
    i.append(a, s);
    const l = document.createElement("span");
    l.className = "history-tail";
    l.innerHTML = HCI("chevron");
    t.append(o, i, l);
    t.onclick = () => useDestination(e ? n.destination : n);
    $("historyBody").append(t);
  }
  modal("historyDialog");
}
function chooseFavourite(e) {
  if (places[e]) {
    useDestination(places[e]);
    return;
  }
  pendingPlace = e;
  $("placeTitle").textContent =
    e === "home" ? "Enregistrer Maison" : "Enregistrer Travail";
  const t = endpoints.destination;
  $("placeDescription").textContent = t
    ? "Destination actuelle : " + t.label
    : "Choisis d’abord une destination par recherche ou sur la carte.";
  $("savePlace").disabled = !t;
  modal("placeDialog");
}
function renderBilan() {
  const e = new Date(),
    t = e.getFullYear() + "-" + e.getMonth();
  const n = completedTrips.filter((e) => {
    const n = new Date(e.at);
    return n.getFullYear() + "-" + n.getMonth() === t;
  });
  const o = n.reduce((e, t) => e + t.saving, 0),
    i = completedTrips.reduce((e, t) => e + t.km, 0);
  $("bilanVehicle").textContent = profile.name;
  $("bilanTotal").textContent = f(o, 2) + " €";
  $("goalProgress").style.width =
    Math.max(0, Math.min(100, (o / monthlyGoal) * 100)) + "%";
  $("goalLabel").textContent =
    f(o, 2) +
    " / " +
    f(monthlyGoal, 0) +
    " € · " +
    n.length +
    " trajet" +
    (n.length === 1 ? "" : "s") +
    " ce mois-ci";
  $("badges").replaceChildren();
  for (const e of [
    {
      icon: "leaf",
      title: "Premier trajet",
      label: "1 trajet terminé",
      earned: completedTrips.length >= 1,
    },
    { icon: "road", title: "100 km", label: "parcourus", earned: i >= 100 },
    {
      icon: "flag",
      title: "10 trajets",
      label: "terminés",
      earned: completedTrips.length >= 10,
    },
  ]) {
    const t = document.createElement("div");
    t.className = "badge" + (e.earned ? " earned" : "");
    t.innerHTML =
      "<span>" +
      HCI(e.earned ? e.icon : "lock") +
      "</span><strong>" +
      e.title +
      "</strong>" +
      e.label;
    $("badges").append(t);
  }
}
function showBilan() {
  renderBilan();
  modal("bilanDialog");
}
function commitCompletedTrip() {
  if (
    !nav ||
    nav.demo ||
    !nav.arrived ||
    nav.bilanRecorded ||
    !trace?.points ||
    trace.points.length < 3
  )
    return;
  nav.bilanRecorded = true;
  const e = nav.bilanGain,
    t = {
      at: new Date().toISOString(),
      label:
        (endpoints.origin?.label || "Départ") +
        " → " +
        (endpoints.destination?.label || "Arrivée"),
      destination: { ...endpoints.destination },
      km: (nav.completedKm || 0) + nav.route.km,
      saving: e?.available ? e.euros : 0,
      fuelEstimated: true,
      savingBasis: e?.basis || "unknown",
      totalCostAvailable: !!e?.totalAvailable,
    };
  completedTrips.push(t);
  completedTrips = completedTrips.slice(-500);
  UIStore.write("hc.completed", completedTrips);
}
$("menuButton").onclick = () => modal("mainMenu");
$("bilanButton").onclick = showBilan;
$("openSearch").onclick = openPlanner;
$("menuPlan").onclick = openPlanner;
$("closePlanner").onclick = goHome;
$("resumeRoutes").onclick = () => {
  closePanels();
  document.body.classList.remove("home");
  drawMarkers();
  drawLines();
  setPlannerCollapsed(true);
  fitRoutes();
};
$("menuBilan").onclick = showBilan;
$("menuHistory").onclick = () => showHistory();
$("recentPlaces").onclick = () => showHistory();
$("menuDiagnostics").onclick = () => {
  modal("diagnostic");
  showDiagnostic();
};
$("menuAbout").onclick = () => modal("info");
$("homePlace").onclick = () => chooseFavourite("home");
$("workPlace").onclick = () => chooseFavourite("work");
$("savePlace").onclick = () => {
  if (pendingPlace && endpoints.destination) {
    places[pendingPlace] = { ...endpoints.destination };
    UIStore.write("hc.places", places);
    $("placeDialog").close();
    toast("Lieu enregistré.");
  }
};
$("choosePlace").onclick = () => {
  openPlanner();
  toast(
    "Choisis le lieu, puis touche à nouveau Maison ou Travail pour l’enregistrer.",
  );
};
const openSettings = $("settingsButton").onclick;
$("settingsButton").onclick = () => {
  if ($("settingsButton").disabled) {
    toast("Attends la fin du calcul.");
    return;
  }
  closePanels();
  openSettings();
  $("settings").scrollTop = 0;
};
$("settingsShortcut").onclick = () => $("settingsButton").onclick();
$("bilanSettings").onclick = () => $("settingsButton").onclick();
$("bilanTrips").onclick = () => showHistory(true);
$("editGoal").onclick = () => {
  $("goalAmount").value = monthlyGoal;
  modal("goalDialog");
};
$("goalForm").onsubmit = (e) => {
  e.preventDefault();
  const t = Number($("goalAmount").value);
  if (!Number.isFinite(t) || t < 1 || t > 1e4) return;
  monthlyGoal = t;
  UIStore.write("hc.goal", t);
  showBilan();
};
$("routeDetails").onclick = () => {
  const e = routes[chosen];
  if (!e) return;
  const t = HC.savings(e, reference, profile),
    n = HC.costBreakdown(e, profile),
    o = e.savingsComponents;
  $("routeDetailBody").innerHTML =
    '<p class="detail-intro">' +
    escapeText(e.label || e.tag) +
    '</p><strong class="detail-total">' +
    (t.available
      ? (t.euros >= 0 ? "+" : "−") + f(Math.abs(t.euros), 2) + " €"
      : "—") +
    '</strong><p class="detail-subtitle">Gain total estimé vs Le plus rapide</p><div class="detail-grid three"><div>' +
    HCI("road") +
    "<strong>" +
    f(e.km, 0) +
    " km</strong><small>distance</small></div><div>" +
    HCI("history") +
    "<strong>" +
    mins(e.seconds) +
    "</strong><small>durée estimée</small></div><div>" +
    HCI("fuel") +
    "<strong>" +
    f(e.energy.liters) +
    ' L</strong><small>carburant estimé</small></div></div><div class="detail-line">' +
    HCI("wallet") +
    "Carburant · " +
    f(n.fuelEuros, 2) +
    ' €</div><div class="detail-line">' +
    HCI("toll") +
    "Péages · " +
    (n.complete ? f(n.tollEuros, 2) + " €" : "à confirmer") +
    '</div><div class="detail-line">' +
    HCI("wallet") +
    "Total · " +
    (n.complete ? f(n.totalEuros, 2) + " €" : "à confirmer") +
    '</div><div class="detail-grid"><div>' +
    HCI("mountain") +
    "<strong>" +
    Math.round(e.elevation.ascent) +
    " m</strong><small>dénivelé positif affiché</small></div><div>" +
    HCI("pin") +
    "<strong>" +
    f(e.roads.urbanKm) +
    ' km</strong><small>rues urbaines identifiées</small></div></div><p class="detail-toll">' +
    HCI("toll") +
    (n.complete
      ? "Tarifs classe 1 · estimation du 19 octobre 2026."
      : "Tarif incomplet : gain total indisponible.") +
    '</p><p class="notice">' +
    HCI("info") +
    'Estimation provisoire, non mesurée.</p><p class="subtle">' +
    escapeText($("selectedDetail").textContent) +
    "</p>" +
    (o
      ? '<p class="subtle">Le gain associe effet de conduite et changement de route. Détail disponible dans les exports.</p>'
      : "");
  if (e.routingMix)
    $("routeDetailBody").innerHTML +=
      '<p class="subtle">Autoroute : ' +
      f(e.routingMix.motorwayKm, 0) +
      " km · autres grands axes : " +
      f(e.routingMix.mainRoadKm, 0) +
      " km. Axes rapides gratuits, inclus dans ces catégories : " +
      f(e.routingMix.freeFastKm, 0) +
      " km.</p>";
  if (e.timeTradeoff)
    $("routeDetailBody").innerHTML +=
      '<p class="subtle">' +
      mins(e.timeTradeoff.secondsSaved) +
      " gagnées pour " +
      f(e.timeTradeoff.extraEuros, 2) +
      " € de supplément total face au candidat Éco le moins cher.</p>";
  modal("routeDetailDialog");
};
$("detailChoose").onclick = () => startNavigation(false);
$("detailRelief").onclick = () => {
  closePanels();
  showDiagnostic();
};
const renderClassic = render;
render = function () {
  renderClassic();
  for (const e of routes)
    e.color =
      e.rank === "green"
        ? "#00b981"
        : e.rank === "orange"
          ? "#f0a02c"
          : e.rank === "red"
            ? "#ef685c"
            : "#8d95a4";
  drawLines();
  $("resumeRoutes").hidden = !routes.length;
  $("routeDetails").hidden = !routes.length;
  if (routes.length && !document.body.classList.contains("calculating")) {
    setPlannerCollapsed(true);
    $("routeStatus").textContent = "Gains estimés · carburant + péages";
  }
};
const calculateClassic = calculate;
calculate = async function () {
  document.body.classList.remove("home");
  setPlannerCollapsed(false);
  await calculateClassic();
  if (routes.length) {
    setPlannerCollapsed(true);
    $("routeStatus").textContent = "Gains estimés · carburant + péages";
    setTimeout(() => {
      if (!nav && !document.body.classList.contains("home")) fitRoutes();
    }, 0);
  }
  if (routes.length && !example && endpoints.destination) rememberDestination();
  measureOverlays();
};
const startClassic = startNavigation;
startNavigation = function (e) {
  closePanels();
  startClassic(e);
  if (nav) nav.bilanGain = HC.savings(nav.route, reference, profile);
  measureOverlays();
};
const stopClassic = stopNavigation;
stopNavigation = function () {
  commitCompletedTrip();
  stopClassic();
  measureOverlays();
};
$("stopNav").onclick = () => stopNavigation();
const positionClassic = window.onPosition;
window.onPosition = (e) => {
  positionClassic(e);
  commitCompletedTrip();
};
const backClassic = window.handleBack;
window.handleBack = () => {
  const e = [...document.querySelectorAll("dialog")].some((e) => e.open);
  if (e || nav) {
    backClassic();
    return;
  }
  if (!document.body.classList.contains("home")) {
    goHome();
    return;
  }
  backClassic();
};
document
  .querySelectorAll("[data-close]")
  .forEach((e) => (e.onclick = () => $(e.dataset.close).close()));
document.body.classList.add("home");
drawMarkers();
drawLines();
$("resumeRoutes").hidden = !routes.length;
observer.observe($("homePanel"));
measureOverlays();
function updateTripSummary() {
  const e = (e) => (e || "").split(",")[0];
  $("summaryOrigin").textContent = e(endpoints.origin?.label) || "Départ";
  $("summaryDestination").textContent =
    e(endpoints.destination?.label) || "Destination";
  $("summaryMode").textContent = profile.extreme ? "Extrême" : "Éco";
}
function setPlannerCollapsed(e) {
  updateTripSummary();
  document.body.classList.toggle("trip-collapsed", !!e && routes.length > 0);
  if (e) {
    document.body.classList.remove("editing-trip");
    $("origin").blur();
    $("destination").blur();
  }
  measureOverlays();
}
$("editTrip").onclick = () => {
  setPlannerCollapsed(false);
};
$("moreRoute").onclick = () => modal("routeOptions");
const showDetailClassic = $("routeDetails").onclick;
$("routeDetails").onclick = () => {
  closePanels();
  showDetailClassic();
};
const demoClassic = $("demo").onclick;
$("demo").onclick = () => {
  closePanels();
  demoClassic();
};
const diagClassic = $("diagnosticButton").onclick;
$("diagnosticButton").onclick = () => {
  closePanels();
  diagClassic();
};
$("model").onclick = () => modal("info");
for (const e of ["origin", "destination"]) {
  const t = $(e).onfocus;
  $(e).onfocus = () => {
    document.body.classList.add("editing-trip");
    setPlannerCollapsed(false);
    if (t) t();
  };
  $(e).onblur = () => {
    setTimeout(() => {
      if (
        document.activeElement !== $("origin") &&
        document.activeElement !== $("destination")
      )
        document.body.classList.remove("editing-trip");
    }, 0);
  };
}
const actualBack = window.handleBack;
window.handleBack = () => {
  if (document.body.classList.contains("editing-trip")) {
    $("origin").blur();
    $("destination").blur();
    closeSearch();
    document.body.classList.remove("editing-trip");
    if (routes.length) setPlannerCollapsed(true);
    return;
  }
  actualBack();
};
if (window.visualViewport) {
  const e = () => {
    document.documentElement.style.setProperty(
      "--visible-height",
      window.visualViewport.height + "px",
    );
    measureOverlays();
  };
  window.visualViewport.addEventListener("resize", e);
  e();
}
const staticIcons = {
  menuButton: "menu",
  heading: "north",
  closePlanner: "back",
  settingsShortcut: "settings",
  locateOrigin: "locate",
  swap: "swap",
  recenter: "locate",
  fit: "expand",
  detailRelief: "road",
};
for (const [e, t] of Object.entries(staticIcons))
  if (e !== "detailRelief") $(e).innerHTML = HCI(t);
for (const [e, t] of [
  ["homePlace", "home"],
  ["workPlace", "work"],
  ["recentPlaces", "history"],
]) {
  const n = $(e).querySelector?.("span");
  if (n) n.innerHTML = HCI(t);
}
for (const [e, t] of [
  ["menuPlan", "route"],
  ["menuBilan", "wallet"],
  ["settingsButton", "car"],
  ["menuHistory", "history"],
  ["menuDiagnostics", "download"],
  ["menuAbout", "info"],
  ["bilanSettings", "car"],
  ["bilanTrips", "history"],
]) {
  const n = $(e).querySelector?.(".menu-icon");
  if (n) n.innerHTML = HCI(t);
  const o = $(e).querySelector?.("span:last-child");
  if (o) o.innerHTML = HCI("chevron");
}
document
  .querySelectorAll("[data-icon]")
  .forEach((e) => (e.innerHTML = HCI(e.dataset.icon)));
document.querySelectorAll(".close").forEach((e) => {
  e.innerHTML = HCI("close");
  e.setAttribute("aria-label", "Fermer");
});
$("navigate").innerHTML = "C’est parti <span>" + HCI("arrow") + "</span>";
updateModeUI();
$("calculate").innerHTML = "Comparer <span>" + HCI("arrow") + "</span>";
updateTripSummary();
const invalidateClassic = invalidateRoutes;
invalidateRoutes = function () {
  invalidateClassic();
  setPlannerCollapsed(false);
  $("routeDetails").hidden = true;
  $("resumeRoutes").hidden = true;
};
function updatePerspective() {
  const e = typeof map.getPitch === "function" && map.getPitch() > 5;
  $("perspective").innerHTML = HCI(e ? "map2d" : "map3d");
  $("perspective").setAttribute("title", e ? "Vue 2D" : "Vue 3D automatique");
  $("perspective").setAttribute("aria-pressed", String(e));
  $("perspective").setAttribute(
    "aria-label",
    e ? "Vue de dessus" : "Incliner la carte",
  );
}
if (typeof map.setPitch === "function") {
  $("perspective").onclick = () => {
    if (map.setAutoPerspective) map.setAutoPerspective(map.getPitch() <= 5);
    else map.setPitch(map.getPitch() > 5 ? 0 : 55);
  };
  map.on("pitchend", updatePerspective);
  map.on("zoomend", updatePerspective);
  updatePerspective();
} else $("perspective").hidden = true;
let mapErrorCount = 0;
window.onMapLoadError = () => {
  if (++mapErrorCount === 4)
    toast(
      "Fond de carte indisponible. Le tracé et le calcul local restent disponibles ; vérifie Internet.",
    );
};
if (window.HCVectorUnavailable)
  setTimeout(
    () =>
      toast(
        "Carte classique : accélération graphique indisponible sur cet appareil.",
      ),
    1e3,
  );
$("stopNav").innerHTML = HCI("close");
$("navMore").onclick = () => modal("navOptions");
$("navDiagnostic").onclick = () => {
  closePanels();
  showDiagnostic();
};
const showDiagnosticDA = showDiagnostic;
showDiagnostic = function () {
  showDiagnosticDA();
  $("exportPlan").disabled = !routes.length;
  const e = !!trace?.points?.length;
  $("exportTrace").disabled = !e;
  $("exportGpx").disabled = !e;
  $("traceStatus").textContent = e
    ? (trace.simulated
        ? "Dernière trace : démonstration simulée"
        : "Dernière trace GPS locale") +
      " · " +
      trace.points.length +
      " positions"
    : "Aucune trace enregistrée. Démarre un trajet GPS pour enregistrer ta trace.";
};
