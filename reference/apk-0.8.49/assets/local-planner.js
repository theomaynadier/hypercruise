(function (e) {
  "use strict";
  const t = e.HC,
    o =
      e.HCSpeedLimit ||
      (typeof require == "function" ? require("./speed-limit.js") : null);
  function a(e) {
    return JSON.stringify([
      Number(e.base),
      Number(e.mass),
      Number(e.calibrationMass),
    ]);
  }
  function s(s, n, i, r, l) {
    const c = s.features?.find((e) => e.geometry?.type === "LineString"),
      m = c?.properties,
      u = c?.geometry.coordinates;
    if (
      !u ||
      u.length < 2 ||
      u.some((e) => !Number.isFinite(e[0]) || !Number.isFinite(e[1]))
    )
      throw Error("Géométrie ou altitude locale incomplète");
    const f = u.filter((e) => !Number.isFinite(e[2])).length;
    if (
      f > Math.min(50, Math.max(2, Math.floor(u.length * 0.02))) ||
      f === u.length
    )
      throw Error("Géométrie ou altitude locale incomplète");
    const d = u.map((e) => e[2]);
    for (let e = 0; e < u.length;) {
      if (Number.isFinite(d[e])) {
        e++;
        continue;
      }
      let o = e;
      while (o < u.length && !Number.isFinite(d[o])) o++;
      let a = Math.max(0, e - 1),
        s = Math.min(u.length - 1, o),
        n = 0;
      for (let e = a + 1; e <= s; e++)
        n += t.distance([u[e - 1][1], u[e - 1][0]], [u[e][1], u[e][0]]);
      if (n > 100) throw Error("Géométrie ou altitude locale incomplète");
      const i = e > 0 ? d[e - 1] : d[o],
        r = o < u.length ? d[o] : i;
      let l = 0;
      for (let s = e; s < o; s++) {
        s > a &&
          (l += t.distance([u[s - 1][1], u[s - 1][0]], [u[s][1], u[s][0]]));
        d[s] = i + (r - i) * (n ? l / n : 0);
      }
      e = o;
    }
    const h = u.map((e) => [e[1], e[0]]),
      g = t.cumulative(h),
      p = Number(m["track-length"]) / 1e3,
      y = Number(m["total-energy"]) / 36e6;
    if (!(p > 0 && y >= 0)) throw Error("Estimation locale invalide");
    let w = 0,
      b = 0,
      x = 0,
      M = 0,
      v = !1,
      N = !1,
      T = 0,
      E = 0,
      H = [],
      k = {},
      S = [],
      C = 0,
      F = 0;
    const R = m.messages?.[0] || [];
    for (const e of (m.messages || []).slice(1)) {
      const o = Object.fromEntries(R.map((t, o) => [t, e[o]])),
        a = o.WayTags || "",
        s = o.NodeTags || "",
        n = /(?:^| )highway=([^ ]+)/.exec(a)?.[1] || "unknown",
        i = Number(o.Distance) / 1e3;
      if (!Number.isFinite(i) || i < 0)
        throw Error("Attributs locaux incomplets");
      const r =
          /^(motorway|trunk)(?:_link)?$/.test(n) ||
          /(?:^| )motorroad=yes(?: |$)/.test(a),
        l = /^(residential|living_street)$/.test(n),
        c = /^(track|path|footway|cycleway|steps|bridleway)$/.test(n),
        m =
          /(?:^| )toll=yes(?: |$)/.test(a) || s.includes("barrier=toll_booth");
      k[n] = (k[n] || 0) + i;
      b += l ? i : 0;
      x += n === "unclassified" || n === "service" ? i : 0;
      M += c ? i : 0;
      N ||= r;
      v ||= m;
      if (/barrier=toll_booth|highway=toll_gantry/.test(s)) {
        const e = [Number(o.Latitude) / 1e6, Number(o.Longitude) / 1e6];
        let a = 1 / 0,
          s = 0;
        for (let o = 0; o < h.length; o++) {
          const n = t.distance(e, h[o]);
          if (n < a) {
            a = n;
            s = o;
          }
        }
        S.push({ distance: g[s], point: e });
      }
      T += /highway=traffic_signals|crossing=traffic_signals/.test(s) ? 1 : 0;
      E += s.includes("highway=stop") ? 1 : 0;
      const u = Number(o.Time),
        f = Number(o.Energy);
      H.push({
        baseSeconds: Number.isFinite(u) ? Math.max(0, u - C) : 0,
        baseLiters: Number.isFinite(f) ? Math.max(0, f - F) / 36e6 : 0,
        from: w,
        to: w + i * 1e3,
        km: i,
        roadClass: n.replace(/_link$/, ""),
        urban: l,
        toll: m,
        expressway: r,
        rough: c,
        narrow:
          /(?:^| )lanes=(?:1|1\.5)(?: |$)/.test(a) &&
          !/(?:^| )oneway=(?:yes|true|1|-1|reversible)(?: |$)/.test(a) &&
          !/^motorway/.test(n),
        limit: Number(/(?:^| )maxspeed=(\d+)/.exec(a)?.[1]) || 0,
      });
      w += i * 1e3;
      Number.isFinite(u) && (C = u);
      Number.isFinite(f) && (F = f);
    }
    if (Math.abs(w / 1e3 - p) > Math.max(0.3, p * 0.03))
      throw Error("Tracé local non vérifié sur toute sa longueur");
    const B = u.map((e, t) => ({ distance: g[t], height: d[t] }));
    let O = 0;
    for (let e = 1; e < u.length; e++) O += Math.max(0, d[e - 1] - d[e]);
    const A = {
      1: "Continue tout droit",
      2: "Tourne à gauche",
      3: "Tourne légèrement à gauche",
      4: "Tourne franchement à gauche",
      5: "Tourne à droite",
      6: "Tourne légèrement à droite",
      7: "Tourne franchement à droite",
      8: "Garde la gauche",
      9: "Garde la droite",
      10: "Fais demi-tour",
      11: "Fais demi-tour",
      13: "Prends le rond-point",
      14: "Prends le rond-point",
      17: "Prends la sortie à gauche",
      18: "Prends la sortie à droite",
    };
    const _ = {
      1: 8,
      2: 15,
      3: 14,
      4: 16,
      5: 10,
      6: 9,
      7: 11,
      8: 24,
      9: 23,
      10: 12,
      11: 13,
      13: 26,
      14: 27,
      17: 21,
      18: 20,
    };
    let L = [{ begin: 0, end: 0, type: 8, instruction: "Suis le tracé." }];
    for (const e of m.voicehints || [])
      if (e[0] >= 0 && e[0] < h.length) {
        let t = A[e[1]] || "Continue sur le tracé";
        [13, 14].includes(e[1]) && e[2] && (t += ", sortie " + Math.abs(e[2]));
        L.push({
          begin: e[0],
          end: e[0],
          type: _[e[1]] || 8,
          instruction: t + ".",
          length: e[3] / 1e3,
        });
      }
    L.push({
      begin: h.length - 1,
      end: h.length - 1,
      type: 4,
      instruction: "Tu es à destination.",
    });
    L.sort((e, t) => e.begin - t.begin);
    const j = {
      tollEvents: S,
      speedLimits: o ? o.segments(u, g, m.messages) : [],
      label: n,
      mode: r,
      provider: "Moteur local · BRouter thermique",
      coordinates: h,
      cumulative: g,
      km: p,
      seconds: l || Number(m["total-time"]),
      originalSeconds: l || Number(m["total-time"]),
      steps: L,
      toll: v,
      highway: N,
      ferry: !1,
      modelVersion: t.VERSION,
      plan: {
        ...t.rules(i),
        extreme: r === "extreme",
        habitual: r === "reference",
        cruise:
          r === "compromise" || r === "reference" ? 130 : i.extreme ? 70 : 110,
      },
      roads: {
        status: "ready",
        version: t.VERSION,
        segments: H,
        km: p,
        urbanKm: b,
        smallKm: x,
        roughKm: M,
        toll: v,
        expressway: N,
        urbanKnown: !0,
      },
      elevation: {
        status: "ready",
        interpolatedSamples: f,
        version: t.VERSION,
        samples: B,
        ascent: Number(m["filtered ascend"]),
        descent: O,
        min: d.reduce((e, t) => Math.min(e, t), 1 / 0),
        max: d.reduce((e, t) => Math.max(e, t), -1 / 0),
        source: "Altitudes RD5 · D+ affiché BRouter",
      },
      nativeFuel: { liters: y, physicalKey: a(i), version: t.VERSION },
      diagnostic: {
        classes: k,
        signals: T,
        stops: E,
        modeledAscent: Number(m["modeled-ascent"]),
        displayedAscent: Number(m["filtered ascend"]),
        urbanMethod:
          "Classes residential/living_street, sans comptage complet des agglomérations",
        estimate: !0,
      },
    };
    if (r === "extreme" && ((i.noHighways && N) || (i.noTolls && v)))
      throw Error("Extremiling rejeté : voie rapide ou péage interdit");
    const q =
      e.HCTolls ||
      (typeof require == "function" ? require("./toll-cost.js") : null);
    j.tollQuote = q?.quote(j, { vehicleClass: Number(i.tollClass || 1) });
    return j;
  }
  const n = (e, t, o) => Math.max(e, Math.min(t, o));
  function i(
    e,
    { noTolls: t = !1, noHighways: o = !1, budgetMs: a = 15e3 } = {},
  ) {
    if (!Number.isFinite(e) || e < 0 || !Number.isFinite(a) || a < 2e3)
      throw Error("Invalid adaptive budget or distance");
    const s = n(0, 1, (e - 35) / 100),
      i = n(0, 1, (e - 300) / 200);
    const r = 3 + 10 * i;
    const l = ((4 + 11 * s + 20 * i) * (0.7 + r)) / 3.7;
    return {
      budgetMs: a,
      km: e,
      accessRadius: n(1200, 4e3, 1200 + e * 6),
      spatialBias: 2500 * s,
      fastH: 1 + 0.5 * s + (t || o ? 0.15 : 0),
      balanceH: 4 + 36 * s + 15 * i,
      balanceTime: 8,
      ecoH: l,
      ecoTime: r,
      maxExtra: e < 35 ? 6 : e < 150 ? 3 : 1,
      maxCandidates: e < 35 ? 8 : e < 150 ? 6 : 4,
      fastCap: t || o ? 9500 : 6500,
      pairReserve: (e) => n(650, 2200, e * 3),
      extraEstimate: (e, t) =>
        Math.max(900, e * 0.85) + n(650, 2200, t * 3) + 400,
    };
  }
  function r(
    e,
    t,
    { noTolls: o = !1, noHighways: a = !1, attempted: s = [] } = {},
  ) {
    const n = e.cumulative.at(-1);
    if (n < 2e4) return [];
    const i = Math.min(1500, n * 0.08),
      r = [];
    for (const t of e.roads.segments) {
      if (!t.toll || t.roadClass !== "motorway" || o || a) continue;
      const e = r.at(-1);
      e && t.from - e.to < 1e3
        ? (e.to = t.to)
        : r.push({ from: t.from, to: t.to });
    }
    const l = r.filter((e) => e.to - e.from >= 5e3),
      c = [];
    for (const o of [0.15, 0.35, 0.65])
      for (const [a, r] of l.entries()) {
        const l = r.from + (r.to - r.from) * o,
          m = Math.min(8e4, Math.max(18e3, 0.7 * (r.to - r.from)));
        let u = Math.max(i, r.from - 6e3);
        l > u + m - 4e3 && (u = l - m * 0.55);
        let f = Math.min(n - i, u + m);
        u = Math.max(i, Math.min(u, f - 18e3));
        if (f - u < 12e3 || l - u < 2e3 || f - l < 2e3) continue;
        const d = t.pointAt(e, l);
        if (s.some((e) => t.distance(e, d) < 5e3)) continue;
        c.push({
          kind: "paid-run",
          runIndex: a,
          q: o,
          progress: l,
          point: d,
          cutFromMeters: u,
          cutToMeters: f,
          nogo: [d[1], d[0], 150].join(","),
        });
      }
    return c;
  }
  function l(e, t, o, a, s) {
    const n = t.reference,
      i = o.costBreakdown(n.normal, s);
    const r = Math.max(0.1, Math.min(...e.map(a.localShare)) + 0.05);
    const l = e
      .filter((e) => {
        const t = o.costBreakdown(e.normal, s);
        return (
          e.normal.seconds <= n.normal.seconds * 1.25 &&
          t.complete &&
          i.complete &&
          t.totalEuros <= i.totalEuros - Math.max(0.25, i.totalEuros * 0.05) &&
          a.localShare(e) <= r &&
          a.distinct(e, n)
        );
      })
      .sort(
        (e, t) =>
          o.costBreakdown(e.normal, s).totalEuros -
          o.costBreakdown(t.normal, s).totalEuros,
      );
    return l[0] || t.cards.find((e) => e.role === "compromise") || n;
  }
  function c(o, a = null) {
    return {
      async reroute(e, n, i, r, l, c, m) {
        const u = { ...t.defaults, ...i, ...t.rules(i) },
          f = r ? 130 : u.extreme ? 70 : c === "compromise" ? 130 : 110,
          d = e.lon + "," + e.lat + "|" + n.lon + "," + n.lat;
        let h;
        try {
          h = (await o("localBegin", { from: e, to: n, profile: u })).session;
          const g = {
            session: h,
            points: d,
            speed: f,
            avoid: !!u.noHighways,
            toll: !!u.noTolls,
            penalty: 1,
            last: "",
            nogo: m?.kind === "traffic_mix" ? "" : m?.nogo || "",
            timeWeight: m?.timeWeight ?? (c === "compromise" ? 8 : 0),
            tollDisutility: m?.tollDisutility || 0,
          };
          async function p(e, n) {
            const i = await o("localJob", {
              ...g,
              nogo: e,
              op: "single",
              tag: n,
              mode: r ? "fast" : c === "compromise" ? "compromise" : "thermal",
              maxMs: a && a.enabled?.() !== !1 ? 14e3 : 18e3,
              heading: Number.isFinite(l) ? l : null,
            });
            const m = i.routes?.[0];
            if (!m)
              throw Error(i.error || "Recalcul non terminé dans le délai.");
            const f = await o("localJob", {
              ...g,
              op: "fixed",
              tag: n + "-replay",
              mode: r ? "fast" : c === "compromise" ? "compromise" : "thermal",
              maxMs: 4e3,
              last: m.name,
            });
            const d = f.routes?.[0];
            if (
              !d ||
              JSON.stringify(m.data.features[0].geometry.coordinates) !==
                JSON.stringify(d.data.features[0].geometry.coordinates)
            )
              throw Error("Évaluation du nouveau trajet indisponible.");
            const h = s(
              d.data,
              r
                ? "Le plus rapide"
                : u.extreme
                  ? "Extremiling"
                  : c === "compromise"
                    ? "Compromis"
                    : "Éco",
              u,
              r
                ? "reference"
                : u.extreme
                  ? "extreme"
                  : c === "compromise"
                    ? "compromise"
                    : "eco",
            );
            if (!t.allowed(h, u))
              throw Error("Nouveau trajet incompatible avec les options.");
            return h;
          }
          let y = await p(g.nogo, "nav-route");
          if (a) {
            await a.refresh([y], 0, 6);
            a.apply(y, u);
            const w = a.avoid(y);
            if (w.length)
              try {
                const b = await p(w[0], "nav-traffic");
                a.apply(b, u);
                const x = t.costBreakdown(y, u),
                  M = t.costBreakdown(b, u),
                  v = r
                    ? 0
                    : Math.min(
                        c === "compromise" ? 1200 : 5400,
                        y.seconds * (c === "compromise" ? 0.1 : 0.4),
                      );
                b.traffic?.closedAhead ||
                  (!y.traffic?.closedAhead &&
                    !(r
                      ? b.seconds < y.seconds - 30
                      : b.seconds <= y.seconds + v &&
                        x.complete &&
                        M.complete &&
                        M.totalEuros < x.totalEuros - 0.05)) ||
                  (y = b);
              } catch (N) {}
            if (y.traffic?.closedAhead)
              throw Error(
                "Fermeture signalée sur le trajet. Aucune déviation vérifiée disponible pour le moment.",
              );
          }
          y.routingStrategy = m || null;
          y.isBaseline = !!r;
          y.estimateOnly = !0;
          y.rerouted = !0;
          return y;
        } finally {
          if (h)
            try {
              await o("localEnd", { session: h });
            } catch (T) {}
        }
      },
      async plan(n, c, m, u) {
        const f = e.HCSelector,
          d = { ...t.defaults, ...m, ...t.rules(m) },
          h = "hc",
          g = d.extreme ? 15e4 : 45e3,
          p = performance.now();
        let y = n.lon + "," + n.lat + "|" + c.lon + "," + c.lat,
          w = y,
          b = null,
          x = !1;
        const M = i(t.distance([n.lat, n.lon], [c.lat, c.lon]) / 1e3, {
          ...d,
          budgetMs: 3e4,
        });
        let v = p + M.budgetMs;
        const N = new Map(),
          T = new Map(),
          E = [],
          H = [],
          k = [],
          S = new Map(),
          C = new Map();
        let F;
        const R = () => g - (performance.now() - p) - 500;
        function B() {
          const e = Date.now();
          let o = [];
          for (const n of [...new Set(E)]) {
            const i = h + "-" + n,
              r = T.get(i),
              l = T.get(i + "-v" + (d.extreme ? 70 : 110)),
              c = T.get(i + "-v130");
            if (!r || !l || !c) continue;
            if (
              [l, c]
                .filter(Boolean)
                .some(
                  (e) =>
                    JSON.stringify(r.features[0].geometry.coordinates) !==
                    JSON.stringify(e.features[0].geometry.coordinates),
                )
            )
              continue;
            try {
              let r = N.get(i);
              if (!r) {
                const e = s(l, n, d, d.extreme ? "extreme" : "eco"),
                  t = s(c, n, d, "reference"),
                  o = d.extreme
                    ? null
                    : {
                        ...t,
                        mode: "compromise",
                        plan: { ...t.plan, habitual: !1, cruise: 130 },
                      };
                r = { active: e, normal: t, balanced: o };
                N.set(i, r);
              }
              const { active: m, normal: u, balanced: f } = r;
              if (a) {
                a.apply(m, d, e);
                a.apply(u, d, e);
                f && a.apply(f, d, e);
              }
              if (!t.allowed(m, d) || !t.allowed(u, d)) continue;
              o.push({
                name: n,
                active: m,
                normal: u,
                balanced: f,
                L: m.nativeFuel.liters,
                T: m.seconds,
                D: m.km,
                H: m.elevation.ascent,
                U: m.roads.urbanKm,
                S: m.diagnostic.signals + m.diagnostic.stops,
                F: m.roads.segments.reduce(
                  (e, t) => e + (t.expressway ? t.km : 0),
                  0,
                ),
              });
            } catch (e) {
              k.push(e.message);
            }
          }
          return o;
        }
        async function O(
          e,
          t,
          a,
          s,
          n,
          i,
          r,
          l,
          c,
          m,
          f = 0,
          d = null,
          g = {},
        ) {
          d = d ?? (a === "compromise" ? 8 : 0);
          const p = Math.floor(Math.min(l, R()));
          if (p < 150) return { status: "budget", names: [] };
          u(
            e === "fixed"
              ? "Évaluation du carburant et des virages…"
              : a === "fast"
                ? "Recherche de la référence rapide…"
                : "Recherche de corridors économes…",
          );
          const y = await o("localJob", {
            session: F,
            op: e,
            tag: h + "-" + t,
            points: w,
            mode: a,
            speed: s,
            avoid: !!n,
            toll: !!i,
            penalty: r,
            tollDisutility: f,
            timeWeight: d,
            maxMs: p,
            last: c || "",
            nogo: m || "",
            ...g,
          });
          const b = [];
          for (const e of y.routes || []) {
            T.set(e.name, e.data);
            b.push(e.name);
          }
          if (e !== "fixed")
            for (const o of b)
              C.set(o.slice(h.length + 1), {
                nogo: m || "",
                timeWeight: a === "fast" ? 0 : d,
                tollDisutility: f,
                kind: t.startsWith("traffic")
                  ? "traffic_mix"
                  : e === "splice"
                    ? "local_mix"
                    : m
                      ? "segment_mix"
                      : f
                        ? "price_mix"
                        : "normal",
              });
          H.push({ tag: t, op: e, status: y.status, ms: y.ms });
          y.status === "error" && k.push(y.error || "Calcul incomplet");
          return { ...y, names: b };
        }
        async function A(e) {
          for (const t of e) {
            const e = t.slice(h.length + 1),
              o = JSON.stringify(T.get(t)?.features[0].geometry.coordinates);
            if (S.has(o)) {
              H.at(-1).duplicateOf = S.get(o);
              continue;
            }
            S.set(o, e);
            for (const o of [d.extreme ? 70 : 110, 130]) {
              if (R() < 150) break;
              await O(
                "fixed",
                e + "-v" + o,
                o === 130 ? "fast" : "thermal",
                o,
                d.noHighways || e === "extreme",
                d.noTolls || e === "extreme",
                1,
                Math.min(3e3, R()),
                t,
              );
            }
            T.has(t + "-v" + (d.extreme ? 70 : 110)) &&
              T.has(t + "-v130") &&
              E.push(e);
          }
          return f.select(B(), d);
        }
        try {
          const _ = await o("localBegin", { from: n, to: c, profile: d });
          F = _.session;
          let L = await O(
            "single",
            "fast",
            "fast",
            130,
            d.noHighways,
            d.noTolls,
            1,
            d.extreme ? Math.min(18e3, g * 0.2) : M.fastCap,
            "",
            "",
            0,
            0,
            d.extreme ? {} : { scout: !0, heuristic: M.fastH },
          );
          let j = await A(L.names);
          if (a && B().length) {
            u("Mesures de trafic sur les corridors…");
            await a.refresh(
              B().map((e) => e.normal),
              0,
              6,
            );
            j = f.select(B(), d);
          }
          if (!L.names.length && L.error?.includes("island") && R() > 6e3) {
            const W = y.split("|").map((e) => e.split(",").map(Number)),
              [$, J] = W[1];
            const P = [111320 * Math.cos((J * Math.PI) / 180), 111320];
            let G = 0,
              Q = null;
            for (const [U, z] of [
              [80, 0],
              [-80, 0],
              [0, 80],
              [0, -80],
              [120, 80],
              [-120, -80],
              [120, -80],
              [-120, 80],
            ]) {
              if (R() < 4e3 || x) break;
              G++;
              w = W[0].join(",") + "|" + ($ + U / P[0]) + "," + (J + z / P[1]);
              const X = await O(
                "single",
                "fastSnap" + G,
                "fast",
                130,
                d.noHighways,
                d.noTolls,
                1,
                Math.min(4e3, R() * 0.2),
                "",
              );
              X.error?.includes("no track found") && !Q && (Q = w);
              if (X.names.length) {
                const Y = T.get(X.names[0]).features[0],
                  Z = Y.geometry.coordinates.at(-1),
                  ee = t.distance([J, $], [Z[1], Z[0]]);
                if (ee <= 250) {
                  b = {
                    requested: [J, $],
                    roadArrival: [Z[1], Z[0]],
                    metres: ee,
                    attempts: G,
                    explicitNearbyCarArrival: !0,
                  };
                  j = await A(X.names);
                  break;
                }
              }
            }
            if (!b && Q) {
              const te = Q.split("|")[1];
              const oe = [111320 * Math.cos((W[0][1] * Math.PI) / 180), 111320];
              for (const [ae, se] of [
                [80, 0],
                [-80, 0],
                [0, 80],
                [0, -80],
                [120, 80],
                [-120, -80],
              ]) {
                if (R() < 4e3 || x) break;
                G++;
                w =
                  W[0][0] +
                  ae / oe[0] +
                  "," +
                  (W[0][1] + se / oe[1]) +
                  "|" +
                  te;
                const ne = await O(
                  "single",
                  "fastSnap" + G,
                  "fast",
                  130,
                  d.noHighways,
                  d.noTolls,
                  1,
                  Math.min(4e3, R() * 0.2),
                  "",
                );
                if (ne.names.length) {
                  const ie = T.get(ne.names[0]).features[0],
                    re = ie.geometry.coordinates[0],
                    le = ie.geometry.coordinates.at(-1),
                    ce = t.distance([W[0][1], W[0][0]], [re[1], re[0]]),
                    me = t.distance([J, $], [le[1], le[0]]);
                  if (ce <= 250 && me <= 250) {
                    b = {
                      origin: {
                        requested: [W[0][1], W[0][0]],
                        roadArrival: [re[1], re[0]],
                        metres: ce,
                      },
                      destination: {
                        requested: [J, $],
                        roadArrival: [le[1], le[0]],
                        metres: me,
                      },
                      attempts: G,
                      explicitNearbyCarArrival: !0,
                    };
                    j = await A(ne.names);
                    break;
                  }
                }
              }
            }
            b || (w = y);
          }
          const q =
              e.HCMixSeeds ||
              (typeof require == "function" ? require("./mix-seeds.js") : null),
            D = j.reference?.normal || B()[0]?.normal,
            I =
              d.extreme || d.noTolls || d.noHighways || !D ? [] : q.seeds(D, 5);
          if (a && D && R() > 14e3) {
            const ue = a.avoid(D)[0];
            if (ue) {
              L = await O(
                "single",
                "trafficFirst",
                "fast",
                130,
                d.noHighways,
                d.noTolls,
                1,
                Math.min(1e4, R() - 4e3),
                "",
                ue,
              );
              j = await A(L.names);
            }
          }
          if (!d.extreme && j.reference) {
            const fe = () => Math.min(R(), v - performance.now());
            const de = j.reference.normal.km,
              he = H[0]?.ms || 1e3;
            async function ge(e, t, o = {}) {
              const a = M.pairReserve(de) + 400;
              if (fe() < a + 200) return;
              const {
                op: s = "single",
                last: n = "",
                nogo: i = "",
                timeWeight: r = 0,
                tollDisutility: l = 0,
                toll: c = d.noTolls,
                maxMs: m = 6500,
                ...u
              } = o;
              const f = await O(
                s,
                e,
                t,
                130,
                d.noHighways,
                c,
                1,
                Math.min(m, fe() - a),
                n,
                i,
                l,
                r,
                {
                  scout: !0,
                  heuristic:
                    t === "fast"
                      ? M.fastH
                      : t === "thermal"
                        ? M.ecoH
                        : M.balanceH,
                  spatialBias: t === "fast" ? 0 : M.spatialBias,
                  accessRadius: M.accessRadius,
                  ...u,
                },
              );
              j = await A(f.names);
            }
            await ge("economy", "thermal", {
              heuristic: M.ecoH,
              timeWeight: M.ecoTime,
              maxMs: 8500,
            });
            const pe = [];
            for (let be = 0; be < 3 && j.reference; be++) {
              const xe = B(),
                Me = l(xe, j, t, f, d),
                ve = r(Me.normal, t, { ...d, attempted: pe })[0];
              if (!ve || fe() < M.pairReserve(de) + 1300) break;
              pe.push(ve.point);
              await ge("local" + be, "compromise", {
                op: "splice",
                last: h + "-" + Me.name,
                cutFromMeters: ve.cutFromMeters,
                cutToMeters: ve.cutToMeters,
                nogo: ve.nogo,
                maxMs: 5500,
              });
            }
            const ye = () => fe() > M.extraEstimate(he, de);
            !pe.length &&
              ye() &&
              (await ge("balance", "compromise", {
                timeWeight: M.balanceTime,
                tollDisutility: d.noTolls ? 0 : 0.03,
                maxMs: 4500,
              }));
            const we = j.cards.find((e) => e.role === "economy");
            d.noTolls ||
              (we && !we.active.roads.segments.some((e) => e.toll)) ||
              !j.reference.normal.roads.segments.some((e) => e.toll) ||
              !ye() ||
              (await ge("freeFast", "fast", { toll: !0, maxMs: 4500 }));
            I.length &&
              ye() &&
              (await ge("sectionMix0", "fast", {
                nogo: I[0].nogo,
                heuristic: 1,
                maxMs: 4500,
              }));
            ye() &&
              (await ge("lowerCostBalance", "compromise", {
                timeWeight: 4,
                tollDisutility: d.noTolls ? 0 : 0.03,
                maxMs: 4500,
              }));
          } else if (d.extreme) {
            if (!d.extreme && !d.noTolls && R() > 15e3) {
              L = await O(
                "single",
                "freeFast",
                "fast",
                130,
                d.noHighways,
                !0,
                1,
                Math.min(16e3, R() * 0.2),
                "",
              );
              j = await A(L.names);
            }
            if (!d.extreme && D?.km < 35 && R() > 8e3) {
              L = await O(
                "single",
                "urbanBalance",
                "compromise",
                130,
                d.noHighways,
                d.noTolls,
                1,
                Math.min(8e3, R() * 0.2),
                "",
                "",
                0,
                2,
              );
              j = await A(L.names);
            }
            for (let Ne = 0; Ne < Math.min(3, I.length) && R() > 2e4; Ne++) {
              const Te = I[Ne];
              L = await O(
                "single",
                "sectionMix" + Ne,
                "fast",
                130,
                !1,
                !1,
                1,
                Math.min(14e3, R() * 0.2),
                "",
                Te.nogo,
              );
              j = await A(L.names);
            }
            if (!d.extreme && R() > 18e3) {
              L = await O(
                "single",
                "economyMix",
                "compromise",
                130,
                d.noHighways,
                d.noTolls,
                1,
                Math.min(14e3, R() * 0.22),
                "",
                "",
                d.noTolls ? 0 : 0.08,
                4,
              );
              j = await A(L.names);
            }
            if (!d.extreme && R() > 18e3) {
              L = await O(
                "single",
                "nearMix",
                "compromise",
                130,
                d.noHighways,
                d.noTolls,
                1,
                Math.min(12e3, R() * 0.22),
                "",
                "",
                d.noTolls ? 0 : 0.03,
                8,
              );
              j = await A(L.names);
            }
            if (I.length > 3 && R() > 24e3) {
              L = await O(
                "single",
                "combinedMix",
                "fast",
                130,
                !1,
                !1,
                1,
                Math.min(14e3, R() * 0.25),
                "",
                I[0].nogo + ";" + I[3].nogo,
              );
              j = await A(L.names);
            }
            if (R() > 9e3) {
              L = await O(
                "pool",
                "pool1",
                "thermal",
                d.extreme ? 70 : 110,
                d.noHighways,
                d.noTolls,
                d.noHighways ? 1 : 2,
                Math.min(25e3, R() - 4500),
                "2",
              );
              j = await A(L.names);
            }
            if (!j.complete)
              for (let Ee = 3; Ee < I.length && R() > 12e3; Ee++) {
                L = await O(
                  "single",
                  "sectionMix" + Ee,
                  "fast",
                  130,
                  !1,
                  !1,
                  1,
                  Math.min(11e3, R() - 4e3),
                  "",
                  I[Ee].nogo,
                );
                j = await A(L.names);
              }
            if (!j.complete && !d.extreme && R() > 1e4) {
              L = await O(
                "single",
                "priceFrontier",
                "compromise",
                130,
                d.noHighways,
                d.noTolls,
                1,
                Math.min(12e3, R() - 3e3),
                "",
                "",
                d.noTolls ? 0 : 0.16,
                8,
              );
              j = await A(L.names);
            }
          }
          if (a && B().length) {
            u("Actualisation du trafic des variantes…");
            await a.refresh(
              B()
                .slice(0, 4)
                .map((e) => e.normal),
              0,
              6,
            );
            j = f.select(B(), d);
            const He = B()
              .map((e) => e.normal)
              .sort(
                (e, t) =>
                  (t.traffic?.delaySeconds || 0) -
                  (e.traffic?.delaySeconds || 0),
              )[0];
            const ke = He ? a.avoid(He) : [];
            for (let Se = 0; Se < Math.min(2, ke.length) && R() > 9e3; Se++) {
              L = await O(
                "single",
                "trafficMix" + Se,
                Se ? "compromise" : "fast",
                130,
                d.noHighways,
                d.noTolls,
                1,
                Math.min(13e3, R() - 4e3),
                "",
                ke[Se],
                0,
                Se ? 4 : 0,
              );
              j = await A(L.names);
            }
          }
          j = f.select(B(), d);
          if (!j.cards.length)
            throw Error(
              "Aucun trajet complet compatible avec les options. " +
                (k.at(-1) || ""),
            );
          let K = j.cards.map((e) => {
            const o = { ...(e.role === "fast" ? e.normal : e.active) };
            o.label =
              e.role === "fast"
                ? "Le plus rapide"
                : e.role === "economy"
                  ? d.extreme
                    ? "Extremiling"
                    : "Éco"
                  : "Compromis";
            o.isBaseline = e.role === "fast";
            o.selectionVersion = t.VERSION;
            o.selectionRole = e.role;
            o.selectionName = e.name;
            o.selectionReasons = e.reason;
            o.savingsComponents = e.savings;
            o.timeTradeoff = e.timeTradeoff || null;
            o.routingStrategy = C.get(e.name) || null;
            o.routingMix = {
              motorwayKm: o.roads.segments.reduce(
                (e, t) => e + (t.roadClass === "motorway" ? t.km : 0),
                0,
              ),
              freeFastKm: o.roads.segments.reduce(
                (e, t) =>
                  e +
                  (!t.toll && /^(motorway|trunk)$/.test(t.roadClass)
                    ? t.km
                    : 0),
                0,
              ),
              mainRoadKm: o.roads.segments.reduce(
                (e, t) =>
                  e +
                  (/^(primary|secondary|tertiary)$/.test(t.roadClass)
                    ? t.km
                    : 0),
                0,
              ),
            };
            o.estimateOnly = !0;
            o.sharedGeometry = !!e.sharedGeometry;
            return o;
          });
          const V = j.reference
            ? {
                route: { ...j.reference.normal, isBaseline: !0 },
                planKey: t.rules(d).key,
                version: t.VERSION,
                label: d.noHighways
                  ? "Le plus rapide sans autoroute"
                  : "Le plus rapide · options respectées",
              }
            : null;
          K = t.comparisonRoutes(K, V, d);
          return {
            routes: K,
            reference: V,
            errors: j.complete ? [] : k,
            diagnostics: {
              adaptiveCorridors: !d.extreme,
              discoveryBudgetMs: d.extreme ? null : M.budgetMs,
              approximateCandidateSearch: !0,
              jobs: H,
              errors: k,
              snapping: b,
              traffic: a
                ? { status: a.getStatus(), sampled: !0, forecast: !1 }
                : null,
              complete: j.complete,
              closeEconomyCandidates: j.closeEconomyCandidates,
            },
            elapsedMs: performance.now() - p,
            modelVersion: t.VERSION,
          };
        } finally {
          if (F)
            try {
              await o("localEnd", { session: F });
            } catch (Ce) {}
          T.clear();
          N.clear();
        }
      },
    };
  }
  e.HCLocalPlanner = { create: c, route: s, physicalKey: a };
  typeof module != "undefined" && (module.exports = e.HCLocalPlanner);
})(typeof window != "undefined" ? window : globalThis);
