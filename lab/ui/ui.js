/*
 * Pilotage des deux cadres : chaque écran est une suite d'instructions évaluées dans l'app (mêmes
 * fonctions que l'app : calculate, startNavigation…). Les deux cadres reçoivent les mêmes instructions.
 */
(function () {
  'use strict';
  const $ = (id) => document.getElementById(id);
  const TRIP = `endpoints.origin = { lat: 43.318236, lon: -0.356401, label: 'Pau · Place Royale' };
    endpoints.destination = { lat: 43.4929, lon: -1.4748, label: 'Bayonne · Centre' };`;
  const close = `document.querySelectorAll('dialog[open]').forEach((d) => d.close());`;
  const SCREENS = {
    Accueil: `${close} if (nav) stopNavigation(); goHome();`,
    Menu: `${close} document.getElementById('mainMenu').showModal();`,
    Bilan: `${close} document.getElementById('bilanDialog').showModal();`,
    Recherche: `${close} document.getElementById('openSearch').click();`,
    Choix: `${close} if (nav) stopNavigation(); ${TRIP} await calculate(); setRouteSheetState?.(false);`,
    'Choix ouvert': `${close} if (nav) stopNavigation(); ${TRIP} await calculate(); setRouteSheetState?.(true);`,
    Réglages: `${close} document.getElementById('settingsButton').click();`,
    Guidage: `${close} if (!routes.length) { ${TRIP} await calculate(); } if (!nav) document.getElementById('demo').click(); await new Promise((r) => setTimeout(r, 4000));`,
    'Options guidage': `${close} document.getElementById('navMore').click();`,
    Étapes: `${close} document.getElementById('stepsButton').click();`,
  };
  let themes = [],
    current = 'Accueil';
  const frames = () => [$('leftFrame'), $('rightFrame')];
  async function run(frame, code) {
    const w = frame.contentWindow;
    await new Promise((r) => {
      const ready = () => (w.eval?.("typeof calculate === 'function'") ? r() : setTimeout(ready, 200));
      ready();
    });
    return w.eval(`(async () => { ${code} })()`);
  }
  async function show(name) {
    current = name;
    for (const b of $('screens').querySelectorAll('button')) b.setAttribute('aria-pressed', b.textContent === name);
    $('status').textContent = 'Chargement…';
    try {
      await Promise.all(frames().map((f) => run(f, SCREENS[name])));
      $('status').textContent = '';
    } catch (e) {
      $('status').textContent = 'Erreur : ' + e.message;
    }
  }
  function load() {
    const night = $('night').getAttribute('aria-pressed') === 'true';
    for (const [side, frame] of [['left', $('leftFrame')], ['right', $('rightFrame')]]) {
      const id = $(side).value;
      $(side + 'Name').textContent = themes.find((t) => t.id === id)?.name || id;
      frame.onload = () => {
        try {
          frame.contentWindow.localStorage.setItem('hc.appearance', JSON.stringify(night ? 'night' : 'day'));
        } catch (_) {}
      };
      frame.src = '/?uitheme=' + id + '&n=' + Date.now();
    }
    // Le thème jour/nuit est lu au démarrage : on recharge une fois après l'avoir écrit.
    setTimeout(() => {
      for (const f of frames()) f.contentWindow.location.reload();
      setTimeout(() => show(current), 3500);
    }, 1200);
  }
  (async () => {
    themes = await (await fetch('themes.json')).json();
    for (const side of ['left', 'right']) {
      for (const t of themes) $(side).add(new Option(t.name, t.id));
      $(side).onchange = load;
    }
    $('right').value = themes[1]?.id || themes[0].id;
    for (const name of Object.keys(SCREENS)) {
      const b = document.createElement('button');
      b.textContent = name;
      b.onclick = () => show(name);
      $('screens').append(b);
    }
    $('night').onclick = () => {
      $('night').setAttribute('aria-pressed', $('night').getAttribute('aria-pressed') !== 'true');
      load();
    };
    load();
  })();
  window.labUi = { show, run, frames };
})();
