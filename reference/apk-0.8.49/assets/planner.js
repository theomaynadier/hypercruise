(function (e) {
  "use strict";
  const t = typeof module !== "undefined" ? require("./core.js") : e.HC;
  const r = [
    "shape",
    "edge.names",
    "edge.way_id",
    "edge.length",
    "edge.speed",
    "edge.road_class",
    "edge.density",
    "edge.speed_limit",
    "edge.toll",
    "edge.use",
    "edge.begin_shape_index",
    "edge.end_shape_index",
    "edge.surface",
    "edge.unpaved",
    "edge.bridge",
    "edge.tunnel",
    "edge.roundabout",
    "edge.lane_count",
    "edge.traffic_signal",
    "node.traffic_signal",
    "node.stop_impact",
  ];
  async function o(e, t, r = 2) {
    let o = 0,
      a = [];
    async function n() {
      while (o < e.length) {
        let r = o++;
        try {
          a[r] = { ok: true, value: await t(e[r], r) };
        } catch (e) {
          a[r] = { ok: false, error: e };
        }
      }
    }
    await Promise.all(Array.from({ length: Math.min(r, e.length) }, n));
    return a;
  }
  function a(e) {
    delete e._cells;
    delete e._fuelKey;
    delete e._fuel;
    return e;
  }
  function n(e, n, i) {
    let l = null,
      s,
      c = [],
      u = [],
      d = new Map(),
      f = new Map();
    try {
      u = JSON.parse(i?.getItem("hc.ecoProfiles") || "[]");
    } catch (e) {}
    async function h() {
      return s || (s = await n());
    }
    async function p(t) {
      let r = u.find((e) => e.text === t && Date.now() - e.at < 7 * 864e5);
      if (r) return r.id;
      let o = await e("ecoProfile", { text: t });
      if (o.error || !/^custom_\d{10,20}$/.test(o.profileid || ""))
        throw Error(
          "Profil automobile refusé : " + (o.error || "réponse invalide"),
        );
      u = u.filter((e) => e.text !== t).slice(-10);
      u.push({ text: t, id: o.profileid, at: Date.now() });
      try {
        i?.setItem("hc.ecoProfiles", JSON.stringify(u));
      } catch (e) {}
      return o.profileid;
    }
    async function g(r) {
      let o = [
        ...new Set(
          r.roads.segments
            .filter(
              (e) =>
                !e.departmental &&
                !e.urban &&
                [
                  "primary",
                  "secondary",
                  "tertiary",
                  "unclassified",
                  "residential",
                  "service_other",
                ].includes(e.roadClass) &&
                !(e.names || []).some((e) =>
                  /^[NMA]\s*\d/i.test(
                    typeof e === "string" ? e : e.value || "",
                  ),
                ) &&
                e.wayId &&
                !d.has(e.wayId),
            )
            .map((e) => e.wayId),
        ),
      ];
      for (let t = 0; t < o.length; t += 120)
        try {
          let r = await e("roadTags", { ids: o.slice(t, t + 120) });
          if (r.remark) throw Error(r.remark);
          for (let e of r.elements || [])
            if (e.type === "way") d.set(e.id, e.tags || {});
        } catch (e) {
          r.roads.refsIncomplete = true;
          break;
        }
      for (let e of r.roads.segments) {
        let t = d.get(e.wayId);
        if (!t) continue;
        e.ref = t.ref || "";
        e.departmental = /(?:^|;)\s*D\s*\d+[A-Z]?\b/i.test(e.ref);
        e.width = parseFloat(t.width) || 0;
        e.private = ["private", "no"].includes(
          t.motorcar || t.motor_vehicle || t.vehicle || t.access,
        );
        e.narrow = e.width > 0 && e.width < 2.8;
      }
      r.roads.policy = t.departmentalPolicy(r);
      return r;
    }
    async function m(o, n = false) {
      let i = t.pieces(o),
        l = [],
        s = {
          roughKm: 0,
          urbanKm: 0,
          smallKm: 0,
          km: 0,
          toll: false,
          expressway: false,
        };
      for (let o of i) {
        let a = await e("roads", {
            encoded_polyline: o.encodedPolyline,
            shape_match: "edge_walk",
            costing: "auto",
            units: "kilometers",
            filters: { action: "include", attributes: r },
          }),
          n = t.roadMetrics(o, a);
        if (n.status !== "ready") throw Error(n.reason);
        l.push(
          ...n.segments.map((e) => ({
            ...e,
            from: e.from + o.offset,
            to: e.to + o.offset,
          })),
        );
        for (let e of ["roughKm", "urbanKm", "smallKm", "km"]) s[e] += n[e];
        s.toll ||= n.toll;
        s.expressway ||= n.expressway;
      }
      o.roads = {
        ...s,
        segments: l,
        status: "ready",
        version: t.VERSION,
        urbanKnown: true,
        source: "Valhalla par tronçons · références OSM",
      };
      a(o);
      if (n) await g(o);
      return o;
    }
    async function w(r) {
      let o = t.pieces(r),
        n = [],
        i = [];
      for (let r of o) {
        let o = t.sampleRoute(r, 700, 80),
          a = await e("height", {
            shape: o.map((e) => ({ lat: e.lat, lon: e.lon })),
            range: false,
            height_precision: 1,
          }),
          l = a.height || a.range_height?.map((e) => e[1]);
        if (!l || l.length !== o.length || l.some((e) => !Number.isFinite(e)))
          throw Error("Altitude manquante sur un tronçon");
        for (let e = n.length ? 1 : 0; e < o.length; e++) {
          n.push({ ...o[e], distance: o[e].distance + r.offset });
          i.push(l[e]);
        }
      }
      r.elevation = t.elevationProfile(n, { height: i }, r.roads);
      if (r.elevation.status !== "ready") throw Error(r.elevation.reason);
      a(r);
      return r;
    }
    async function y(r, o) {
      let n = t.rules(o),
        i = [],
        l = r.roads?.status === "ready" && r.elevation?.status === "ready";
      if (!l)
        for (let o of t.pieces(r)) {
          let a = await e("match", {
            encoded_polyline: o.encodedPolyline,
            shape_match: "walk_or_snap",
            costing: "auto",
            language: "fr-FR",
            units: "kilometers",
            costing_options: {
              auto: {
                exclude_highways: n.noHighways,
                exclude_tolls: n.noTolls,
              },
            },
            trace_options: { gps_accuracy: 10, search_radius: 60 },
          });
          if (a.alternates?.length)
            throw Error("Tronçon discontinu : corridor écarté");
          let l = t.normalize(a.trip, r.label);
          if (!t.corridorPreserved(o, l))
            throw Error("Le corridor a changé lors de la vérification");
          i.push(l);
        }
      let s = l ? a({ ...r }) : t.mergeRoutes(i, r.label);
      s.plan = n;
      s.provider = r.provider || "BRouter + Valhalla + OSM";
      if (l) await g(s);
      else await m(s, true);
      if (!t.allowed(s, o))
        throw Error("Route incompatible avec les exclusions");
      if (!s.roads.policy.ok) throw Error(s.roads.policy.reason);
      if (!l) await w(s);
      s.energy = t.consumption(s, o);
      if (!s.energy.complete) throw Error(s.energy.reason);
      s.seconds = s.energy.seconds;
      return s;
    }
    async function v(r, a, n) {
      l = null;
      try {
        let i = t.referenceOptions(n),
          l = [];
        if (n.corridorTarget) i.options.top_speed = n.corridorTarget;
        for (let s = 0; s < 3; s++) {
          let s = {
            locations: [r, a].map((e) => ({ lat: e.lat, lon: e.lon })),
            costing: "auto",
            alternates: 1,
            language: "fr-FR",
            units: "kilometers",
            costing_options: { auto: i.options },
          };
          if (l.length) s.exclude_locations = l;
          let c = await e("route", s),
            u = t.unique(
              [c.trip, ...(c.alternates || []).map((e) => e.trip)]
                .filter(Boolean)
                .map((e) => t.normalize(e, "Le plus rapide")),
            ),
            d = await o(u, (e) => m(e)),
            f = d.filter((e) => e.ok).map((e) => e.value),
            h = t.chooseReference(f, n);
          if (h) {
            await w(h.route);
            h.route.energy = t.consumption(h.route, n);
            h.route.seconds = h.route.originalSeconds || h.route.energy.seconds;
            return h;
          }
          for (let e of f)
            for (let r of e.roads.segments) {
              let o =
                (i.noHighways &&
                  (["motorway", "trunk"].includes(r.roadClass) ||
                    r.limit > 90)) ||
                (i.noTolls && r.toll);
              if (!o) continue;
              let a = t.pointAt(e, (r.from + r.to) / 2);
              if (l.every((e) => t.distance([e.lat, e.lon], a) > 500))
                l.push({ lat: a[0], lon: a[1], radius: 5, search_cutoff: 30 });
              if (l.length >= 40) break;
            }
          l = l.slice(0, 40);
          if (!l.length)
            throw Error(
              d.find((e) => !e.ok)?.error.message ||
                "Aucun trajet rapide compatible avec les exclusions",
            );
        }
        throw Error(
          "Le service conserve une voie rapide malgré les exclusions : référence écartée",
        );
      } catch (e) {
        l = e.message;
        return null;
      }
    }
    async function b(r) {
      let o = r[0].toFixed(4) + "," + r[1].toFixed(4);
      if (f.has(o)) return f.get(o);
      let a = await e("anchors", { lat: r[0], lon: r[1], radius: 6e3 });
      if (a.remark) throw Error("Recherche des départementales indisponible");
      let n = null;
      for (let e of a.elements || []) {
        let o = e.tags || {};
        d.set(e.id, o);
        if (
          !/^D\s*\d+/i.test(o.ref || "") ||
          !["primary", "secondary", "tertiary", "unclassified"].includes(
            o.highway,
          ) ||
          ["private", "no"].includes(
            o.motorcar || o.motor_vehicle || o.vehicle || o.access,
          ) ||
          o.motorroad === "yes" ||
          /gravel|ground|dirt|sand|mud/.test(o.surface || "") ||
          (parseFloat(o.width) > 0 && parseFloat(o.width) < 2.8)
        )
          continue;
        for (let a of e.geometry || []) {
          let i = t.distance(r, [a.lat, a.lon]);
          if (i < 6500 && (!n || i < n.distance))
            n = {
              lat: a.lat,
              lon: a.lon,
              distance: i,
              ref: o.ref,
              wayId: e.id,
            };
        }
      }
      if (!n) throw Error("Aucune départementale vérifiable près du corridor");
      f.set(o, n);
      return n;
    }
    async function _(e, r, o, a, n) {
      let i = o.cumulative.at(-1),
        l = Math.max(i > 2e4 ? 1 : 0, Math.ceil(i / 8e4) - 1),
        s = [{ label: "Départementales fluides", points: [e, r], side: 0 }];
      if (!l) return s;
      s = [];
      for (let c of [0, 1, -1]) {
        let u = [e],
          d = true;
        n(
          "Recherche de départementales · " +
            (c === 0
              ? "corridor central"
              : c > 0
                ? "corridor gauche"
                : "corridor droit"),
        );
        for (let e = 1; e <= l; e++) {
          let r = e / (l + 1),
            n = i * r,
            s = t.pointAt(o, n),
            f = t.pointAt(o, Math.max(0, n - 1e3)),
            h = t.pointAt(o, Math.min(i, n + 1e3)),
            p = ((t.bearing(f, h) + 90) * Math.PI) / 180,
            g =
              c *
              Math.min(2e4, Math.max(1800, i * 0.1)) *
              Math.sin(Math.PI * r),
            m = [
              s[0] + (g * Math.cos(p)) / 111320,
              s[1] +
                (g * Math.sin(p)) / (111320 * Math.cos((s[0] * Math.PI) / 180)),
            ];
          try {
            let e = await b(m);
            u.push({ lat: e.lat, lon: e.lon });
          } catch (e) {
            a.push(e.message);
            d = false;
            break;
          }
        }
        u.push(r);
        if (d)
          s.push({
            label:
              c === 0
                ? "Départementales fluides"
                : c > 0
                  ? "Corridor par les vallées"
                  : "Corridor hors agglomérations",
            points: u,
            side: c,
          });
      }
      if (!s.length)
        s.push({
          label: "Recherche directe · départementales",
          points: [e, r],
          side: 0,
        });
      return s;
    }
    async function k(r, o, a, n = 0, i = 0) {
      try {
        return t.ecoSeed(
          await e("ecoRoute", {
            locations: [r, o].map((e) => ({ lat: e.lat, lon: e.lon })),
            profile: a,
            alternative: n,
          }),
          "Tronçon économe",
        );
      } catch (e) {
        if (
          /\b50[0234]\b/.test(e.message) ||
          i >= 2 ||
          t.distance([r.lat, r.lon], [o.lat, o.lon]) < 45e3
        )
          throw e;
        let n = await b([(r.lat + o.lat) / 2, (r.lon + o.lon) / 2]),
          l = await k(r, n, a, 0, i + 1),
          s = await k(n, o, a, 0, i + 1);
        return t.mergeRoutes([l, s], "Tronçon subdivisé");
      }
    }
    async function R(e, r, o) {
      let a = await v(e, r, { ...o, corridorTarget: t.rules(o).cruise });
      if (!a) throw Error("Secours départemental indisponible : " + l);
      let n = a.route;
      n.provider = "Corridors D de secours · Valhalla";
      n.isBaseline = false;
      n.plan = t.rules(o);
      return n;
    }
    async function E(e, r, n, i = () => {}) {
      let s = { ...t.defaults, ...n },
        u = await h(),
        d = [],
        f = 0,
        g = new Map();
      i("Calcul du trajet rapide de référence…");
      let m = await v(e, r, s);
      if (!m && l) d.push("Référence : " + l);
      let w = m?.route.coordinates || [
          [e.lat, e.lon],
          [r.lat, r.lon],
        ],
        b = { coordinates: w, cumulative: t.cumulative(w) },
        E = await _(e, r, b, d, i),
        x = t.routingProfiles(s),
        M = [];
      await o(E, async (e, r) => {
        let o = x[r % x.length],
          a = null;
        try {
          a = await p(t.profileText(u, s, o));
        } catch (e) {
          d.push("Service éco : " + e.message);
        }
        for (let r = 0; r < (e.side === 0 ? 2 : 1); r++)
          try {
            let o = [];
            for (let t = 1; t < e.points.length; t++) {
              i(
                "Éco-routage · " +
                  e.label +
                  " · tronçon " +
                  t +
                  "/" +
                  (e.points.length - 1),
              );
              f++;
              let n;
              if (a)
                try {
                  n = await k(e.points[t - 1], e.points[t], a, r);
                } catch (e) {
                  d.push("BRouter : " + e.message);
                  a = null;
                }
              if (!n) {
                i(
                  "Secours par départementales · " +
                    e.label +
                    " · tronçon " +
                    t,
                );
                n = await R(e.points[t - 1], e.points[t], s);
              }
              o.push(n);
            }
            let n = t.mergeRoutes(o, e.label);
            n.viaPoints = e.points.map((e) => ({ lat: e.lat, lon: e.lon }));
            n.provider = o.some((e) => e.provider?.includes("secours"))
              ? "Corridors D de secours · Valhalla"
              : "BRouter + Valhalla + OSM";
            M.push(n);
          } catch (e) {
            d.push(e.message);
          }
      }).then((e) =>
        e.filter((e) => !e.ok).forEach((e) => d.push(e.error.message)),
      );
      let P = new Set(),
        S = M.filter((e) => {
          let r = t.encode(e.coordinates);
          if (P.has(r)) return false;
          P.add(r);
          return true;
        }),
        C = [],
        I = 0;
      async function T(e) {
        let r = e.viaPoints;
        if (e.provider?.includes("secours") || !r || r.length < 2)
          throw Error("Le corridor de secours reste non vérifiable");
        let o = JSON.stringify(r);
        if (!g.has(o))
          g.set(
            o,
            (async () => {
              i("Reconstruction du corridor départemental · " + e.label);
              let o = [];
              for (let e = 1; e < r.length; e++)
                o.push(await R(r[e - 1], r[e], s));
              let a = t.mergeRoutes(o, e.label);
              a.provider = "Corridors D de secours · Valhalla";
              a.viaPoints = r;
              return y(a, s);
            })(),
          );
        return g.get(o);
      }
      await o(S, async (e) => {
        try {
          C.push(await y(e, s));
        } catch (t) {
          d.push(t.message);
          try {
            C.push(await T(e));
          } catch (e) {
            d.push(e.message);
          }
        }
        i("Contrôle des corridors · " + ++I + "/" + S.length);
      });
      let A = JSON.stringify([e.lat, e.lon, r.lat, r.lon]),
        O = c
          .filter(
            (e) =>
              e.key === A &&
              t.allowed(e.route, s) &&
              t.departmentalPolicy(e.route).ok,
          )
          .map((e) => {
            let r = a({ ...e.route, plan: t.rules(s) });
            r.energy = t.consumption(r, s);
            r.seconds = r.energy.seconds;
            return r;
          });
      C.push(...O);
      c = c.filter((e) => e.key !== A);
      c.push(...t.unique(C).map((e) => ({ key: A, route: e })));
      c = c.slice(-20);
      if (!C.length)
        throw Error(
          "Aucun corridor départemental complet vérifiable. " +
            (d.at(-1) || "Les services sont indisponibles."),
        );
      let D = t.comparisonRoutes(t.unique(C), m, s);
      if (!D.length) throw Error("Comparaison complète indisponible");
      return {
        routes: D,
        reference: m,
        errors: d,
        attempted: f,
        distinct: S.length,
        verified: C.length,
        reused: O.length,
        modelVersion: t.VERSION,
        macroCorridors: E.length,
        fallback: D.some((e) => e.provider?.includes("secours")),
      };
    }
    return {
      plan: E,
      reference: v,
      roads: m,
      heights: w,
      validate: y,
      anchor: b,
      corridors: _,
      searchLeg: k,
      fallbackLeg: R,
      lastReferenceError: () => l,
    };
  }
  e.HCPlanner = { create: n, ROAD_ATTRIBUTES: r, workers: o };
  if (typeof module !== "undefined") module.exports = e.HCPlanner;
})(typeof window !== "undefined" ? window : globalThis);
