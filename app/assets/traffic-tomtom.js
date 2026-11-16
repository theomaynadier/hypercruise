/* Display only: no planner, ETA, vehicle or route access. */
(function (root) {
  'use strict';
  const TTL = 120000,
    MAX_WIDTH = 50000,
    SETTLE = 800;
  function create({
    map,
    request,
    document: doc = root.document,
    now = Date.now,
    setTimer = root.setTimeout.bind(root),
    clearTimer = root.clearTimeout.bind(root),
    onState = () => {},
  }) {
    const $ = (id) => doc.getElementById(id);
    let active = true,
      busy = false,
      timer = null,
      state = null,
      failed = false,
      serial = 0,
      queued = false,
      gesture = false,
      settleTimer = null,
      autoTimer = null,
      confirmed = false,
      shown = null;
    const enabled = () => !!$('trafficEnabled').checked;
    const view = () => map.getTrafficView?.() || { widthMeters: Infinity };
    const eligible = () => {
      const v = view();
      return (
        active &&
        enabled() &&
        Number.isFinite(v.widthMeters) &&
        v.widthMeters > 0 &&
        v.widthMeters <= MAX_WIDTH
      );
    };
    function draw() {
      const ready =
          eligible() &&
          state?.viewAllowed !== false &&
          state?.configured &&
          !failed &&
          ['ready', 'live'].includes(state.state),
        loading = ready && confirmed && !gesture;
      if (!ready) shown = null;
      else if (loading) shown = { generation: state.generation, epoch: Math.floor(now() / TTL) };
      map.setTomTomTraffic?.(shown);
      map.setTrafficTileLoading?.(!!loading);
      const labels = {
        absent: 'Ajoute une clé pour activer le trafic étendu.',
        ready: 'Connexion à TomTom…',
        live: 'TomTom connecté · actualisation toutes les 2 min',
        auth: 'TomTom refuse l’accès (HTTP 401/403). Vérifie la clé et l’activation de Traffic Orbis dans ton compte.',
        quota: 'Quota TomTom atteint · données publiques conservées.',
        network: 'TomTom indisponible · données publiques conservées.',
        budget: 'Pause des requêtes · données publiques conservées.',
        storage: 'Clé inaccessible · saisis-la à nouveau.',
      };
      $('tomtomStatus').textContent = !enabled()
        ? 'Trafic masqué'
        : !eligible()
          ? 'Zoome pour voir le trafic · largeur maximale 50 km'
          : failed
            ? 'Connexion indisponible · données publiques conservées.'
            : labels[state?.state] || 'Vérification de la connexion…';
      $('tomtomRemove').hidden = !state?.configured;
      $('tomtomRemove').textContent = state?.builtin ? 'Désactiver la clé intégrée' : 'Supprimer la clé';
      $('tomtomSave').disabled = busy;
      map.tomtomTrafficState = { ...state, failed, active, viewAllowed: eligible() };
      onState();
    }
    const snapshot = () => ({ ...view(), allowed: eligible(), enabled: active && enabled() });
    const sameView = (a, b) =>
      ['west', 'south', 'east', 'north', 'widthMeters', 'allowed', 'enabled'].every((k) =>
        Object.is(a[k], b[k]),
      );
    async function sync(payload = {}) {
      if (gesture && !payload.key && !payload.remove) {
        queued = true;
        return;
      }
      if (busy) {
        queued = true;
        return;
      }
      busy = true;
      const token = ++serial,
        sent = snapshot();
      draw();
      try {
        const result = await request('trafficConfig', { ...payload, enabled: sent.enabled, view: sent });
        if (token === serial) {
          state = result;
          failed = false;
          confirmed = sameView(sent, snapshot()) && sent.allowed;
          if (!sameView(sent, snapshot())) queued = true;
        }
      } catch (e) {
        if (token === serial) {
          confirmed = false;
          failed = true;
          $('tomtomError').textContent = payload.key
            ? 'La clé n’a pas pu être enregistrée. Vérifie la saisie puis réessaie.'
            : 'Connexion indisponible.';
        }
      } finally {
        busy = false;
        clearTimer(timer);
        if (queued && active) {
          queued = false;
          confirmed = false;
          draw();
          sync();
        } else {
          draw();
          if (active) timer = setTimer(() => sync(), 15000);
        }
      }
    }
    function refresh() {
      confirmed = false;
      draw();
      sync();
    }
    $('tomtomSave').onclick = () => {
      const input = $('tomtomKey'),
        key = input.value.trim();
      if (!/^[A-Za-z0-9_-]{16,128}$/.test(key)) {
        $('tomtomError').textContent = 'Colle la clé API complète de ton compte TomTom.';
        return;
      }
      if (busy) return;
      input.value = '';
      $('tomtomError').textContent = '';
      sync({ key });
    };
    $('tomtomRemove').onclick = () => {
      if (!busy) {
        $('tomtomKey').value = '';
        $('tomtomError').textContent = '';
        sync({ remove: true });
      }
    };
    $('trafficEnabled').addEventListener('change', refresh);
    function moveStart(e) {
      if (!e?.originalEvent) return;
      gesture = true;
      confirmed = false;
      clearTimer(settleTimer);
      draw();
    }
    function moveEnd() {
      if (!gesture) {
        draw();
        if (autoTimer == null)
          autoTimer = setTimer(() => {
            autoTimer = null;
            sync();
          }, 1000);
        return;
      }
      clearTimer(settleTimer);
      draw();
      settleTimer = setTimer(() => {
        gesture = false;
        refresh();
      }, SETTLE);
    }
    map.on?.('movestart', moveStart);
    map.on?.('zoomstart', moveStart);
    map.on?.('rotatestart', moveStart);
    map.on?.('pitchstart', moveStart);
    map.on?.('move', () => {
      if (!eligible()) draw();
    });
    map.on?.('moveend', moveEnd);
    map.on?.('resize', moveEnd);
    $('trafficSettings').addEventListener?.('toggle', () => {
      if ($('trafficSettings').open && active && enabled()) refresh();
    });
    $('trafficRefresh').addEventListener?.('click', refresh);
    map.onTomTomError = () => {
      failed = true;
      map.setTomTomTraffic?.(null);
      draw();
    };
    sync();
    return {
      pause() {
        active = false;
        confirmed = false;
        serial++;
        clearTimer(timer);
        clearTimer(settleTimer);
        clearTimer(autoTimer);
        autoTimer = null;
        draw();
      },
      resume() {
        active = true;
        confirmed = false;
        gesture = false;
        if (!busy) sync();
        else timer = setTimer(() => sync(), 1000);
      },
      getState: () => ({ active, busy, state, failed }),
    };
  }
  root.HCTomTom = { create, TTL, MAX_WIDTH, SETTLE };
})(typeof window !== 'undefined' ? window : globalThis);
