(function (e) {
  "use strict";
  const t = 15 * 60 * 1e3,
    i = () => ({ type: "FeatureCollection", features: [] });
  function r(e, i = Date.now()) {
    const r = (e) =>
      Array.isArray(e) &&
      e.length === 2 &&
      e.every(Number.isFinite) &&
      e[0] >= -180 &&
      e[0] <= 180 &&
      e[1] >= -85 &&
      e[1] <= 85;
    const n = new Map();
    for (const s of e?.features || []) {
      const e = s.properties,
        o = s.geometry,
        a = o?.coordinates;
      if (
        !e ||
        !["slow", "jam"].includes(e.status) ||
        !Number.isFinite(e.observedAt) ||
        e.observedAt > i + 12e4 ||
        i - e.observedAt > t
      )
        continue;
      const f = o?.type === "Point" && r(a),
        c =
          o?.type === "LineString" &&
          Array.isArray(a) &&
          a.length >= 2 &&
          a.length < 5e3 &&
          a.every(r);
      if (!f && !c) continue;
      const u = e.id || JSON.stringify(a) + ":" + e.road;
      const l = n.get(u);
      if (!l || l.properties.observedAt < e.observedAt) n.set(u, s);
    }
    return { type: "FeatureCollection", features: [...n.values()] };
  }
  function n({
    map: n,
    request: s,
    document: o = e.document,
    storage: a = e.localStorage,
    setTimer: f = e.setTimeout.bind(e),
    clearTimer: c = e.clearTimeout.bind(e),
    now: u = Date.now,
  }) {
    const l = (e) => o.getElementById(e);
    let d = true,
      m = true,
      g = false,
      b = 0,
      h = null,
      v = null,
      p = null,
      T = false,
      y = false,
      w = false,
      A = 0;
    try {
      d = a.getItem("hc.traffic") !== "off";
    } catch (e) {}
    function C() {
      const e = d ? r(p, u()) : i();
      n.setTrafficData?.(e);
      const s = l("trafficStatus"),
        o = l("trafficButton");
      l("trafficEnabled").checked = d;
      o.setAttribute("aria-pressed", String(d));
      let a;
      if (!d) a = "Trafic masqué";
      else if (T)
        a = e.features.length
          ? "Connexion perdue · dernières mesures visibles"
          : "Trafic indisponible · réessai automatique";
      else if (!p) a = g ? "Chargement du trafic…" : "Trafic · en attente";
      else if (!p.supported) a = "Pas de couverture dans cette zone";
      else if (!p.measured) a = "Aucune mesure récente dans cette zone";
      else {
        const e = (p.sources || [])
          .map((e) => e.observedAt)
          .filter(
            (e) =>
              Number.isFinite(e) && e > 0 && u() - e <= t && e <= u() + 12e4,
          );
        a = e.length
          ? "Mesures à " +
            new Date(Math.min(...e)).toLocaleTimeString("fr-FR", {
              hour: "2-digit",
              minute: "2-digit",
            })
          : "Mesures expirées";
        if (p.failed) a += " · flux partiellement indisponible";
      }
      const f = n.tomtomTrafficState;
      if (d && f?.configured && f.active)
        if (f.viewAllowed === false)
          a = "Zoome pour voir le trafic TomTom · largeur maximale 50 km";
        else if (!f.failed && f.state === "live")
          a = "TomTom connecté · couverture selon les routes";
        else if (!f.failed && f.state === "ready")
          a = "TomTom · connexion en cours";
        else a = "TomTom indisponible · données publiques ci-dessous";
      s.textContent = a;
      o.title = a;
      o.setAttribute("aria-label", "Trafic : " + a);
      o.dataset.state = e.features.length
        ? "alerts"
        : d &&
            p?.measured &&
            !T &&
            (p.sources || []).some(
              (e) =>
                e.observedAt > 0 &&
                u() - e.observedAt <= t &&
                e.observedAt <= u() + 12e4,
            )
          ? "live"
          : "unknown";
      l("trafficCount").textContent = e.features.length
        ? e.features.length +
          " zone" +
          (e.features.length > 1 ? "s" : "") +
          " de ralentissement mesurée" +
          (e.features.length > 1 ? "s" : "") +
          " sur la carte"
        : "Les zones sans mesure ne sont pas considérées comme fluides.";
      if (
        d &&
        f?.configured &&
        f.active &&
        f.viewAllowed !== false &&
        !f.failed &&
        f.state === "live"
      )
        o.dataset.state = "live";
      if (f?.configured)
        l("trafficCount").textContent =
          "Données publiques : " + l("trafficCount").textContent;
      l("trafficRefresh").disabled = g || !d;
      l("trafficSelected").hidden = true;
    }
    function x() {
      c(h);
      if (m && d && !y) h = f(() => S(), 6e4);
    }
    async function S() {
      if (!m || !d || g || y) return;
      const e = n.getTrafficBounds?.();
      if (!e) {
        T = true;
        C();
        x();
        return;
      }
      g = true;
      A = u();
      const t = ++b;
      C();
      try {
        const i = await s("traffic", e);
        if (t === b && m && d && !y) {
          p = i;
          T = false;
        }
      } catch (e) {
        if (t === b) T = true;
      } finally {
        g = false;
        if (!y) {
          C();
          if (w && m && d) {
            w = false;
            S();
          } else x();
        }
      }
    }
    function F() {
      if (y) return;
      C();
    }
    function M(e) {
      C();
      if (e) {
        const t = e.properties,
          i = l("trafficSelected");
        i.hidden = false;
        i.textContent =
          (t.status === "jam" ? "Bouchon" : "Ralentissement") +
          " · " +
          t.road +
          (t.direction ? " · " + t.direction : "") +
          (t.sectionMeters
            ? " · tronçon mesuré " +
              (t.sectionMeters >= 1e3
                ? (t.sectionMeters / 1e3).toLocaleString("fr-FR", {
                    maximumFractionDigits: 1,
                  }) + " km"
                : t.sectionMeters + " m")
            : " · limites du tronçon indisponibles") +
          " · mesure à " +
          new Date(t.observedAt).toLocaleTimeString("fr-FR", {
            hour: "2-digit",
            minute: "2-digit",
          }) +
          " · " +
          t.source;
      }
      l("trafficDialog").showModal();
    }
    l("trafficButton").onclick = () => M();
    l("trafficEnabled").onchange = () => {
      d = l("trafficEnabled").checked;
      b++;
      try {
        a.setItem("hc.traffic", d ? "on" : "off");
      } catch (e) {}
      if (!d) {
        c(h);
        p = null;
      }
      C();
      if (d)
        if (g) w = true;
        else S();
    };
    l("trafficRefresh").onclick = () => S();
    n.onTrafficFeature = (e) => M(e);
    n.on?.("moveend", () => {
      c(v);
      if (m && d && !y)
        v = f(
          () => {
            if (g) w = true;
            else S();
          },
          Math.max(800, 1e4 - (u() - A)),
        );
    });
    const D = e.setInterval?.(F, 15e3);
    C();
    S();
    return {
      refresh: S,
      redraw: C,
      pause() {
        m = false;
        b++;
        c(h);
        c(v);
      },
      resume() {
        if (y) return;
        m = true;
        C();
        if (g) w = true;
        else S();
      },
      destroy() {
        y = true;
        b++;
        c(h);
        c(v);
        if (D) e.clearInterval(D);
        n.setTrafficData?.(i());
      },
      getState: () => ({ enabled: d, active: m, busy: g, data: p, error: T }),
    };
  }
  e.HCTraffic = { visible: r, create: n, TTL: t };
})(typeof window !== "undefined" ? window : globalThis);
