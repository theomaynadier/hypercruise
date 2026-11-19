'use strict';

// Plein écran bord à bord : l'app Android transmet les marges du système (barre d'état, barre de
// gestes, encoche) en px CSS ; la page décale ses panneaux avec --safe-top / --safe-bottom.
window.onSafeArea = (o) => {
  for (const k of ['top', 'bottom', 'left', 'right'])
    document.documentElement.style.setProperty('--safe-' + k, Math.max(0, Number(o?.[k]) || 0) + 'px');
  if (typeof measureOverlays === 'function') measureOverlays();
};
try {
  const initial = JSON.parse(window.Native?.safeArea?.() || '{}');
  if (initial && initial.top != null) window.onSafeArea(initial);
} catch (_) {}

// Route drawer: only the grip owns the drag; route-card scrolling stays native.
let routeSheetExpanded = false,
  routeSheetDrag = null,
  routeSheetSuppressClick = false;
function foldedContentHeight() {
  const panel = document.getElementById('routePanel');
  if (!panel) return 200;
  let h = 0;
  for (const id of ['routeSheetHandle', 'routeSay', 'routePeek', 'routeLine', 'routeSheetFooter']) {
    const el = document.getElementById(id);
    if (!el || el.hidden) continue;
    const css = getComputedStyle(el);
    if (css.display === 'none') continue;
    h += el.offsetHeight + parseFloat(css.marginTop) + parseFloat(css.marginBottom);
  }
  const css = getComputedStyle(panel);
  return h + parseFloat(css.paddingBottom) + 8;
}
function routeSheetBounds() {
  const viewport = window.visualViewport?.height || innerHeight,
    header = document.querySelector('.floating-header').getBoundingClientRect();
  return {
    // Replié : la phrase, les colonnes, la ligne de détail et le bouton (maquette validée), au plus
    // 46 % de l'écran pour que la carte reste majoritaire.
    closed: Math.min(viewport * 0.46, Math.max(150, foldedContentHeight())),
    open: Math.max(200, viewport - Math.max(78, header.bottom + 12) - 12),
  };
}
// Panneau replié : comparaison en colonnes (rôle, durée, gain), une touche choisit l'itinéraire.
// Le gain est repris de la carte détaillée (même calcul, même « à confirmer » si inconnu).
const ROLE_NAMES = { eco: 'Éco', comp: 'Compromis', fast: 'Rapide', variant: 'Variante' };
const ROLE_ICONS = { eco: 'leaf', comp: 'balance', fast: 'speed', variant: 'route' };
function updateRoutePeek() {
  const peek = $('routePeek');
  peek.replaceChildren();
  peek.className = 'route-peek';
  if (!routes.length) {
    peek.textContent = $('routeStatus').textContent || 'Compare pour choisir ton itinéraire';
    return;
  }
  peek.classList.add('route-compare');
  // Chargement progressif : le Rapide arrive seul ; les places de l'Éco et du Compromis sont déjà là,
  // avec un texte qui défile (compteur qui roule) jusqu'à l'arrivée de leur résultat.
  const waiting =
    document.body.classList.contains('calculating') && routes.every((r) => r.partial || r.isBaseline);
  peek.style.setProperty('--columns', String(waiting ? 3 : Math.min(routes.length, 4)));
  if (waiting)
    for (const [mode, name] of [
      ['eco', 'Éco'],
      ['comp', 'Compromis'],
    ]) {
      const slot = document.createElement('div');
      slot.className = 'compare-option role-' + mode + ' loading';
      slot.setAttribute('aria-busy', 'true');
      slot.setAttribute('aria-label', name + ' : calcul en cours');
      const words = ['carburant', 'péages', 'relief', 'virages', 'trafic', 'allure'],
        roll = words
          .concat(words[0])
          .map((w) => '<span>' + w + '</span>')
          .join('');
      slot.innerHTML =
        '<span class="compare-role">' +
        name +
        '</span><span class="compare-roll" aria-hidden="true"><span class="compare-roll-track">' +
        roll +
        '</span></span><span class="compare-roll-label">je calcule…</span>';
      peek.append(slot);
    }
  const cards = [...$('routeCards').querySelectorAll('.route-card')];
  routes.forEach((r, i) => {
    const role = routeRole(r),
      b = document.createElement('button'),
      saving = cards[i]?.querySelector('.route-saving')?.textContent.replace(/\s+/g, ' ').trim() || '—',
      label = cards[i]?.querySelector('.saving-label')?.textContent || '';
    b.type = 'button';
    b.className = 'compare-option role-' + role + (i === chosen ? ' active' : '');
    b.setAttribute('aria-pressed', String(i === chosen));
    const head = document.createElement('span'),
      time = document.createElement('strong'),
      money = document.createElement('span');
    head.className = 'compare-role';
    head.innerHTML = HCI(ROLE_ICONS[role]);
    head.append(document.createTextNode(ROLE_NAMES[role] || r.tag || ''));
    time.className = 'compare-time';
    time.textContent = mins(r.seconds);
    money.className = 'compare-money' + (r.isBaseline ? ' reference' : '');
    money.textContent = r.isBaseline ? 'référence' : saving === '—' ? label || 'à confirmer' : saving;
    b.append(head, time, money);
    // Compromis déjà choisi : une deuxième touche ouvre la liste des compromis (panneau déplié).
    b.onclick = () => {
      if (r.selectionRole === 'compromise' && i === chosen) {
        setRouteSheetState(true);
        if (!compromiseState.open) openCompromises(i);
        setTimeout(
          () => $('compromiseChoices')?.scrollIntoView({ block: 'nearest', behavior: 'smooth' }),
          260,
        );
      } else select(i);
    };
    if (r.selectionRole === 'compromise' && i === chosen) {
      const more = document.createElement('span');
      more.className = 'compare-more';
      more.textContent = 'autres choix';
      b.append(more);
    }
    peek.append(b);
  });
  updateRouteStory();
  // Le contenu change (phrase, routes qui arrivent) : nouvelle hauteur sans animation, pour que la
  // poignée ne glisse pas sous le doigt. L'animation reste pour plier / déplier.
  if (typeof sizeRouteSheet === 'function' && !routeSheetToggling) {
    const panel = $('routePanel');
    panel.classList.add('sheet-dragging');
    sizeRouteSheet();
    requestAnimationFrame(() =>
      requestAnimationFrame(() => routeSheetDrag || panel.classList.remove('sheet-dragging')),
    );
  }
}
// Choix (maquette lab/maquettes/choix, itération 2) : le copilote résume le marché en une phrase, une
// ligne de détail du choix, le bouton dit le mode. Un coût inconnu reste « à confirmer », jamais 0.
function withArticle(name) {
  const article = name === 'Éco' ? 'L’' : name === 'Variante' ? 'La ' : 'Le ';
  return article + '<b>' + escapeText(name) + '</b>';
}
function updateRouteStory() {
  const r = routes[chosen],
    fast = routes.find((x) => x.isBaseline),
    eco = routes.find((x) => routeRole(x) === 'eco');
  const name = ROLE_NAMES[routeRole(r)] || r?.tag || 'ce trajet';
  $('navigate').innerHTML =
    (r ? 'Démarrer en ' + name : 'C’est parti') + ' <span>' + HCI('arrow') + '</span>';
  $('routeSay').hidden = $('routeLine').hidden = !r;
  if (!r) return;
  // Pendant le calcul, la phrase dit qu'on compare : même hauteur, le panneau ne saute pas à la fin.
  if (document.body.classList.contains('calculating')) {
    $('routeSayText').innerHTML =
      '<b>Je compare les routes…</b> Tu peux déjà partir en ' + escapeText(name) + '.';
  }
  const gain = (x) => (x ? HC.savings(x, reference, profile) : null),
    dt = (x) => (x && fast ? Math.round((x.seconds - fast.seconds) / 60) : null),
    span = (m) => (m >= 60 ? Math.floor(m / 60) + ' h ' + String(m % 60).padStart(2, '0') : m + ' min');
  let html;
  if (document.body.classList.contains('calculating')) html = $('routeSayText').innerHTML;
  else if (r.isBaseline) {
    const g = gain(eco),
      m = -dt(eco);
    html =
      g?.available && g.euros > 0.005
        ? 'Le <b>Rapide</b> te coûte <b class="cost">' +
          f(g.euros, 2) +
          ' € de plus</b>' +
          (m < 0 ? ' pour ' + span(-m) + ' de moins.' : '.')
        : 'Le <b>Rapide</b> est la référence : les gains des autres routes se comptent par rapport à lui.';
  } else {
    const g = gain(r),
      m = dt(r);
    html = g?.available
      ? withArticle(name) +
        ' te fait gagner <b class="money">' +
        f(g.euros, 2) +
        ' €</b>' +
        (m > 1 ? ' pour ' + span(m) + ' de plus.' : ' sans perdre de temps.')
      : 'Gain ' +
        (name === 'Éco' ? 'de l’' : 'du ') +
        '<b>' +
        escapeText(name) +
        '</b> à confirmer : ' +
        escapeText(g?.reason || 'estimation incomplète') +
        '.';
  }
  $('routeSayText').innerHTML = html;
  const cost = HC.costBreakdown(r, profile);
  $('routeLineText').textContent = [
    Number.isFinite(cost.fuelEuros) ? 'Carburant ' + f(cost.fuelEuros, 2) + ' €' : '',
    cost.complete
      ? cost.tollEuros > 0.005
        ? 'péage ' + f(cost.tollEuros, 2) + ' €'
        : 'sans péage'
      : 'péages à confirmer',
    f(r.km, 0) + ' km',
  ]
    .filter(Boolean)
    .join(' · ');
}
$('routeLineMore').onclick = () => $('routeDetails').click();
function sizeRouteSheet() {
  const bounds = routeSheetBounds();
  $('routePanel').style.setProperty(
    '--route-sheet-height',
    (routeSheetExpanded ? bounds.open : bounds.closed) + 'px',
  );
}
let routeSheetToggling = false;
function setRouteSheetState(expanded) {
  routeSheetToggling = true;
  routeSheetExpanded = !!expanded;
  const panel = $('routePanel'),
    grip = $('routeSheetHandle');
  panel.dataset.sheetState = expanded ? 'expanded' : 'collapsed';
  document.body.classList.toggle('route-sheet-expanded', !!expanded);
  grip.setAttribute('aria-expanded', String(!!expanded));
  grip.setAttribute('aria-label', expanded ? 'Replier les itinéraires' : 'Déplier les itinéraires');
  $('routeSheetContent').inert = !expanded;
  $('routeSheetContent').setAttribute('aria-hidden', String(!expanded));
  updateRoutePeek();
  routeSheetToggling = false;
  $('routePanel').classList.remove('sheet-dragging');
  sizeRouteSheet();
  if (typeof measureOverlays === 'function') measureOverlays();
}
const routeGrip = $('routeSheetHandle');
routeGrip.onclick = () => {
  if (routeSheetSuppressClick) {
    routeSheetSuppressClick = false;
    return;
  }
  setRouteSheetState(!routeSheetExpanded);
};
routeGrip.addEventListener('keydown', (e) => {
  if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
    e.preventDefault();
    setRouteSheetState(e.key === 'ArrowUp');
  }
});
routeGrip.addEventListener('pointerdown', (e) => {
  if (e.button !== 0) return;
  routeSheetSuppressClick = false;
  routeSheetDrag = {
    id: e.pointerId,
    y: e.clientY,
    height: $('routePanel').getBoundingClientRect().height,
    moved: false,
  };
  routeGrip.setPointerCapture(e.pointerId);
});
routeGrip.addEventListener('pointermove', (e) => {
  const drag = routeSheetDrag;
  if (!drag || e.pointerId !== drag.id) return;
  const dy = drag.y - e.clientY;
  if (Math.abs(dy) > 8) drag.moved = true;
  if (!drag.moved) return;
  const bounds = routeSheetBounds();
  $('routePanel').classList.add('sheet-dragging');
  $('routePanel').style.setProperty(
    '--route-sheet-height',
    Math.max(bounds.closed, Math.min(bounds.open, drag.height + dy)) + 'px',
  );
});
function finishRouteSheetDrag(e, cancelled = false) {
  const drag = routeSheetDrag;
  if (!drag || e.pointerId !== drag.id) return;
  routeSheetDrag = null;
  $('routePanel').classList.remove('sheet-dragging');
  if (drag.moved) {
    routeSheetSuppressClick = true;
    setTimeout(() => {
      routeSheetSuppressClick = false;
    }, 250);
    const dy = drag.y - e.clientY,
      bounds = routeSheetBounds(),
      height = $('routePanel').getBoundingClientRect().height;
    setRouteSheetState(
      cancelled
        ? routeSheetExpanded
        : Math.abs(dy) > 30
          ? dy > 0
          : height > (bounds.open + bounds.closed) / 2,
    );
  }
  if (routeGrip.hasPointerCapture(e.pointerId)) routeGrip.releasePointerCapture(e.pointerId);
}
routeGrip.addEventListener('pointerup', (e) => finishRouteSheetDrag(e));
routeGrip.addEventListener('pointercancel', (e) => finishRouteSheetDrag(e, true));
window.addEventListener('resize', () => {
  if (routeSheetDrag) return;
  $('routePanel').classList.add('sheet-dragging');
  sizeRouteSheet();
  requestAnimationFrame(() =>
    requestAnimationFrame(() => routeSheetDrag || $('routePanel').classList.remove('sheet-dragging')),
  );
});
window.visualViewport?.addEventListener('resize', () => {
  if (!routeSheetDrag) sizeRouteSheet();
});
const selectBeforeSheet = select;
select = function (i) {
  selectBeforeSheet(i);
  updateRoutePeek();
};
setRouteSheetState(false);

// Presentation and local trip history. Does not alter the routing model.
const UIStore = {
  read(key, fallback) {
    try {
      return JSON.parse(localStorage.getItem(key) || 'null') ?? fallback;
    } catch (_) {
      return fallback;
    }
  },
  write(key, value) {
    try {
      localStorage.setItem(key, JSON.stringify(value));
      return true;
    } catch (_) {
      toast('Sauvegarde locale indisponible.');
      return false;
    }
  },
};
let destinations = UIStore.read('hc.destinations', []),
  places = UIStore.read('hc.places', {}),
  completedTrips = UIStore.read('hc.completed', []),
  monthlyGoal = UIStore.read('hc.goal', 40),
  pendingPlace = null;
if (!Array.isArray(destinations)) destinations = [];
if (!Array.isArray(completedTrips)) completedTrips = [];
if (!places || typeof places !== 'object') places = {};
if (!Number.isFinite(monthlyGoal) || monthlyGoal < 1) monthlyGoal = 40;
function reducedMotion() {
  return window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
}
// Fermeture animée : la feuille redescend, la page repart à droite (220 ms), puis close() réel.
// `open` reste vrai pendant l'animation ; data-closing permet de l'ignorer.
{
  const nativeClose = HTMLDialogElement.prototype.close;
  HTMLDialogElement.prototype.close = function (value) {
    if (!this.open || this.dataset.closing) return;
    if (reducedMotion()) return nativeClose.call(this, value);
    this.dataset.closing = '1';
    const done = () => {
      clearTimeout(timer);
      this.removeEventListener('animationend', done);
      delete this.dataset.closing;
      nativeClose.call(this, value);
    };
    const timer = setTimeout(done, 260);
    this.addEventListener('animationend', done);
    this._finishClose = done;
  };
  // Réouverture pendant la fermeture : on termine la fermeture d'abord (sinon showModal échoue).
  const nativeShow = HTMLDialogElement.prototype.showModal;
  HTMLDialogElement.prototype.showModal = function () {
    if (this.dataset.closing) this._finishClose?.();
    return nativeShow.call(this);
  };
}
function closePanels() {
  document.querySelectorAll('dialog[open]').forEach((d) => d.close());
}
function openPlanner() {
  setPlannerCollapsed(false);
  closePanels();
  // Directement la page de saisie (sans passer 0,1 s par le panneau départ/arrivée).
  document.body.classList.add('editing-trip');
  document.body.classList.remove('home');
  drawMarkers();
  drawLines();
  measureOverlays();
  setTimeout(() => {
    $('destination').focus();
    $('destination').select?.();
  }, 100);
}
function goHome() {
  if (nav) return;
  $('origin').blur();
  $('destination').blur();
  document.body.classList.remove('editing-trip');
  closeSearch();
  pick = null;
  $('mapPick').hidden = true;
  document.body.classList.add('home');
  drawMarkers();
  drawLines();
  $('resumeRoutes').hidden = !routes.length;
  measureOverlays();
}
function modal(id) {
  closeSearch();
  $('origin').blur();
  $('destination').blur();
  document.body.classList.remove('editing-trip');
  closePanels();
  $(id).showModal();
  $(id).scrollTop = 0;
}
function rememberDestination() {
  const p = endpoints.destination;
  if (!p || !Number.isFinite(p.lat) || !Number.isFinite(p.lon)) return;
  destinations = [
    { ...p, at: new Date().toISOString() },
    ...destinations.filter((x) => HC.distance([x.lat, x.lon], [p.lat, p.lon]) > 70),
  ].slice(0, 20);
  UIStore.write('hc.destinations', destinations);
  renderBilan();
}
function useDestination(p) {
  setPlannerCollapsed(false);
  if ($('calculate').disabled) {
    toast('Attends la fin du calcul.');
    return;
  }
  if (!p || !Number.isFinite(p.lat) || !Number.isFinite(p.lon)) return;
  invalidateRoutes();
  endpoints.destination = { ...p };
  $('destination').value = p.label;
  closePanels();
  document.body.classList.remove('home');
  drawMarkers();
  map.setView([p.lat, p.lon], 13);
  savePlaceTarget();
  measureOverlays();
}
function showHistory(trips = false) {
  $('historyTitle').textContent = trips ? 'Mes trajets terminés' : 'Mes destinations';
  $('historyBody').replaceChildren();
  const values = trips ? [...completedTrips].reverse() : destinations;
  if (!values.length) {
    const e = document.createElement('div');
    e.className = 'empty-state';
    e.innerHTML =
      HCI('route') +
      '<strong>' +
      (trips ? 'Ton premier trajet t’attend' : 'On part où ?') +
      '</strong>' +
      (trips
        ? 'Les trajets GPS arrivés à destination apparaîtront ici.'
        : 'Tes destinations apparaîtront après une comparaison. Tu peux aussi enregistrer Maison et Travail.');
    $('historyBody').append(e);
  }
  for (const v of values) {
    const b = document.createElement('button');
    b.className = 'history-item';
    const icon = document.createElement('span');
    icon.className = 'history-icon';
    icon.innerHTML = HCI('history');
    const copy = document.createElement('span');
    copy.className = 'history-copy';
    const title = document.createElement('span');
    title.textContent = v.label;
    const small = document.createElement('small');
    small.textContent = trips
      ? new Date(v.at).toLocaleDateString('fr-FR') +
        ' · ' +
        f(v.km) +
        ' km · ' +
        (v.savingAvailable === false ? 'gain à confirmer' : f(v.saving, 2) + ' € estimés')
      : 'Choisir cette destination';
    copy.append(title, small);
    const tail = document.createElement('span');
    tail.className = 'history-tail';
    tail.innerHTML = HCI('chevron');
    b.append(icon, copy, tail);
    b.onclick = () => useDestination(trips ? v.destination : v);
    $('historyBody').append(b);
  }
  modal('historyDialog');
}
function chooseFavourite(key) {
  if (places[key]) {
    useDestination(places[key]);
    return;
  }
  editPlace(key);
}
// Modifier Maison / Travail (appui long sur la carte de l'accueil, ou Réglages › Mes lieux) :
// remplacer par la destination actuelle, chercher un autre lieu, ou supprimer.
function editPlace(key) {
  pendingPlace = key;
  const name = key === 'home' ? 'Maison' : 'Travail',
    saved = places[key],
    p = endpoints.destination;
  $('placeTitle').textContent = saved ? 'Modifier ' + name : 'Enregistrer ' + name;
  $('placeDescription').textContent = saved
    ? 'Actuellement : ' + saved.label + (p ? '. Destination actuelle : ' + p.label + '.' : '.')
    : p
      ? 'Destination actuelle : ' + p.label
      : 'Cherche le lieu : il sera enregistré comme ' + name + '.';
  $('savePlace').hidden = !p;
  $('savePlace').disabled = !p;
  $('savePlace').textContent = saved
    ? 'Remplacer par la destination actuelle'
    : 'Enregistrer la destination actuelle';
  $('removePlace').hidden = !saved;
  modal('placeDialog');
}
function renderPlaceSettings() {
  $('settingsHomeSub').textContent = places.home ? shortPlace(places.home.label) : 'Ajouter';
  $('settingsWorkSub').textContent = places.work ? shortPlace(places.work.label) : 'Ajouter';
}
function renderBilan() {
  const now = new Date(),
    month = now.getFullYear() + '-' + now.getMonth();
  const current = completedTrips.filter((t) => {
    const d = new Date(t.at);
    return d.getFullYear() + '-' + d.getMonth() === month;
  });
  const total = current.reduce((n, t) => n + t.saving, 0),
    km = completedTrips.reduce((n, t) => n + t.km, 0);
  $('bilanVehicle').textContent = profile.name;
  $('bilanTotal').textContent = f(total, 2) + ' €';
  $('homeSavings').textContent = f(total, 2) + ' €';
  const goalPercent = Math.max(0, Math.min(100, (total / monthlyGoal) * 100));
  $('goalProgress').style.width = goalPercent + '%';
  renderHomeSummary(goalPercent, now);
  $('goalLabel').textContent =
    f(total, 2) +
    ' / ' +
    f(monthlyGoal, 0) +
    ' € · ' +
    current.length +
    ' trajet' +
    (current.length === 1 ? '' : 's') +
    ' ce mois-ci';
  $('badges').replaceChildren();
  for (const b of [
    { icon: 'leaf', title: 'Premier trajet', label: '1 trajet terminé', earned: completedTrips.length >= 1 },
    { icon: 'road', title: '100 km', label: 'parcourus', earned: km >= 100 },
    { icon: 'flag', title: '10 trajets', label: 'terminés', earned: completedTrips.length >= 10 },
  ]) {
    const el = document.createElement('div');
    el.className = 'badge' + (b.earned ? ' earned' : '');
    el.innerHTML =
      '<span>' + HCI(b.earned ? b.icon : 'lock') + '</span><strong>' + b.title + '</strong>' + b.label;
    $('badges').append(el);
  }
}
// Accueil (maquette validée, lab/maquettes/accueil) : salutation du copilote avec l'économie du mois
// dans la phrase, anneau d'objectif, lieux en couleur, récents avec le gain du dernier passage, mois en
// barres par semaine (feuille dépliée).
function shortPlace(label) {
  return String(label || '').split(' · ')[0];
}
const PLACE_COLORS = ['p1', 'p2', 'p3'];
function homeGreeting(now) {
  const h = now.getHours();
  return h >= 22 || h < 5 ? 'Bonne nuit' : h >= 18 ? 'Bonsoir' : 'Bonjour';
}
function vehicleShort() {
  const name = String(profile.name || '')
    .split(' · ')[0]
    .trim();
  return name ? 'Ta ' + name : 'Ta voiture';
}
function relativeDay(at, now = new Date()) {
  const d = new Date(at),
    days = Math.round((new Date(now).setHours(0, 0, 0, 0) - new Date(d).setHours(0, 0, 0, 0)) / 86400000);
  if (!Number.isFinite(days)) return '';
  if (days <= 0) return 'aujourd’hui';
  if (days === 1) return 'hier';
  if (days < 7) return 'il y a ' + days + ' jours';
  return d.toLocaleDateString('fr-FR', { day: 'numeric', month: 'short' });
}
// Dernier trajet terminé vers ce lieu (à moins de 300 m), pour afficher ce qu'il a fait gagner.
function lastTripTo(p) {
  for (let i = completedTrips.length - 1; i >= 0; i--) {
    const t = completedTrips[i],
      d = t.destination;
    if (d && Number.isFinite(d.lat) && HC.distance([d.lat, d.lon], [p.lat, p.lon]) < 300) return t;
  }
  return null;
}
function renderHomeSummary(goalPercent, now = new Date()) {
  const pct = Math.round(goalPercent),
    monthName = now.toLocaleDateString('fr-FR', { month: 'long' }),
    total = $('homeSavings').textContent;
  $('bilanButton').style.setProperty('--goal', String(pct));
  $('goalRingLabel').textContent = pct + ' %';
  $('bilanButton').setAttribute(
    'aria-label',
    'Mon bilan · ' + total + ' ce mois-ci · ' + pct + ' % de l’objectif',
  );
  $('homeGreeting').textContent = homeGreeting(now);
  $('homeSentence').firstChild.textContent = vehicleShort() + ' a déjà économisé ';
  $('homeHeroLabel').textContent = monthName;
  $('homeMiniSavings').textContent = total;
  $('homeMini').style.setProperty('--goal', String(pct));
  const month = 'Économisé en ' + monthName;
  $('bilanMonth').textContent = month;
  $('menuMonth').textContent = month;
  $('menuSavings').textContent = total;
  $('menuVehicle').textContent = profile.name || '';
  $('menuVehicleSub').textContent = [
    profile.name,
    Number.isFinite(profile.base) ? f(profile.base, 1) + ' L' : '',
  ]
    .filter(Boolean)
    .join(' · ');
  renderBilanDetails(now);
  $('homePlaceSub').textContent = places.home ? shortPlace(places.home.label) : 'Ajouter';
  $('workPlaceSub').textContent = places.work ? shortPlace(places.work.label) : 'Ajouter';
  $('homePlace').classList.toggle('empty', !places.home);
  $('workPlace').classList.toggle('empty', !places.work);
  // Récents : une couleur par lieu, le gain du dernier passage (« à confirmer » s'il est inconnu).
  const recents = $('homeRecents');
  recents.replaceChildren();
  destinations.slice(0, 3).forEach((d, i) => {
    const b = document.createElement('button'),
      dot = document.createElement('span'),
      copy = document.createElement('span'),
      name = document.createElement('b'),
      sub = document.createElement('small'),
      trip = lastTripTo(d);
    b.className = 'recent-row';
    dot.className = 'recent-dot ' + PLACE_COLORS[i % PLACE_COLORS.length];
    dot.innerHTML = HCI('pin');
    name.textContent = shortPlace(d.label);
    sub.textContent = [relativeDay(d.at, now), String(d.label || '').split(' · ')[1]]
      .filter(Boolean)
      .join(' · ');
    copy.className = 'recent-copy';
    copy.append(name, sub);
    b.append(dot, copy);
    if (trip) {
      const gain = document.createElement('span');
      gain.className = 'recent-gain' + (trip.savingAvailable === false ? ' unknown' : '');
      gain.textContent = trip.savingAvailable === false ? 'à confirmer' : '+' + f(trip.saving, 2) + ' €';
      b.append(gain);
    }
    b.onclick = () => useDestination(d);
    recents.append(b);
  });
  $('homeRecents').hidden = !destinations.length;
  // Mois (feuille dépliée) : total, barres par semaine du mois, objectif.
  const weeks = [0, 0, 0, 0, 0];
  for (const t of completedTrips) {
    const d = new Date(t.at);
    if (d.getFullYear() !== now.getFullYear() || d.getMonth() !== now.getMonth()) continue;
    weeks[Math.min(4, Math.floor((d.getDate() - 1) / 7))] += t.saving || 0;
  }
  const best = Math.max(...weeks, 0.01),
    current = Math.min(4, Math.floor((now.getDate() - 1) / 7));
  $('homeWeeks').replaceChildren(
    ...weeks.slice(0, current + 1).map((w) => {
      const bar = document.createElement('i');
      bar.style.height = Math.max(8, (w / best) * 100) + '%';
      if (w > 0) bar.className = 'on';
      return bar;
    }),
  );
  $('homeMonthLabel').textContent = monthName.charAt(0).toUpperCase() + monthName.slice(1);
  $('homeMonthTotal').textContent = total;
  $('homeMonthGoal').textContent =
    pct + ' % de ton objectif de ' + f(monthlyGoal, 0) + ' €' + (pct >= 100 ? ' · atteint' : '');
  if (typeof drawMarkers === 'function' && document.body.classList.contains('home')) drawMarkers();
}
// Recherche (maquette validée, lab/maquettes/recherche) : champ vide → Maison, Travail, Carte en
// raccourcis de couleur, puis les récents avec ce qu'ils ont fait gagner ; résultats tapés → un lieu déjà
// visité remonte en tête avec sa couleur et son gain, les autres avec leur distance à vol d'oiseau.
function searchDistance(p) {
  const o = endpoints.origin || (gps ? { lat: gps.lat, lon: gps.lon } : null);
  if (!o || !Number.isFinite(o.lat)) return '';
  const km = HC.distance([o.lat, o.lon], [p.lat, p.lon]) / 1000;
  return (km < 10 ? f(km, 1) : f(km, 0)) + ' km';
}
function knownPlace(p) {
  const i = destinations.findIndex((d) => HC.distance([d.lat, d.lon], [p.lat, p.lon]) < 300);
  if (i < 0) return null;
  const trip = lastTripTo(p),
    gain = trip && trip.savingAvailable !== false ? '+' + f(trip.saving, 2) + ' €' : '';
  return {
    color: PLACE_COLORS[i % PLACE_COLORS.length],
    gain,
    sub: 'Récent' + (trip ? ' · ' + relativeDay(trip.at) : ''),
    km: searchDistance(p),
  };
}
window.searchDistance = searchDistance;
window.searchResultExtras = knownPlace;
window.renderSearchShortcuts = (pickOnMap) => {
  const box = $('results');
  const chips = document.createElement('div');
  chips.className = 'search-chips';
  for (const [key, icon, label] of [
    ['home', 'home', 'Maison'],
    ['work', 'work', 'Travail'],
    ['map', 'map2d', 'Carte'],
  ]) {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'search-chip chip-' + key;
    b.innerHTML = '<span class="c">' + HCI(icon) + '</span>' + label;
    b.onclick = key === 'map' ? pickOnMap : () => chooseFavourite(key);
    chips.append(b);
  }
  box.append(chips);
  if (!destinations.length) return;
  const title = document.createElement('div');
  title.className = 'search-label';
  title.textContent = 'Récents';
  box.append(title);
  destinations.slice(0, 5).forEach((d, i) => {
    const b = document.createElement('button'),
      trip = lastTripTo(d);
    b.className = 'result';
    b.innerHTML =
      '<span class="result-icon known ' +
      PLACE_COLORS[i % PLACE_COLORS.length] +
      '">' +
      HCI('pin') +
      '</span><span class="result-copy"><b>' +
      escapeText(shortPlace(d.label)) +
      '</b><small>' +
      escapeText(relativeDay(d.at) || 'Récent') +
      '</small></span><span class="result-tail' +
      (trip && trip.savingAvailable !== false
        ? ' gain">+' + f(trip.saving, 2) + ' €'
        : '">' + searchDistance(d)) +
      '</span>';
    b.onclick = () => useDestination(d);
    box.append(b);
  });
};
// Options du trajet en pastilles : mêmes réglages que le profil (péages, gros axes).
function syncTripChips() {
  for (const [id, on] of [
    ['chipNoTolls', !!profile.noTolls],
    ['chipMainAxes', !!profile.forceMainAxes],
  ]) {
    $(id).classList.toggle('on', on);
    $(id).setAttribute('aria-pressed', String(on));
  }
  // Rappel du copilote : ce que l'Éco a fait gagner la dernière fois vers cette destination.
  const d = endpoints.destination,
    trip = d && Number.isFinite(d.lat) ? lastTripTo(d) : null;
  $('copilotTip').hidden = !(trip && trip.savingAvailable !== false && trip.saving > 0.005);
  if (!$('copilotTip').hidden)
    $('copilotTipText').innerHTML =
      '<b>La dernière fois, l’Éco t’a fait gagner <span class="nowrap">' +
      f(trip.saving, 2) +
      ' €</span>.</b> Je compare les trois routes.';
}
for (const [id, key] of [
  ['chipNoTolls', 'noTolls'],
  ['chipMainAxes', 'forceMainAxes'],
]) {
  $(id).onclick = () => {
    if (nav || $('calculate').disabled) return;
    profile[key] = !profile[key];
    invalidateRoutes();
    save();
    syncTripChips();
  };
}
// Bilan (maquette lab/maquettes/compte) : deux chiffres du mois, barres par semaine, derniers trajets
// avec leur gain (« à confirmer » s'il est inconnu).
function renderBilanDetails(now = new Date()) {
  const month = completedTrips.filter((t) => {
    const d = new Date(t.at);
    return d.getFullYear() === now.getFullYear() && d.getMonth() === now.getMonth();
  });
  $('bilanKm').textContent =
    f(
      month.reduce((n, t) => n + (t.km || 0), 0),
      0,
    ) + ' km';
  $('bilanCount').textContent = String(month.length);
  $('bilanWeeksMonth').textContent = now.toLocaleDateString('fr-FR', { month: 'long' });
  const weeks = [0, 0, 0, 0, 0];
  for (const t of month) weeks[Math.min(4, Math.floor((new Date(t.at).getDate() - 1) / 7))] += t.saving || 0;
  const best = Math.max(...weeks, 0.01),
    current = Math.min(4, Math.floor((now.getDate() - 1) / 7));
  $('bilanWeeks').replaceChildren(
    ...weeks.slice(0, Math.max(4, current + 1)).map((w, i) => {
      const col = document.createElement('div'),
        bar = document.createElement('i'),
        label = document.createElement('span');
      bar.style.height = Math.max(6, (w / best) * 100) + '%';
      if (w > 0) bar.className = 'on';
      label.textContent = 'S' + (i + 1);
      col.title = f(w, 2) + ' €';
      col.append(bar, label);
      return col;
    }),
  );
  const list = $('bilanRecent');
  list.replaceChildren();
  const recent = [...completedTrips].reverse().slice(0, 3);
  if (!recent.length) {
    const empty = document.createElement('p');
    empty.className = 'subtle';
    empty.textContent = 'Tes trajets GPS terminés apparaîtront ici, avec ce qu’ils t’ont fait gagner.';
    list.append(empty);
  }
  recent.forEach((t, i) => {
    const row = document.createElement('button'),
      dot = document.createElement('span'),
      copy = document.createElement('span'),
      name = document.createElement('b'),
      sub = document.createElement('small'),
      gain = document.createElement('span');
    row.type = 'button';
    row.className = 'recent-row';
    dot.className = 'recent-dot ' + PLACE_COLORS[i % PLACE_COLORS.length];
    dot.innerHTML = HCI('pin');
    name.textContent = t.label || 'Trajet';
    sub.textContent = [relativeDay(t.at, now), f(t.km || 0, 0) + ' km'].join(' · ');
    copy.className = 'recent-copy';
    copy.append(name, sub);
    gain.className = 'recent-gain' + (t.savingAvailable === false ? ' unknown' : '');
    gain.textContent = t.savingAvailable === false ? 'à confirmer' : '+' + f(t.saving || 0, 2) + ' €';
    row.append(dot, copy, gain);
    row.onclick = () => showHistory(true);
    list.append(row);
  });
}
// Transition recherche (Théo : « ça transitionne bizarrement ») : la page de saisie naît de la barre
// « Où va-t-on ? » (ou du panneau départ/arrivée) et s'y replie. Une forme de la couleur des panneaux
// passe d'un rectangle à l'autre (clip-path), le contenu apparaît en fondu par-dessus.
let morphAnchor = null;
function morphAnchorRect() {
  const el = document.body.classList.contains('home')
    ? document.querySelector('.home-search-row')
    : document.body.classList.contains('editing-trip')
      ? null
      : $('searchPanel');
  const r = el?.getBoundingClientRect();
  return r && r.width > 0 && r.height > 0
    ? { top: r.top, left: r.left, right: r.right, bottom: r.bottom }
    : null;
}
function morphShape(from, to, target = null) {
  if (!from || !to || reducedMotion()) return;
  const W = innerWidth,
    H = innerHeight,
    clip = (r, radius) =>
      'inset(' +
      Math.max(0, r.top) +
      'px ' +
      Math.max(0, W - r.right) +
      'px ' +
      Math.max(0, H - r.bottom) +
      'px ' +
      Math.max(0, r.left) +
      'px round ' +
      radius +
      'px)';
  const full = (r) => r.top <= 1 && r.bottom >= H - 1;
  // Ouverture : la page elle-même naît du rectangle de départ. Fermeture : une forme derrière le
  // panneau se replie sur lui.
  const ghost = target || document.createElement('div');
  if (!target) {
    ghost.className = 'morph-ghost';
    document.body.append(ghost);
  }
  ghost
    .animate([{ clipPath: clip(from, full(from) ? 0 : 22) }, { clipPath: clip(to, full(to) ? 0 : 22) }], {
      duration: 300,
      easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)',
    })
    .finished.finally(() => target || ghost.remove());
}
{
  let editing = document.body.classList.contains('editing-trip');
  new MutationObserver(() => {
    const now = document.body.classList.contains('editing-trip');
    if (now === editing) {
      morphAnchor = morphAnchorRect() || morphAnchor;
      return;
    }
    editing = now;
    const page = { top: 0, left: 0, right: innerWidth, bottom: innerHeight };
    if (now) {
      morphShape(morphAnchor, page, $('searchPanel'));
      $('searchPanel').classList.remove('morph-in');
      void $('searchPanel').offsetWidth;
      $('searchPanel').classList.add('morph-in');
    } else
      requestAnimationFrame(() => {
        const target = morphAnchorRect();
        morphShape(page, target);
        morphAnchor = target;
      });
  }).observe(document.body, { attributes: true, attributeFilter: ['class'] });
  // Position de départ tenue à jour (la barre de l'accueil bouge avec la feuille).
  new ResizeObserver(() => (morphAnchor = morphAnchorRect() || morphAnchor)).observe($('homePanel'));
  addEventListener('load', () => (morphAnchor = morphAnchorRect()));
}
// Trois hauteurs : réduit (la carte d'abord), au repos, déplié. Glisser la poignée ou la toucher.
const HOME_STATES = ['mini', 'rest', 'open'];
function setHomeState(state) {
  const panel = $('homePanel'),
    from = panel.getBoundingClientRect().height,
    previous = panel.dataset.homeState;
  panel.dataset.homeState = state;
  const to = panel.getBoundingClientRect().height;
  if (previous !== state && from && to && Math.abs(to - from) > 2 && !reducedMotion()) {
    panel.animate([{ height: from + 'px' }, { height: to + 'px' }], {
      duration: 280,
      easing: 'cubic-bezier(0.2, 0.8, 0.2, 1)',
    });
    panel.classList.remove('home-reveal');
    void panel.offsetWidth;
    panel.classList.add('home-reveal');
  }
  requestAnimationFrame(() => typeof measureOverlays === 'function' && measureOverlays());
}
{
  let start = null;
  const panel = $('homePanel');
  panel.addEventListener('pointerdown', (e) => {
    if (e.target.closest('button:not(#homeGrip), input')) return;
    start = { y: e.clientY, id: e.pointerId };
  });
  panel.addEventListener('pointerup', (e) => {
    if (!start || start.id !== e.pointerId) return;
    const dy = e.clientY - start.y,
      i = HOME_STATES.indexOf(panel.dataset.homeState);
    start = null;
    if (Math.abs(dy) < 30) return;
    setHomeState(HOME_STATES[Math.max(0, Math.min(2, i + (dy > 0 ? -1 : 1)))]);
  });
  panel.addEventListener('pointercancel', () => (start = null));
  $('homeGrip').onclick = () => setHomeState(panel.dataset.homeState === 'open' ? 'rest' : 'open');
  $('homeMini').onclick = () => setHomeState('rest');
}
function showBilan() {
  renderBilan();
  modal('bilanDialog');
}
function commitCompletedTrip() {
  if (!nav || nav.demo || !nav.arrived || !trace?.points || trace.points.length < 3) return null;
  if (nav.bilanRecorded) return nav.bilanReceipt || null;
  const existing = completedTrips.find((t) => t.id === nav.tripId);
  if (existing) {
    nav.bilanRecorded = true;
    return (nav.bilanReceipt = existing);
  }
  const gain = nav.bilanGain,
    available = !!gain?.available && Number.isFinite(gain.euros),
    record = {
      id: nav.tripId,
      at: new Date().toISOString(),
      label:
        (endpoints.origin?.label || 'Départ') +
        ' → ' +
        (nav.destination?.label || endpoints.destination?.label || 'Arrivée'),
      destination: { ...nav.destination },
      km: (nav.completedKm || 0) + nav.route.km,
      saving: available ? gain.euros : 0,
      savingAvailable: available,
      fuelEstimated: true,
      savingBasis: gain?.basis || 'unknown',
      totalCostAvailable: !!gain?.totalAvailable,
    },
    next = [...completedTrips, record].slice(-500);
  if (!UIStore.write('hc.completed', next)) {
    nav.bilanSaveFailed = true;
    return null;
  }
  completedTrips = next;
  nav.bilanRecorded = true;
  nav.bilanSaveFailed = false;
  nav.bilanReceipt = record;
  return record;
}
$('menuButton').onclick = () => modal('mainMenu');
$('bilanButton').onclick = showBilan;
$('homeHero').onclick = showBilan;
$('menuVehicle2').onclick = () => {
  $('settingsButton').onclick();
  setTimeout(() => $('vehicleCard')?.click(), 60);
};
$('homePick').onclick = () => {
  openPlanner();
  setTimeout(() => {
    $('destination').blur();
    closeSearch();
    pick = 'destination';
    $('mapPick').hidden = false;
    $('pickText').textContent = 'Touche la carte pour choisir la destination';
  }, 120);
};
$('openSearch').onclick = openPlanner;
$('menuPlan').onclick = openPlanner;
$('closePlanner').onclick = goHome;
$('resumeRoutes').onclick = () => {
  closePanels();
  document.body.classList.remove('home');
  drawMarkers();
  drawLines();
  setPlannerCollapsed(true);
  fitRoutes();
};
$('menuBilan').onclick = showBilan;
$('menuHistory').onclick = () => showHistory();
$('recentPlaces').onclick = () => showHistory();
$('menuDiagnostics').onclick = () => {
  modal('diagnostic');
  showDiagnostic();
};
$('menuAbout').onclick = () => modal('info');
// Appui long (≈ 0,55 s) sur Maison / Travail : proposer de modifier, sans lancer le trajet.
for (const [id, key] of [
  ['homePlace', 'home'],
  ['workPlace', 'work'],
]) {
  const el = $(id);
  let timer = 0,
    longPressed = false,
    start = null;
  el.addEventListener('pointerdown', (e) => {
    longPressed = false;
    start = [e.clientX, e.clientY];
    clearTimeout(timer);
    timer = setTimeout(() => {
      longPressed = true;
      navigator.vibrate?.(15);
      editPlace(key);
    }, 550);
  });
  el.addEventListener('pointermove', (e) => {
    if (start && Math.hypot(e.clientX - start[0], e.clientY - start[1]) > 10) clearTimeout(timer);
  });
  for (const t of ['pointerup', 'pointercancel', 'pointerleave'])
    el.addEventListener(t, () => clearTimeout(timer));
  el.addEventListener('contextmenu', (e) => e.preventDefault());
  el.onclick = (e) => {
    if (longPressed) {
      longPressed = false;
      e.preventDefault();
      return;
    }
    chooseFavourite(key);
  };
}
$('settingsHome').onclick = () => editPlace('home');
$('settingsWork').onclick = () => editPlace('work');
$('removePlace').onclick = () => {
  if (!pendingPlace) return;
  delete places[pendingPlace];
  UIStore.write('hc.places', places);
  renderBilan();
  renderPlaceSettings();
  $('placeDialog').close();
  toast((pendingPlace === 'home' ? 'Maison' : 'Travail') + ' supprimé.');
};
$('savePlace').onclick = () => {
  if (pendingPlace && endpoints.destination) {
    places[pendingPlace] = { ...endpoints.destination };
    UIStore.write('hc.places', places);
    renderBilan();
    renderPlaceSettings();
    $('placeDialog').close();
    toast((pendingPlace === 'home' ? 'Maison' : 'Travail') + ' enregistré.');
  }
};
// « Chercher un autre lieu » : la prochaine destination choisie est enregistrée pour ce lieu.
let placeTarget = null;
$('choosePlace').onclick = () => {
  placeTarget = { key: pendingPlace, before: JSON.stringify(endpoints.destination || null) };
  $('placeDialog').close();
  openPlanner();
  $('destination').value = '';
  toast(
    'Cherche le lieu : il sera enregistré comme ' + (pendingPlace === 'home' ? 'Maison' : 'Travail') + '.',
  );
};
function savePlaceTarget() {
  const d = endpoints.destination;
  if (!placeTarget || !d || !Number.isFinite(d.lat) || JSON.stringify(d) === placeTarget.before) return;
  places[placeTarget.key] = { ...d };
  UIStore.write('hc.places', places);
  toast((placeTarget.key === 'home' ? 'Maison' : 'Travail') + ' enregistré : ' + shortPlace(d.label) + '.');
  placeTarget = null;
  renderBilan();
  renderPlaceSettings();
}
// Réglages : carte véhicule (résumé du profil enregistré) ; la toucher déplie le formulaire.
function renderVehicleCard() {
  $('vehicleCardName').textContent = profile.name || 'Mon véhicule';
  $('vehicleCardMeta').textContent =
    'Classe ' + (String(profile.tollClass || 1) === '1' ? '1' : 'autre') + ' · ' + f(profile.mass, 0) + ' kg';
  $('vehicleCardBase').textContent = f(profile.base, 1) + ' L';
  $('vehicleCardPrice').textContent = f(profile.price, 2) + ' €';
}
$('vehicleCard').onclick = () => {
  $('vehicleEdit').open = true;
  $('vehicleEdit').scrollIntoView({ behavior: 'smooth', block: 'start' });
};
const openSettings = $('settingsButton').onclick;
$('settingsButton').onclick = () => {
  if ($('settingsButton').disabled) {
    toast('Attends la fin du calcul.');
    return;
  }
  closePanels();
  openSettings();
  renderVehicleCard();
  renderPlaceSettings();
  $('vehicleEdit').open = false;
  $('trafficSelected').hidden = true;
  $('settings').scrollTop = 0;
};
$('settingsShortcut').onclick = () => $('settingsButton').onclick();
$('bilanSettings').onclick = () => $('settingsButton').onclick();
$('bilanTrips').onclick = () => showHistory(true);
$('editGoal').onclick = () => {
  $('goalAmount').value = monthlyGoal;
  modal('goalDialog');
};
$('goalForm').onsubmit = (e) => {
  e.preventDefault();
  const value = Number($('goalAmount').value);
  if (!Number.isFinite(value) || value < 1 || value > 10000) return;
  monthlyGoal = value;
  UIStore.write('hc.goal', value);
  showBilan();
};
$('routeDetails').onclick = () => {
  const r = routes[chosen];
  if (!r) return;
  const gain = HC.savings(r, reference, profile),
    cost = HC.costBreakdown(r, profile),
    parts = r.savingsComponents;
  $('routeDetailBody').innerHTML =
    '<p class="detail-intro">' +
    escapeText(r.label || r.tag) +
    '</p><strong class="detail-total">' +
    (gain.available ? (gain.euros >= 0 ? '+' : '−') + f(Math.abs(gain.euros), 2) + ' €' : '—') +
    '</strong><p class="detail-subtitle">Gain total estimé vs Le plus rapide</p><div class="detail-grid three"><div>' +
    HCI('road') +
    '<strong>' +
    f(r.km, 0) +
    ' km</strong><small>distance</small></div><div>' +
    HCI('history') +
    '<strong>' +
    mins(r.seconds) +
    '</strong><small>durée estimée</small></div><div>' +
    HCI('fuel') +
    '<strong>' +
    f(r.energy.liters) +
    ' L</strong><small>carburant estimé</small></div></div><div class="detail-line">' +
    HCI('wallet') +
    'Carburant · ' +
    f(cost.fuelEuros, 2) +
    ' €</div><div class="detail-line">' +
    HCI('toll') +
    'Péages · ' +
    (cost.complete ? f(cost.tollEuros, 2) + ' €' : 'à confirmer') +
    '</div><div class="detail-line">' +
    HCI('wallet') +
    'Total · ' +
    (cost.complete ? f(cost.totalEuros, 2) + ' €' : 'à confirmer') +
    '</div><div class="detail-grid"><div>' +
    HCI('mountain') +
    '<strong>' +
    Math.round(r.elevation.ascent) +
    ' m</strong><small>dénivelé positif affiché</small></div><div>' +
    HCI('pin') +
    '<strong>' +
    f(r.roads.urbanKm) +
    ' km</strong><small>rues urbaines identifiées</small></div></div><p class="detail-toll">' +
    HCI('toll') +
    (cost.complete
      ? 'Tarifs classe 1 · grilles 2026 vérifiées le 23 octobre.'
      : 'Tarif incomplet : gain total indisponible.') +
    '</p><p class="notice">' +
    HCI('info') +
    'Estimation provisoire, non mesurée.</p><p class="subtle">' +
    escapeText($('selectedDetail').textContent) +
    '</p>' +
    (parts
      ? '<p class="subtle">Le gain associe effet de conduite et changement de route. Détail disponible dans les exports.</p>'
      : '');
  if (r.routingMix)
    $('routeDetailBody').innerHTML +=
      '<p class="subtle">Autoroute : ' +
      f(r.routingMix.motorwayKm, 0) +
      ' km · autres grands axes : ' +
      f(r.routingMix.mainRoadKm, 0) +
      ' km. Axes rapides gratuits, inclus dans ces catégories : ' +
      f(r.routingMix.freeFastKm, 0) +
      ' km.</p>';
  if (r.timeTradeoff)
    $('routeDetailBody').innerHTML +=
      '<p class="subtle">' +
      mins(r.timeTradeoff.secondsSaved) +
      ' gagnées pour ' +
      f(r.timeTradeoff.extraEuros, 2) +
      ' € de supplément total face au candidat Éco le moins cher.</p>';
  modal('routeDetailDialog');
};
$('detailChoose').onclick = () => startNavigation(false);
$('detailRelief').onclick = () => {
  closePanels();
  showDiagnostic();
};
const renderClassic = render;
render = function () {
  renderClassic();
  document.body.classList.toggle('has-routes', routes.length > 0);
  updateRoutePeek();
  for (const r of routes)
    r.color =
      r.rank === 'green'
        ? '#00b981'
        : r.rank === 'orange'
          ? '#f0a02c'
          : r.rank === 'red'
            ? '#ef685c'
            : '#8d95a4';
  drawLines();
  $('resumeRoutes').hidden = !routes.length;
  $('routeDetails').hidden = !routes.length;
  if (routes.length && !document.body.classList.contains('calculating')) {
    setPlannerCollapsed(true);
    $('routeStatus').textContent = routeStatusLine();
  }
};
// Le résumé court ne doit jamais masquer un avertissement (données incomplètes, calcul en échec…).
function routeStatusLine() {
  if (calculationError) return 'Le trajet précédent reste affiché. ' + calculationError;
  return ['Gains estimés · carburant + péages', ...routeWarnings].join(' · ');
}
const calculateClassic = calculate;
calculate = async function () {
  document.body.classList.remove('home');
  setPlannerCollapsed(false);
  await calculateClassic();
  if (routes.length && !nav) {
    setPlannerCollapsed(true);
    setRouteSheetState(false);
    $('routeSheetContent').scrollTop = 0;
    $('routeStatus').textContent = routeStatusLine();
    setTimeout(() => {
      if (!nav && !document.body.classList.contains('home')) fitRoutes();
    }, 0);
  }
  if (routes.length && !nav && !example && !calculationError && endpoints.destination) rememberDestination();
  // Compromis avant variante : recherche lancée seule quand une variante occupe la troisième place.
  if (
    routes.length &&
    !nav &&
    !calculationError &&
    !HC.rules(profile).extreme &&
    routes.some((r) => r.selectionRole === 'variant') &&
    compromiseIndex() < 0 &&
    !compromiseState.searched
  )
    setTimeout(() => !nav && searchCompromises(true), 400);
  measureOverlays();
};
// Affichage partiel (Rapide seul) pendant le calcul : montrer la carte et la liste.
window.onPartialRoutes = () => {
  setPlannerCollapsed(true);
  setRouteSheetState(false);
  setTimeout(() => {
    if (!nav && !document.body.classList.contains('home')) fitRoutes();
  }, 0);
};
const startClassic = startNavigation;
startNavigation = function (demo) {
  closePanels();
  startClassic(demo);
  if (nav) {
    nav.alternatives = routes.slice();
    nav.reference = reference;
    // Une variante grise n'est pas un gain certifié : elle n'alimente pas « Mon bilan ».
    nav.bilanGain =
      nav.route.selectionRole === 'variant'
        ? { available: false }
        : HC.savings(nav.route, reference, profile);
    nav.tripId =
      window.crypto?.randomUUID?.() || Date.now().toString(36) + '-' + Math.random().toString(36).slice(2);
  }
  measureOverlays();
};
const stopClassic = stopNavigation;
stopNavigation = function () {
  const session = nav;
  if (!session) return;
  $('arrivalCard').hidden = true;
  document.body.classList.remove('nav-arrived');
  const receipt = commitCompletedTrip();
  clearTimeout(session.arrivalTimer);
  stopClassic();
  closePanels();
  setRouteSheetState(false);
  goHome();
  renderBilan();
  measureOverlays();
  if (session.arrived && !session.demo) {
    if (receipt?.savingAvailable && receipt.saving > 0)
      toast('Arrivée · +' + f(receipt.saving, 2) + ' € estimés dans ton bilan');
    else if (session.bilanSaveFailed) toast('Trajet terminé · bilan non enregistré.');
    else if (receipt?.savingAvailable) toast('Trajet terminé · bilan mis à jour.');
    else toast('Trajet terminé · économie à confirmer.');
  }
};
$('stopNav').onclick = () => stopNavigation();
window.onNavigationArrived = (session) => {
  if (nav !== session || session.arrivalTimer) return;
  const receipt = commitCompletedTrip();
  renderBilan();
  showArrivalCard(session, receipt);
  session.arrivalTimer = setTimeout(() => {
    if (nav === session) stopNavigation();
  }, 9000);
};
// Arrivée (maquette lab/maquettes/guidage) : le copilote fête le gain du trajet. Démo ou gain inconnu :
// pas de chiffre inventé.
function showArrivalCard(session, receipt) {
  const name = shortPlace(session.destination?.label || endpoints.destination?.label || '');
  $('arrivalSub').textContent = [name, f(session.route.km, 0) + ' km', ROLE_NAMES[routeRole(session.route)]]
    .filter(Boolean)
    .join(' · ');
  const known = receipt && receipt.savingAvailable !== false;
  $('arrivalGain').textContent = session.demo
    ? 'Démo'
    : known
      ? (receipt.saving >= 0 ? '+' : '−') + f(Math.abs(receipt.saving), 2) + ' €'
      : 'à confirmer';
  $('arrivalMonth').textContent = session.demo
    ? 'Les démos ne comptent pas dans le bilan.'
    : $('goalLabel').textContent;
  $('arrivalCard').hidden = false;
  document.body.classList.add('nav-arrived');
  measureOverlays();
}
const backClassic = window.handleBack;
window.handleBack = () => {
  const open = [...document.querySelectorAll('dialog')].some((d) => d.open);
  if (open || nav) {
    backClassic();
    return;
  }
  if (!document.body.classList.contains('home')) {
    goHome();
    return;
  }
  backClassic();
};
// Close handlers also cover the newly added sheets.
document.querySelectorAll('[data-close]').forEach((b) => (b.onclick = () => $(b.dataset.close).close()));
document.body.classList.add('home');
drawMarkers();
drawLines();
$('resumeRoutes').hidden = !routes.length;
observer.observe($('homePanel'));
measureOverlays();

// Shared state for compact planning, touch focus and viewport changes.
function updateTripSummary() {
  const short = (value) => (value || '').split(',')[0];
  $('summaryOrigin').textContent = short(endpoints.origin?.label) || 'Départ';
  $('summaryDestination').textContent = short(endpoints.destination?.label) || 'Destination';
  $('summaryMode').textContent = profile.extreme ? 'Extrême' : 'Éco';
  syncTripChips();
  savePlaceTarget();
}
function setPlannerCollapsed(value) {
  if (!value) setRouteSheetState(false);
  updateTripSummary();
  document.body.classList.toggle('trip-collapsed', !!value && routes.length > 0);
  if (value) {
    document.body.classList.remove('editing-trip');
    $('origin').blur();
    $('destination').blur();
  }
  measureOverlays();
}
$('editTrip').onclick = () => {
  setPlannerCollapsed(false);
};
$('moreRoute').onclick = () => modal('routeOptions');
const showDetailClassic = $('routeDetails').onclick;
$('routeDetails').onclick = () => {
  closePanels();
  showDetailClassic();
};
const demoClassic = $('demo').onclick;
$('demo').onclick = () => {
  closePanels();
  demoClassic();
};
const diagClassic = $('diagnosticButton').onclick;
$('diagnosticButton').onclick = () => {
  closePanels();
  diagClassic();
};
$('model').onclick = () => modal('info');
for (const name of ['origin', 'destination']) {
  const focus = $(name).onfocus;
  $(name).onfocus = () => {
    document.body.classList.add('editing-trip');
    setPlannerCollapsed(false);
    if (focus) focus();
  };
  $(name).onblur = () => {
    setTimeout(() => {
      if (document.activeElement !== $('origin') && document.activeElement !== $('destination'))
        document.body.classList.remove('editing-trip');
    }, 0);
  };
}
const actualBack = window.handleBack;
window.handleBack = () => {
  if (document.body.classList.contains('editing-trip')) {
    $('origin').blur();
    $('destination').blur();
    closeSearch();
    document.body.classList.remove('editing-trip');
    if (routes.length) setPlannerCollapsed(true);
    return;
  }
  actualBack();
};
if (window.visualViewport) {
  const onViewport = () => {
    document.documentElement.style.setProperty('--visible-height', window.visualViewport.height + 'px');
    document.body.classList.toggle('compact-viewport', window.visualViewport.height < 500);
    measureOverlays();
  };
  window.visualViewport.addEventListener('resize', onViewport);
  onViewport();
}
const staticIcons = {
  heading: 'north',
  closePlanner: 'back',
  settingsShortcut: 'settings',
  locateOrigin: 'locate',
  swap: 'swap',
  recenter: 'locate',
  fit: 'expand',
  detailRelief: 'road',
};
for (const [id, icon] of Object.entries(staticIcons)) if (id !== 'detailRelief') $(id).innerHTML = HCI(icon);
for (const [id, icon] of [
  ['homePlace', 'home'],
  ['workPlace', 'work'],
  ['recentPlaces', 'history'],
]) {
  const el = $(id).querySelector?.('span');
  if (el) el.innerHTML = HCI(icon);
}
for (const [id, icon] of [
  ['menuPlan', 'route'],
  ['menuBilan', 'wallet'],
  ['settingsButton', 'car'],
  ['menuHistory', 'history'],
  ['menuDiagnostics', 'download'],
  ['menuAbout', 'info'],
  ['bilanSettings', 'car'],
  ['bilanTrips', 'history'],
]) {
  const el = $(id).querySelector?.('.menu-icon');
  if (el) el.innerHTML = HCI(icon);
  const arrow = $(id).querySelector?.('span:last-child');
  if (arrow) arrow.innerHTML = HCI('chevron');
}
document.querySelectorAll('[data-icon]').forEach((el) => (el.innerHTML = HCI(el.dataset.icon)));
// Pages plein écran : retour à gauche ; feuilles du bas : croix.
const pageDialogs =
  '.page-dialog, #info, #diagnostic, #elevationDialog, #routeDetailDialog, #tollDialog, #historyDialog';
document.querySelectorAll('.close').forEach((el) => {
  const page = !!el.closest(pageDialogs);
  el.innerHTML = HCI(page ? 'back' : 'close');
  el.setAttribute('aria-label', page ? 'Retour' : 'Fermer');
});
$('navigate').innerHTML = 'C’est parti <span>' + HCI('arrow') + '</span>';
updateRouteStory();
updateModeUI();
$('calculate').innerHTML = 'Comparer <span>' + HCI('arrow') + '</span>';
updateTripSummary();
// An edited destination or changed vehicle options must expose Compare again.
const invalidateClassic = invalidateRoutes;
invalidateRoutes = function () {
  invalidateClassic();
  document.body.classList.remove('has-routes');
  setPlannerCollapsed(false);
  $('routeDetails').hidden = true;
  $('resumeRoutes').hidden = true;
};
// The base map is visual only; route computation still uses the local RD5 graph.
function updatePerspective() {
  const inclined = typeof map.getPitch === 'function' && map.getPitch() > 5;
  $('perspective').innerHTML = HCI(inclined ? 'map2d' : 'map3d');
  $('perspective').setAttribute('title', inclined ? 'Vue 2D' : 'Vue 3D automatique');
  $('perspective').setAttribute('aria-pressed', String(inclined));
  $('perspective').setAttribute('aria-label', inclined ? 'Vue de dessus' : 'Incliner la carte');
}
if (typeof map.setPitch === 'function') {
  $('perspective').onclick = () => {
    if (map.setAutoPerspective) map.setAutoPerspective(map.getPitch() <= 5);
    else map.setPitch(map.getPitch() > 5 ? 0 : 55);
  };
  map.on('pitchend', updatePerspective);
  map.on('zoomend', updatePerspective);
  updatePerspective();
} else $('perspective').hidden = true;
let mapErrorCount = 0;
window.onMapLoadError = () => {
  if (++mapErrorCount === 4)
    toast('Fond de carte indisponible. Le tracé et le calcul local restent disponibles ; vérifie Internet.');
};
if (window.HCVectorUnavailable)
  setTimeout(() => toast('Carte classique : accélération graphique indisponible sur cet appareil.'), 1000);

$('stopNav').innerHTML = HCI('close');
$('navMore').onclick = () => modal('navOptions');
// Itinéraires en guidage (Théo : « il suivra le mode en question prioritairement mais propose les
// autres »). Les itinéraires comparés au départ sont gardés ; en choisir un autre bascule tout de suite
// si le véhicule est encore sur son tracé, sinon recalcule depuis la position actuelle dans ce mode.
const MODE_OF = (r) => (r.isBaseline ? 'fast' : r.selectionRole === 'compromise' ? 'comp' : routeRole(r));
function renderNavRoutes() {
  const session = nav;
  if (!session) return;
  const current = session.forceFast
    ? 'fast'
    : session.drivingMode === 'compromise'
      ? 'comp'
      : session.drivingMode === 'fast'
        ? 'fast'
        : MODE_OF(session.route);
  const list = $('navRoutesList'),
    known = session.alternatives || [];
  list.replaceChildren();
  for (const mode of ['eco', 'comp', 'fast']) {
    const r = known.find((x) => MODE_OF(x) === mode),
      g = r && !r.isBaseline && session.reference ? HC.savings(r, session.reference, profile) : null,
      b = document.createElement('button');
    b.type = 'button';
    b.className = 'compare-option role-' + mode + (mode === current ? ' active' : '');
    b.setAttribute('aria-pressed', String(mode === current));
    b.innerHTML =
      '<span class="compare-role">' +
      escapeText(ROLE_NAMES[mode]) +
      '</span><strong class="compare-time">' +
      (r ? escapeText(mins(r.seconds)) : '—') +
      '</strong><span class="compare-money' +
      (mode === 'fast' ? ' reference' : '') +
      '">' +
      (mode === current
        ? 'en cours'
        : mode === 'fast'
          ? 'référence'
          : g?.available
            ? '+' + f(g.euros, 2) + ' €'
            : r
              ? 'à confirmer'
              : 'à calculer') +
      '</span>';
    b.disabled = mode === current || (session.demo && !r);
    b.onclick = () => switchNavMode(mode, r);
    list.append(b);
  }
  $('navRoutesSay').innerHTML =
    'Je reste sur ' +
    withArticle(ROLE_NAMES[current]).replace(/^L’|^Le |^La /, (a) => a.toLowerCase()) +
    '. Tu peux changer : je repars de ta position.';
}
function switchNavMode(mode, candidate) {
  const session = nav;
  if (!session || session.arrived) return;
  $('navRoutes').close();
  // 1) Encore sur le tracé comparé : bascule immédiate (aussi en démo).
  const latest = session.lastPosition;
  if (candidate && latest) {
    const motion = new HCNavMotion(candidate),
      match = motion.match(latest, session.travelHeading?.heading(latest.time));
    if (match && match.meters < 25) {
      motion.push(latest, match, performance.now());
      session.route = candidate;
      session.motion = motion;
      session.camera = new HCNavCamera();
      session.progress = match.progress;
      session.lastMatch = match;
      session.step = 0;
      session.cruiseStep = null;
      session.announced = new Set();
      session.drivingMode = HCReroutePolicy.intent(candidate);
      session.forceFast = mode === 'fast' ? true : null;
      session.bilanGain =
        candidate.selectionRole === 'variant'
          ? { available: false }
          : HC.savings(candidate, reference, profile);
      $('navDriveMode').textContent = ROLE_NAMES[mode];
      syncDriveModeRole();
      routes = [candidate];
      chosen = 0;
      drawLines();
      toast(
        'Tu suis maintenant ' +
          withArticle(ROLE_NAMES[mode])
            .replace(/<\/?b>/g, '')
            .toLowerCase() +
          '.',
      );
      return;
    }
  }
  // 2) Sinon : recalcul depuis la position actuelle, en suivant ce mode.
  if (session.demo) {
    toast('En démo, le changement n’est possible qu’au départ du trajet.');
    return;
  }
  if (!latest || latest.accuracy > 30 || Date.now() - latest.time > 15000) {
    toast('Attends une position GPS récente et précise pour changer d’itinéraire.');
    return;
  }
  session.drivingMode = mode === 'comp' ? 'compromise' : mode === 'fast' ? 'fast' : 'eco';
  session.forceFast = mode === 'fast' ? true : mode === 'eco' ? false : null;
  $('navDriveMode').textContent = ROLE_NAMES[mode];
  syncDriveModeRole();
  recalculateNavigation(latest, true, 'mode_changed');
}
$('navRoutesButton').onclick = () => {
  renderNavRoutes();
  modal('navRoutes');
};
$('navSummary').onclick = () => !nav?.arrived && $('stepsButton').click();

// Guidage (maquette lab/maquettes/guidage, itération 3 ; décisions de Théo du 2026-11-18).
// Barre d'approche du bandeau et manœuvre imminente (≤ 80 m : bandeau à la couleur du mode).
const instructionClassic = updateNavigationInstruction;
updateNavigationInstruction = function (step, distance, index) {
  instructionClassic(step, distance, index);
  if (!nav) return;
  const cruise = $('navTop').classList.contains('cruise-instruction');
  nav.approach ||= {};
  if (!(index in nav.approach)) nav.approach[index] = Math.max(300, distance);
  const pct = cruise ? 0 : Math.max(0, Math.min(1, 1 - distance / nav.approach[index]));
  $('navApproach').firstElementChild.style.width = Math.round(pct * 100) + '%';
  $('navTop').classList.toggle('imminent', !cruise && distance <= 80);
};
// Vitesse : le conseil Éco à côté de la vitesse ; au-dessus, le copilote dit « lève le pied ».
const speedFeedbackClassic = updateSpeedFeedback;
updateSpeedFeedback = function (p = null, match = null) {
  speedFeedbackClassic(p, match);
  const label = $('speedAdvice').textContent,
    advice = Number((label.match(/\d+/) || [])[0]),
    state = $('navSpeedBubble').dataset.speedState;
  $('speedEco').hidden = !(advice > 0);
  $('speedEco').querySelector('b').textContent = advice > 0 ? String(advice) : '';
  const over = advice > 0 && (state === 'orange' || state === 'red');
  $('speedCoach').hidden = !over;
  if (over) $('speedCoach').lastElementChild.innerHTML = '<b>Lève le pied</b> : ' + advice + ' suffit ici.';
};
// Argent gagné en direct (décision de Théo) : le gain estimé du trajet, au prorata du chemin parcouru.
// Gain inconnu ou Rapide (la référence) : rien n'est affiché, jamais un chiffre inventé.
const metricsClassic = updateMetrics;
updateMetrics = function (progress) {
  metricsClassic(progress);
  if (!nav) return;
  const g = nav.bilanGain,
    total = nav.route.cumulative.at(-1) || 1,
    show = !!g?.available && !nav.route.isBaseline && g.euros > 0.005;
  $('navLive').hidden = !show;
  if (!show) return;
  const share = Math.max(0, Math.min(1, progress / total));
  $('navLiveAmount').textContent = '+' + f(g.euros * share, 2) + ' €';
  $('navLiveMode').textContent = 'en ' + (ROLE_NAMES[routeRole(nav.route)] || 'Éco');
};
$('navSteps').onclick = () => {
  $('navOptions').close();
  $('stepsButton').click();
};
$('navOptionsStop').onclick = () => {
  $('navOptions').close();
  $('stopNav').click();
};
$('navDiagnostic').onclick = () => {
  closePanels();
  showDiagnostic();
};

// Diagnostics, import/export and disclosure screens share the component family.
const showDiagnosticDA = showDiagnostic;
showDiagnostic = function () {
  showDiagnosticDA();
  $('exportPlan').disabled = !routes.length;
  const hasTrace = !!trace?.points?.length;
  $('exportTrace').disabled = !hasTrace;
  $('exportGpx').disabled = !hasTrace;
  $('traceStatus').textContent = hasTrace
    ? (trace.simulated ? 'Dernière trace : démonstration simulée' : 'Dernière trace GPS locale') +
      ' · ' +
      trace.points.length +
      ' positions'
    : 'Aucune trace enregistrée. Démarre un trajet GPS pour enregistrer ta trace.';
};

$('navSettings').onclick = () => $('settingsButton').onclick();

renderBilan();

// Appearance is independent of route costs and is applied without reloading tiles.
// Variables --hc-* de l'interface, produites par les paramètres validés au labo (hc-params.js).
function applyThemeTokens(mode) {
  if (!window.HCParams || !window.HCTokensFromParams) return;
  const tokens = HCTokensFromParams(HCParams, mode === 'night' ? 'night' : 'day');
  for (const [k, v] of Object.entries(tokens)) document.documentElement.style.setProperty(k, v);
}
applyThemeTokens(document.body.dataset.theme);
let appearanceMode = UIStore.read('hc.appearance', 'auto'),
  tunnelTheme = UIStore.read('hc.tunnelTheme', true),
  appearanceTunnel = false;
if (!['auto', 'day', 'night'].includes(appearanceMode)) appearanceMode = 'auto';
$('appearanceMode').value = appearanceMode;
{
  const select = $('appearanceMode'),
    segmented = document.createElement('div');
  segmented.className = 'segmented';
  segmented.setAttribute('role', 'radiogroup');
  segmented.setAttribute('aria-label', 'Thème de la carte');
  for (const [value, label] of [
    ['auto', 'Auto'],
    ['day', 'Jour'],
    ['night', 'Nuit'],
  ]) {
    const b = document.createElement('button');
    b.type = 'button';
    b.dataset.value = value;
    b.textContent = label;
    b.setAttribute('role', 'radio');
    b.onclick = () => {
      select.value = value;
      select.dispatchEvent(new Event('change'));
      syncSegmented();
    };
    segmented.append(b);
  }
  select.after(segmented);
  select.classList.add('segmented-source');
  window.syncSegmented = () =>
    segmented.querySelectorAll('button').forEach((b) => {
      const on = b.dataset.value === select.value;
      b.classList.toggle('on', on);
      b.setAttribute('aria-checked', String(on));
    });
  syncSegmented();
}
$('tunnelTheme').checked = tunnelTheme;
window.updateAppearance = (p = null, match = null) => {
  if (!nav) appearanceTunnel = false;
  else if (
    p &&
    match &&
    p.accuracy <= 30 &&
    Date.now() - p.time < 6000 &&
    p.time <= Date.now() + 2000 &&
    match.meters <= Math.max(10, Math.min(25, p.accuracy * 1.5))
  ) {
    const value = HCAppearance.tunnelAt(nav.route, match);
    if (value !== null) appearanceTunnel = value;
  }
  const center = map.m?.getCenter?.(),
    point =
      gps && Number.isFinite(gps.lat)
        ? gps
        : endpoints.origin || { lat: center?.lat ?? 43.2951, lon: center?.lng ?? -0.3708 },
    state = HCAppearance.state(
      appearanceMode,
      Date.now(),
      point.lat,
      point.lon,
      appearanceTunnel,
      tunnelTheme,
    ),
    next = state.night ? 'night' : 'day';
  $('appearanceStatus').textContent =
    state.reason === 'tunnel'
      ? 'Nuit · tunnel détecté sur le trajet'
      : appearanceMode === 'auto'
        ? (state.night ? 'Nuit' : 'Jour') + ' · lever et coucher du soleil calculés pour ta position'
        : 'Thème ' +
          (state.night ? 'nuit' : 'jour') +
          ' permanent' +
          (tunnelTheme ? ' · tunnels automatiques' : '');
  applyThemeTokens(next);
  if (document.body.dataset.theme !== next) {
    document.body.dataset.theme = next;
    document.documentElement.style.colorScheme = next === 'night' ? 'dark' : 'light';
    document.querySelector('meta[name="theme-color"]').content = state.night ? '#171f2a' : '#f8faf8';
    map.setNightMode?.(state.night);
    N?.setAppearance?.(state.night);
    drawLines();
  }
};
$('appearanceMode').onchange = () => {
  appearanceMode = $('appearanceMode').value;
  UIStore.write('hc.appearance', appearanceMode);
  updateAppearance();
};
$('tunnelTheme').onchange = () => {
  tunnelTheme = $('tunnelTheme').checked;
  UIStore.write('hc.tunnelTheme', tunnelTheme);
  updateAppearance();
};
setInterval(() => updateAppearance(), 30000);
map.on?.('moveend', () => updateAppearance());
updateAppearance();
