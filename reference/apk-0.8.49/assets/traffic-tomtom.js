(function (e) {
  "use strict";
  const t = 12e4,
    o = 5e4,
    n = 800;
  function i({
    map: i,
    request: a,
    document: r = e.document,
    now: s = Date.now,
    setTimer: l = e.setTimeout.bind(e),
    clearTimer: c = e.clearTimeout.bind(e),
    onState: u = () => {},
  }) {
    const f = (e) => r.getElementById(e);
    let m = true,
      d = false,
      T = null,
      v = null,
      b = false,
      w = 0,
      p = false,
      g = false,
      h = null,
      y = null,
      E = false,
      C = null;
    const x = () => !!f("trafficEnabled").checked;
    const k = () => i.getTrafficView?.() || { widthMeters: 1 / 0 };
    const q = () => {
      const e = k();
      return (
        m &&
        x() &&
        Number.isFinite(e.widthMeters) &&
        e.widthMeters > 0 &&
        e.widthMeters <= o
      );
    };
    function S() {
      const e =
          q() &&
          v?.viewAllowed !== false &&
          v?.configured &&
          !b &&
          ["ready", "live"].includes(v.state),
        o = e && E && !g;
      if (!e) C = null;
      else if (o) C = { generation: v.generation, epoch: Math.floor(s() / t) };
      i.setTomTomTraffic?.(C);
      i.setTrafficTileLoading?.(!!o);
      const n = {
        absent: "Ajoute une clé pour activer le trafic étendu.",
        ready: "Connexion à TomTom…",
        live: "TomTom connecté · actualisation toutes les 2 min",
        auth: "TomTom refuse l’accès (HTTP 401/403). Vérifie la clé et l’activation de Traffic Orbis dans ton compte.",
        quota: "Quota TomTom atteint · données publiques conservées.",
        network: "TomTom indisponible · données publiques conservées.",
        budget: "Pause des requêtes · données publiques conservées.",
        storage: "Clé inaccessible · saisis-la à nouveau.",
      };
      f("tomtomStatus").textContent = !x()
        ? "Trafic masqué"
        : !q()
          ? "Zoome pour voir le trafic · largeur maximale 50 km"
          : b
            ? "Connexion indisponible · données publiques conservées."
            : n[v?.state] || "Vérification de la connexion…";
      f("tomtomRemove").hidden = !v?.configured;
      f("tomtomRemove").textContent = v?.builtin
        ? "Désactiver la clé intégrée"
        : "Supprimer la clé";
      f("tomtomSave").disabled = d;
      i.tomtomTrafficState = { ...v, failed: b, active: m, viewAllowed: q() };
      u();
    }
    const L = () => ({ ...k(), allowed: q(), enabled: m && x() });
    const M = (e, t) =>
      [
        "west",
        "south",
        "east",
        "north",
        "widthMeters",
        "allowed",
        "enabled",
      ].every((o) => Object.is(e[o], t[o]));
    async function A(e = {}) {
      if (g && !e.key && !e.remove) {
        p = true;
        return;
      }
      if (d) {
        p = true;
        return;
      }
      d = true;
      const t = ++w,
        o = L();
      S();
      try {
        const n = await a("trafficConfig", {
          ...e,
          enabled: o.enabled,
          view: o,
        });
        if (t === w) {
          v = n;
          b = false;
          E = M(o, L()) && o.allowed;
          if (!M(o, L())) p = true;
        }
      } catch (o) {
        if (t === w) {
          E = false;
          b = true;
          f("tomtomError").textContent = e.key
            ? "La clé n’a pas pu être enregistrée. Vérifie la saisie puis réessaie."
            : "Connexion indisponible.";
        }
      } finally {
        d = false;
        c(T);
        if (p && m) {
          p = false;
          E = false;
          S();
          A();
        } else {
          S();
          if (m) T = l(() => A(), 15e3);
        }
      }
    }
    function R() {
      E = false;
      S();
      A();
    }
    f("tomtomSave").onclick = () => {
      const e = f("tomtomKey"),
        t = e.value.trim();
      if (!/^[A-Za-z0-9_-]{16,128}$/.test(t)) {
        f("tomtomError").textContent =
          "Colle la clé API complète de ton compte TomTom.";
        return;
      }
      if (d) return;
      e.value = "";
      f("tomtomError").textContent = "";
      A({ key: t });
    };
    f("tomtomRemove").onclick = () => {
      if (!d) {
        f("tomtomKey").value = "";
        f("tomtomError").textContent = "";
        A({ remove: true });
      }
    };
    f("trafficEnabled").addEventListener("change", R);
    function V(e) {
      if (!e?.originalEvent) return;
      g = true;
      E = false;
      c(h);
      S();
    }
    function z() {
      if (!g) {
        S();
        if (y == null)
          y = l(() => {
            y = null;
            A();
          }, 1e3);
        return;
      }
      c(h);
      S();
      h = l(() => {
        g = false;
        R();
      }, n);
    }
    i.on?.("movestart", V);
    i.on?.("zoomstart", V);
    i.on?.("rotatestart", V);
    i.on?.("pitchstart", V);
    i.on?.("move", () => {
      if (!q()) S();
    });
    i.on?.("moveend", z);
    i.on?.("resize", z);
    f("trafficButton").addEventListener?.("click", () => {
      if (m && x()) R();
    });
    f("trafficRefresh").addEventListener?.("click", R);
    i.onTomTomError = () => {
      b = true;
      i.setTomTomTraffic?.(null);
      S();
    };
    A();
    return {
      pause() {
        m = false;
        E = false;
        w++;
        c(T);
        c(h);
        c(y);
        y = null;
        S();
      },
      resume() {
        m = true;
        E = false;
        g = false;
        if (!d) A();
        else T = l(() => A(), 1e3);
      },
      getState: () => ({ active: m, busy: d, state: v, failed: b }),
    };
  }
  e.HCTomTom = { create: i, TTL: t, MAX_WIDTH: o, SETTLE: n };
})(typeof window !== "undefined" ? window : globalThis);
