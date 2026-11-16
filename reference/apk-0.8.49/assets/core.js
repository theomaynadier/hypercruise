(function (e) {
  "use strict";
  const t = 13,
    r = 9.80665;
  const a = {
    name: "Peugeot 306 · 1.9 TD",
    base: 3.5,
    price: 1.75,
    tollClass: 1,
    voice: !0,
    noTolls: !1,
    mass: 1300,
    calibrationMass: 1300,
    fuelEnergy: 36e6,
    crr: 0.012,
    cdA: 0.65,
    airDensity: 1.2,
    auxPower: 700,
    idleRate: 0.7,
    urbanStops: 1,
    lowSpeedLoss: 0.4,
    enginePower: 66e3,
    driveEfficiency: 0.88,
    highLoadLoss: 0.12,
    headingUp: !0,
    noHighways: !1,
    extreme: !1,
    flatPriority: 2,
    urbanPriority: 3,
    smallPriority: 3,
  };
  const n = (e, t, r) => Math.max(t, Math.min(r, e));
  function s(e) {
    let t = 0,
      r = 0,
      a = 0,
      n = [];
    function s() {
      let r,
        a = 0,
        n = 0;
      do {
        if (t >= e.length) throw Error("Géométrie invalide");
        r = e.charCodeAt(t++) - 63;
        n |= (r & 31) << a;
        a += 5;
      } while (r >= 32);
      return n & 1 ? ~(n >> 1) : n >> 1;
    }
    while (t < e.length) {
      r += s();
      a += s();
      n.push([r / 1e6, a / 1e6]);
    }
    return n;
  }
  function o(e) {
    let t = 0,
      r = 0,
      a = "";
    function n(e) {
      e = e < 0 ? ~(e << 1) : e << 1;
      while (e >= 32) {
        a += String.fromCharCode(63 + (32 | (e & 31)));
        e >>>= 5;
      }
      a += String.fromCharCode(e + 63);
    }
    for (let a of e) {
      let e = Math.round(a[0] * 1e6),
        s = Math.round(a[1] * 1e6);
      n(e - t);
      n(s - r);
      t = e;
      r = s;
    }
    return a;
  }
  function i(e, t) {
    let r = Math.PI / 180,
      a = (t[0] - e[0]) * r,
      n = (t[1] - e[1]) * r;
    let s =
      Math.sin(a / 2) ** 2 +
      Math.cos(e[0] * r) * Math.cos(t[0] * r) * Math.sin(n / 2) ** 2;
    return 12742e3 * Math.atan2(Math.sqrt(s), Math.sqrt(Math.max(0, 1 - s)));
  }
  function l(e) {
    let t = [0];
    for (let r = 1; r < e.length; r++) t.push(t[r - 1] + i(e[r - 1], e[r]));
    return t;
  }
  function u(e, r) {
    if (!e?.legs?.length) throw Error("Tracé routier absent");
    let a = [],
      n = [],
      i = 0;
    for (let t of e.legs) {
      let e = s(t.shape);
      for (let e of t.maneuvers)
        n.push({
          ...e,
          begin: e.begin_shape_index + i,
          end: e.end_shape_index + i,
        });
      a.push(...e);
      i += e.length;
    }
    let u = l(a);
    return {
      label: r,
      km: e.summary.length,
      seconds: e.summary.time,
      originalSeconds: e.summary.time,
      toll: e.summary.has_toll,
      highway: e.summary.has_highway,
      ferry: e.summary.has_ferry,
      encodedPolyline: o(a),
      coordinates: a,
      steps: n,
      cumulative: u,
      modelVersion: t,
    };
  }
  function m(e, t, r) {
    let a = Math.cos((e[0] * Math.PI) / 180),
      s = (e[1] - t[1]) * a,
      o = e[0] - t[0],
      l = (r[1] - t[1]) * a,
      u = r[0] - t[0],
      m = n((s * l + o * u) / (l * l + u * u || 1), 0, 1);
    let c = [t[0] + (r[0] - t[0]) * m, t[1] + (r[1] - t[1]) * m];
    return { t: m, pos: c, meters: i(e, c) };
  }
  function c(e, t, r) {
    let a = { meters: 1 / 0, index: 0, t: 0 };
    let n = r == null ? 0 : Math.max(0, r - 15),
      s =
        r == null
          ? e.coordinates.length - 1
          : Math.min(e.coordinates.length - 1, r + 220);
    for (let r = n; r < s; r++) {
      let n = m(t, e.coordinates[r], e.coordinates[r + 1]);
      n.meters < a.meters && (a = { ...n, index: r });
    }
    if (r != null && a.meters > 200) return c(e, t, null);
    a.progress = e.cumulative[a.index] + i(e.coordinates[a.index], a.pos);
    return a;
  }
  function d(e, t) {
    let r = Math.PI / 180,
      a = e[0] * r,
      n = t[0] * r,
      s = (t[1] - e[1]) * r;
    return (
      (Math.atan2(
        Math.sin(s) * Math.cos(n),
        Math.cos(a) * Math.sin(n) - Math.sin(a) * Math.cos(n) * Math.cos(s),
      ) /
        r +
        360) %
      360
    );
  }
  function h(e, t) {
    return ((t - e + 540) % 360) - 180;
  }
  function f(e, t) {
    let r = 0,
      a = e.length - 1;
    while (r < a) {
      let n = (r + a + 1) >> 1;
      e[n] <= t ? (r = n) : (a = n - 1);
    }
    return Math.min(r, e.length - 2);
  }
  function p(e, t) {
    let r = e.cumulative,
      a = f(r, n(t, 0, r.at(-1))),
      s = n((t - r[a]) / (r[a + 1] - r[a] || 1), 0, 1),
      o = e.coordinates[a],
      i = e.coordinates[a + 1];
    return [o[0] + (i[0] - o[0]) * s, o[1] + (i[1] - o[1]) * s];
  }
  function g(e, t = 1600, r = 80) {
    let a = e.cumulative.at(-1),
      n = Math.min(t - 1, Math.max(1, Math.ceil(a / r)));
    return Array.from({ length: n + 1 }, (t, r) => {
      let s = (a * r) / n,
        o = p(e, s);
      return { distance: s, lat: o[0], lon: o[1] };
    });
  }
  function y(e) {
    return o(g(e, 24).map((e) => [e.lat, e.lon]));
  }
  function b(e, t, r) {
    const a = 0.005;
    let n = e._grid;
    if (!n) {
      n = new Map();
      for (let t = 0; t < e.coordinates.length - 1; t++) {
        let r = e.coordinates[t],
          s = e.coordinates[t + 1],
          o = [
            Math.floor(Math.min(r[0], s[0]) / a),
            Math.floor(Math.max(r[0], s[0]) / a),
          ],
          i = [
            Math.floor(Math.min(r[1], s[1]) / a),
            Math.floor(Math.max(r[1], s[1]) / a),
          ];
        if ((o[1] - o[0] + 1) * (i[1] - i[0] + 1) > 2e4)
          throw Error("Géométrie trop discontinue");
        for (let e = o[0]; e <= o[1]; e++)
          for (let r = i[0]; r <= i[1]; r++) {
            let a = e + ":" + r;
            n.has(a) || n.set(a, []);
            n.get(a).push(t);
          }
      }
      e._grid = n;
    }
    let s = r / 11e4,
      o = s / Math.max(0.1, Math.cos((t[0] * Math.PI) / 180)),
      i = new Set();
    for (
      let l = Math.floor((t[0] - s) / a);
      l <= Math.floor((t[0] + s) / a);
      l++
    )
      for (
        let s = Math.floor((t[1] - o) / a);
        s <= Math.floor((t[1] + o) / a);
        s++
      )
        for (let a of n.get(l + ":" + s) || []) {
          if (i.has(a)) continue;
          i.add(a);
          if (m(t, e.coordinates[a], e.coordinates[a + 1]).meters <= r)
            return !0;
        }
    return !1;
  }
  function M(e, t, r = 65) {
    let a = g(e, 700, 350),
      n = 0;
    for (let e of a) b(t, [e.lat, e.lon], r) && n++;
    return n / a.length;
  }
  function v(e, t) {
    let r = Math.min(M(e, t, 100), M(t, e, 100)),
      a = Math.min(e.km, t.km) * (1 - r);
    return (
      r < 0.9 && a > Math.max(0.4, Math.min(6, 0.04 * Math.min(e.km, t.km)))
    );
  }
  function w(e, t) {
    return (
      Math.abs(e.km - t.km) < Math.max(0.08, 0.002 * Math.max(e.km, t.km)) &&
      M(e, t, 25) > 0.995 &&
      M(t, e, 25) > 0.995
    );
  }
  function x(e) {
    let t = [];
    for (let r of e) {
      let e = t.findIndex((e) => w(e, r));
      e < 0
        ? t.push(r)
        : Number.isFinite(r.energy?.liters) &&
          r.energy.liters < (t[e].energy?.liters ?? 1 / 0) &&
          (t[e] = r);
    }
    return t;
  }
  function _(e, t) {
    let r = t.cumulative.at(-1) / e.cumulative.at(-1);
    return (
      r > 0.92 &&
      r < 1.08 &&
      M(e, t, 85) > 0.96 &&
      M(t, e, 85) > 0.96 &&
      i(e.coordinates[0], t.coordinates[0]) < 160 &&
      i(e.coordinates.at(-1), t.coordinates.at(-1)) < 160
    );
  }
  function k(e) {
    let r = !!e.extreme,
      a = r || !!e.noHighways,
      n = !!e.noTolls;
    return {
      extreme: r,
      noHighways: a,
      noTolls: n,
      cruise: r ? 70 : 110,
      key: JSON.stringify([
        t,
        r,
        a,
        n,
        e.mass,
        e.base,
        e.calibrationMass,
        e.price,
        e.tollClass || 1,
      ]),
    };
  }
  function N(e) {
    let t = n(Number(e.flatPriority) || 2, 1, 3),
      r = n(Number(e.urbanPriority) || 3, 1, 3),
      a = n(Number(e.smallPriority) || 3, 1, 3);
    return [
      {
        label: "Départementales fluides",
        speed: 65,
        massFactor: 1,
        town: 0.025 * r,
        small: 0.35 * a,
        main: 0.12,
      },
      {
        label: "Vallées et plat",
        speed: 60,
        massFactor: 1 + 0.2 * t,
        town: 0.03 * r,
        small: 0.4 * a,
        main: 0.06,
      },
      {
        label: "Contournement des villes",
        speed: 65,
        massFactor: 1 + 0.1 * t,
        town: 0.065 * r,
        small: 0.4 * a,
        main: 0.1,
      },
    ];
  }
  function P(e, t, a) {
    let n = k(t),
      s = {
        NO_TOLLS: n.noTolls ? "true" : "false",
        NO_HIGHWAYS: n.noHighways ? "true" : "false",
        SPEED: a.speed,
        SEARCH_MASS: Math.round(t.mass * a.massFactor),
        ROLL: (t.mass * r * t.crr).toFixed(3),
        AIR: (0.5 * t.airDensity * t.cdA).toFixed(5),
        AUX: t.auxPower,
        TOWN: a.town.toFixed(3),
        SMALL: a.small.toFixed(3),
        MAIN: a.main.toFixed(3),
      };
    return e.replace(/@([A-Z_]+)@/g, (e, t) => {
      if (!(t in s)) throw Error("Profil incomplet");
      return String(s[t]);
    });
  }
  function E(e, t) {
    let r = e.features?.find((e) => e.geometry?.type === "LineString"),
      a = r?.geometry.coordinates;
    if (!a || a.length < 2) throw Error("Aucune variante économe trouvée");
    let n = a.map((e) => [e[1], e[0]]),
      s = l(n);
    return {
      label: t,
      coordinates: n,
      cumulative: s,
      km: s.at(-1) / 1e3,
      seconds: Number(r.properties["total-time"]),
      searchEnergy: Number(r.properties["total-energy"]),
      searchAscent: Number(r.properties["filtered ascend"]),
      provider: "BRouter",
    };
  }
  function S(e, r) {
    let a = r.edges;
    if (
      !Array.isArray(a) ||
      !a.length ||
      a.some(
        (e) =>
          ![
            "motorway",
            "trunk",
            "primary",
            "secondary",
            "tertiary",
            "unclassified",
            "residential",
            "service_other",
          ].includes(e.road_class) ||
          typeof e.toll != "boolean" ||
          !Number.isFinite(e.length) ||
          e.length < 0 ||
          !Number.isFinite(e.density) ||
          !Number.isFinite(e.speed),
      )
    )
      return { status: "unavailable", reason: "Attributs routiers incomplets" };
    let n = a.reduce((e, t) => e + t.length, 0);
    if (Math.abs(n - e.km) > Math.max(0.3, e.km * 0.04))
      return { status: "unavailable", reason: "Tracé routier incomplet" };
    let o = r.shape ? s(r.shape) : e.coordinates,
      i = l(o),
      u = e.cumulative.at(-1) / i.at(-1),
      m = 0;
    let c = a.map((t) => {
      let r = Number.isInteger(t.begin_shape_index)
          ? i[t.begin_shape_index] * u
          : m,
        a = Number.isInteger(t.end_shape_index)
          ? i[t.end_shape_index] * u
          : r + (t.length * 1e3 * e.cumulative.at(-1)) / (n * 1e3);
      m = a;
      let s = ["motorway", "trunk"].includes(t.road_class),
        o =
          !s &&
          ((t.road_class === "residential" &&
            (t.density >= 4 || (t.speed_limit > 0 && t.speed_limit <= 50))) ||
            (t.road_class === "service_other" && t.density >= 6) ||
            (t.density >= 8 && t.speed_limit > 0 && t.speed_limit <= 60));
      return {
        from: r,
        to: a,
        km: t.length,
        roadClass: t.road_class,
        names: t.names || [],
        wayId: t.way_id || null,
        departmental: (t.names || []).some((e) =>
          /(?:^|[; ])D\s*\d+[A-Z]?\b/i.test(
            typeof e == "string" ? e : e.value || e.name || "",
          ),
        ),
        speed: t.speed,
        limit: t.speed_limit || 0,
        density: t.density,
        urban: o,
        small: ["unclassified", "service_other"].includes(t.road_class),
        surface: t.surface || "unknown",
        unpaved: t.unpaved === !0,
        bridge: t.bridge === !0,
        tunnel: t.tunnel === !0,
        roundabout: t.roundabout === !0,
        trafficSignal:
          t.traffic_signal === !0 || t.end_node?.traffic_signal === !0,
        stopImpact: t.end_node?.stop_impact || 0,
        use: t.use,
        toll: t.toll,
        lanes: t.lane_count || 0,
      };
    });
    if (
      c.some(
        (e) =>
          !Number.isFinite(e.from) || !Number.isFinite(e.to) || e.to < e.from,
      )
    )
      return { status: "unavailable", reason: "Attributs mal positionnés" };
    let d = a.some(
        (e) =>
          ["motorway", "trunk"].includes(e.road_class) || e.speed_limit > 90,
      ),
      h = a.some((e) => e.toll),
      f = c.filter((e) => e.urban).reduce((e, t) => e + t.km, 0),
      p = c.filter((e) => e.small).reduce((e, t) => e + t.km, 0),
      g = c
        .filter(
          (e) =>
            ["compacted", "dirt", "gravel", "path", "impassable"].includes(
              e.surface,
            ) ||
            (e.unpaved && e.surface === "unknown"),
        )
        .reduce((e, t) => e + t.km, 0);
    return {
      status: "ready",
      expressway: d,
      toll: h,
      urbanKm: f,
      smallKm: p,
      roughKm: g,
      urbanKnown: !0,
      km: n,
      segments: c,
      version: t,
      source: "Valhalla · classes, limites, densité et intersections",
    };
  }
  function K(e, t) {
    let r = k(t);
    if (e.roads?.status !== "ready") return !1;
    if (
      r.noTolls &&
      (e.toll !== !1 || e.roads.toll || (e.tollQuote?.euros || 0) > 0)
    )
      return !1;
    if (
      r.noHighways &&
      e.roads.segments?.some((e) => e.roadClass === "motorway")
    )
      return !1;
    if (
      e.ferry ||
      e.roads.roughKm > 0.05 ||
      e.roads.segments?.some((e) => e.private)
    )
      return !1;
    return !0;
  }
  function L(e, r, a) {
    let s = r.height || r.range_height?.map((e) => e[1]);
    if (
      !s ||
      s.length !== e.length ||
      s.some(
        (e) =>
          typeof e != "number" || !Number.isFinite(e) || e < -500 || e > 9e3,
      )
    )
      return {
        status: "unavailable",
        reason: "Altitude manquante sur le trajet",
      };
    s = s.slice();
    let o = 0;
    for (let t of a?.segments || []) {
      if (!t.bridge && !t.tunnel) continue;
      let r = e
        .map((e, r) => (e.distance > t.from && e.distance < t.to ? r : -1))
        .filter((e) => e >= 0);
      if (!r.length) continue;
      let a = Math.max(0, r[0] - 1),
        n = Math.min(e.length - 1, r.at(-1) + 1);
      for (let t of r) {
        s[t] =
          s[a] +
          ((s[n] - s[a]) * (e[t].distance - e[a].distance)) /
            (e[n].distance - e[a].distance || 1);
        o++;
      }
    }
    s.length > 6 &&
      (s = s.map((e, t, r) =>
        t === 0 || t === r.length - 1
          ? e
          : [r[t - 1], e, r[t + 1]].sort((e, t) => e - t)[1],
      ));
    let i = [0],
      l = 0,
      u = 0,
      m = 0;
    for (let e = 1; e < s.length; e++)
      if (l) {
        if (l === 1) {
          if (s[e] > s[m]) m = e;
          else if (s[m] - s[e] >= 5) {
            i.push(m);
            u = m;
            m = e;
            l = -1;
          }
        } else if (s[e] < s[m]) m = e;
        else if (s[e] - s[m] >= 5) {
          i.push(m);
          u = m;
          m = e;
          l = 1;
        }
      } else if (Math.abs(s[e] - s[u]) >= 5) {
        l = s[e] > s[u] ? 1 : -1;
        m = e;
      }
    l && m > i.at(-1) && i.push(m);
    i.at(-1) !== s.length - 1 && i.push(s.length - 1);
    let c = [],
      d = s[0];
    for (let t = 1; t < i.length; t++) {
      let r = i[t - 1],
        a = i[t],
        o = s[a] - s[r];
      for (let i = r + (t === 1 ? 0 : 1); i <= a; i++) {
        let t =
          Math.abs(o) < 5
            ? d
            : o > 0
              ? Math.max(d, n(s[i], s[r], s[a]))
              : Math.min(d, n(s[i], s[a], s[r]));
        c.push({ distance: e[i].distance, height: t });
        d = t;
      }
    }
    let h = 0,
      f = 0;
    for (let e = 1; e < c.length; e++) {
      let t = c[e].height - c[e - 1].height;
      h += Math.max(0, t);
      f += Math.max(0, -t);
    }
    return {
      status: "ready",
      ascent: h,
      descent: f,
      min: Math.min(...c.map((e) => e.height)),
      max: Math.max(...c.map((e) => e.height)),
      spacing: Math.round(e[1]?.distance || 0),
      samples: c,
      bridgeTunnelSamples: o,
      source: "Valhalla · terrain filtré, ponts/tunnels interpolés",
      version: t,
    };
  }
  function A(e) {
    let t = 75 / 3.6,
      a = e.calibrationMass * r * e.crr + 0.5 * e.airDensity * e.cdA * t * t,
      n = a * 1e5 + (e.auxPower * 1e5) / t;
    return n / (e.base * e.fuelEnergy);
  }
  function T(e, t) {
    let r = {
        motorway: 120,
        trunk: 100,
        primary: 80,
        secondary: 80,
        tertiary: 70,
        unclassified: 65,
        residential: 30,
        service_other: 20,
      }[e.roadClass],
      a = e.limit > 0 && e.limit < 255 ? e.limit : r,
      n = Math.min(
        a,
        e.urban
          ? e.speed > 0
            ? e.speed
            : a * 0.92
          : Math.max(e.speed || 0, r * 0.95),
      );
    if (t.habitual) return Math.max(1, n);
    let s =
        !e.urban &&
        !e.unpaved &&
        ["tertiary", "unclassified"].includes(e.roadClass),
      o = ["motorway", "trunk"].includes(e.roadClass),
      i = o ? 75 : Math.min(t.cruise || 65, s ? 65 : 1 / 0);
    return Math.max(1, Math.min(a, n, i));
  }
  function C(e, t) {
    let r = e._dist || (e._dist = e.samples.map((e) => e.distance)),
      a = f(r, t),
      s = e.samples[a],
      o = e.samples[a + 1];
    return (
      s.height +
      (o.height - s.height) *
        n((t - s.distance) / (o.distance - s.distance || 1), 0, 1)
    );
  }
  function F(e) {
    if (e._cells) return e._cells;
    let t = e.cumulative.at(-1),
      r = Math.max(40, t / 9500),
      a = new Set([0, t]);
    for (let e = r; e < t; e += r) a.add(e);
    for (let r of e.roads.segments) {
      a.add(n(r.from, 0, t));
      a.add(n(r.to, 0, t));
    }
    let s = [...a].sort((e, t) => e - t),
      o = [],
      l = 0;
    for (let t = 1; t < s.length; t++) {
      let r = s[t - 1],
        a = s[t];
      if (a - r < 0.1) continue;
      let n = (r + a) / 2;
      while (l < e.roads.segments.length - 1 && e.roads.segments[l].to < n) l++;
      let u = e.roads.segments[l],
        m = Math.min(45, Math.max(18, (a - r) / 2)),
        c = p(e, n - m),
        f = p(e, n),
        g = p(e, n + m),
        y = (Math.abs(h(d(c, f), d(f, g))) * Math.PI) / 180,
        b = y > 0.045 ? (i(c, f) + i(f, g)) / Math.max(0.01, 2 * y) : 1 / 0,
        M = b < 900 ? Math.sqrt(1.6 * b) * 3.6 : 1 / 0;
      o.push({
        from: r,
        to: a,
        d: a - r,
        e: u,
        curve: Math.max(10, M),
        dh:
          e.elevation?.status === "ready"
            ? C(e.elevation, a) - C(e.elevation, r)
            : 0,
      });
    }
    return (e._cells = o);
  }
  function H(e, t) {
    let r = F(e),
      a = e.plan || { cruise: 75 },
      n = r.map((e) => Math.min(T(e.e, a), e.curve) / 3.6);
    for (let e = n.length - 2; e >= 0; e--)
      n[e] = Math.min(n[e], Math.sqrt(n[e + 1] ** 2 + 2.4 * r[e].d));
    for (let e = 1; e < n.length; e++)
      n[e] = Math.min(n[e], Math.sqrt(n[e - 1] ** 2 + 0.9 * r[e].d));
    return { cells: r, speed: n };
  }
  function R(e, t, a = 1) {
    let s = A(t),
      o = s * t.fuelEnergy,
      i = e.plan || { cruise: 75 },
      l = t.mass,
      u = 0,
      m = 0,
      c = 0,
      d = 0,
      h = 0,
      f = 0,
      p = 0,
      g = 0,
      y = 0,
      b = 0,
      M = 0,
      v = 0;
    let { cells: w, speed: x } = H(e, t),
      _ = x[0] || 0;
    let k = 0.5 * l * _ ** 2;
    m += k;
    u += k;
    d += k;
    for (let e = 0; e < w.length; e++) {
      let a = w[e],
        s = Math.max(0.5, x[e]),
        o = a.d / s,
        f = 0.5 * l * (s * s - _ * _),
        p = a.e.surface === "paved_rough" ? 1.12 : a.e.unpaved ? 1.5 : 1,
        g = l * r * t.crr * p * a.d,
        b = 0.5 * t.airDensity * t.cdA * s * s * a.d,
        k = g + b + f,
        N = Math.max(0, k + l * r * a.dh),
        P = N / o / t.driveEfficiency + t.auxPower;
      M = Math.max(M, P);
      a.dh / a.d > 0.04 && (v += a.d);
      let E = 1 + (t.lowSpeedLoss * Math.max(0, 60 - s * 3.6)) / 60,
        S = 1 + t.highLoadLoss * n((P / t.enginePower - 0.55) / 0.45, 0, 1),
        K = Math.max(0, k) / o / t.driveEfficiency + t.auxPower,
        L = 1 + t.highLoadLoss * n((K / t.enginePower - 0.55) / 0.45, 0, 1);
      u += (Math.max(0, k) + t.auxPower * o) * E * L;
      m += (N + t.auxPower * o) * E * S;
      d += Math.max(0, f);
      c += t.auxPower * o;
      h += o;
      a.curve < T(a.e, i) - 8 && (y += a.d);
      _ = s;
    }
    let N = [],
      P = -1 / 0,
      E = -1 / 0;
    for (let t of e.roads.segments) {
      let e = t.trafficSignal && t.to - P > 45;
      e && (P = t.to);
      let r = t.roundabout && t.from - E > 80;
      t.roundabout && (E = t.to);
      let a = e
        ? 0.45
        : r
          ? 0.12
          : !["motorway", "trunk"].includes(t.roadClass) && t.stopImpact >= 4
            ? Math.min(0.25, (t.stopImpact / 7) * 0.2)
            : 0;
      a &&
        N.push({
          at: t.to,
          e: t,
          probability: a,
          wait: e ? 16 : 5,
          target: r ? 20 : 0,
        });
    }
    let S = new Map(),
      K = 0;
    for (let e of N) {
      while (K < w.length - 1 && w[K].to < e.at) K++;
      let r = x[K],
        n = Math.min(r, e.target / 3.6),
        s = e.probability * a,
        o = 0.5 * l * Math.max(0, r * r - n * n) * s;
      f += o;
      p += (t.idleRate * e.wait * s) / 3600;
      g += s;
      h += (e.wait + (r - n) / 0.8) * s;
      b += e.wait * s;
      S.set(e.e, (S.get(e.e) || 0) + e.probability);
    }
    let L = new Map();
    for (let e = 0; e < w.length; e++) {
      let t = w[e].e,
        r = L.get(t) || { v2: 0, d: 0 };
      r.v2 += x[e] ** 2 * w[e].d;
      r.d += w[e].d;
      L.set(t, r);
    }
    for (let r of e.roads.segments) {
      if (!r.urban) continue;
      let e = Math.max(0, r.km * t.urbanStops - (S.get(r) || 0)) * a;
      if (!e) continue;
      let n = L.get(r),
        s = n ? Math.sqrt(n.v2 / n.d) : T(r, i) / 3.6;
      f += 0.5 * l * s * s * e;
      p += (t.idleRate * 16 * e) / 3600;
      g += e;
      h += (16 + s / 0.8) * e;
      b += 16 * e;
    }
    let C = (m + f) / o + p,
      F = u / o;
    return {
      liters: C,
      flatLiters: F,
      reliefLiters: (m - u) / o,
      uphillLiters: (l * r * (e.elevation?.ascent || 0)) / o,
      urbanLiters: f / o + p,
      accelerationLiters: d / o,
      estimatedStops: g,
      curvyKm: y / 1e3,
      steepKm: v / 1e3,
      maxPowerKw: M / 1e3,
      powerLimited: M > t.enginePower,
      urbanDelay: b,
      seconds: h,
      efficiency: s,
    };
  }
  function I(e, r) {
    if (e.nativeFuel) {
      let n = { ...a, ...r },
        s = e.nativeFuel;
      if (
        s.version !== t ||
        s.physicalKey !==
          JSON.stringify([
            Number(n.base),
            Number(n.mass),
            Number(n.calibrationMass),
          ])
      )
        return {
          complete: !1,
          liters: NaN,
          reason: "Profil modifié : recalcule le trajet",
        };
      let o = Number.isFinite(e.traffic?.extraLiters)
          ? Math.max(0, e.traffic.extraLiters)
          : 0,
        i = s.liters + o;
      return {
        liters: i,
        trafficLiters: o,
        cost: i * n.price,
        per100: (i / e.km) * 100,
        complete: !0,
        elevationKnown: !0,
        urbanKnown: !0,
        native: !0,
        seconds: e.seconds,
        estimatedStops: e.diagnostic.stops + e.diagnostic.signals,
        reliefLiters: NaN,
      };
    }
    let n = { ...a, ...r },
      s =
        e.elevation?.status === "ready" &&
        e.roads?.status === "ready" &&
        e.elevation.version === t &&
        e.roads.version === t;
    if (!s)
      return {
        liters: NaN,
        cost: NaN,
        per100: NaN,
        complete: !1,
        elevationKnown: e.elevation?.status === "ready",
        urbanKnown: e.roads?.status === "ready",
        reason: "Relief ou attributs routiers manquants",
      };
    let o = A(n);
    if (!Number.isFinite(o) || o <= 0 || o >= 0.55)
      return {
        liters: NaN,
        cost: NaN,
        per100: NaN,
        complete: !1,
        reason: "Calibration incohérente avec les paramètres physiques",
      };
    let i = JSON.stringify([
      t,
      n.base,
      n.mass,
      n.calibrationMass,
      n.fuelEnergy,
      n.airDensity,
      n.crr,
      n.cdA,
      n.auxPower,
      n.idleRate,
      n.urbanStops,
      n.lowSpeedLoss,
      n.enginePower,
      n.driveEfficiency,
      n.highLoadLoss,
      e.plan,
    ]);
    if (e._fuelKey === i) return { ...e._fuel, cost: e._fuel.liters * n.price };
    let l = R(e, n),
      u = R(e, n, 0.55),
      m = R(e, n, 1.6),
      c = {
        ...l,
        cost: l.liters * n.price,
        per100: (l.liters / e.km) * 100,
        complete: !0,
        elevationKnown: !0,
        urbanKnown: !0,
        range: [Math.min(u.liters, l.liters), Math.max(m.liters, l.liters)],
        modelVersion: t,
      };
    e._fuelKey = i;
    e._fuel = c;
    return c;
  }
  function q(e, t = 5e4, r = 1200) {
    let a = [];
    for (let r = 0; r < e.coordinates.length; r++) {
      let n = e.coordinates[r - 1],
        s = e.coordinates[r];
      if (n) {
        let e = Math.ceil(i(n, s) / (t / 2));
        for (let t = 1; t < e; t++)
          a.push([
            n[0] + ((s[0] - n[0]) * t) / e,
            n[1] + ((s[1] - n[1]) * t) / e,
          ]);
      }
      a.push(s);
    }
    let n = l(a),
      s = [],
      u = 0;
    while (u < a.length - 1) {
      let i = u + 1;
      while (i < a.length - 1 && i - u + 1 < r && n[i + 1] - n[u] <= t) i++;
      let m = a.slice(u, i + 1),
        c = l(m);
      s.push({
        label: e.label,
        coordinates: m,
        cumulative: c,
        encodedPolyline: o(m),
        km: c.at(-1) / 1e3,
        offset: n[u],
        startIndex: u,
      });
      u = i;
    }
    return s;
  }
  function B(e, r) {
    if (!e.length) throw Error("Tracé vide");
    let a = [],
      n = [],
      s = [],
      u = [],
      m = 0,
      c = 0,
      f = 0;
    for (let [t, r] of e.entries()) {
      if (a.length && i(a.at(-1), r.coordinates[0]) > 3)
        throw Error("Jonction des tronçons non vérifiée");
      let o = a.length ? a.length - 1 : 0;
      a.push(...r.coordinates.slice(a.length ? 1 : 0));
      n.push(
        ...(r.steps || [])
          .filter((r) => t === e.length - 1 || ![4, 5, 6].includes(r.type))
          .map((a) => {
            let n = { ...a, begin: a.begin + o, end: a.end + o };
            if (t > 0 && [1, 2, 3].includes(a.type)) {
              let s = e[t - 1],
                o = p(s, Math.max(0, s.cumulative.at(-1) - 25)),
                i = r.coordinates[0],
                l = p(r, Math.min(25, r.cumulative.at(-1))),
                u = h(d(o, i), d(i, l));
              n.type = u > 35 ? 10 : u < -35 ? 15 : 8;
              n.instruction =
                (u > 35
                  ? "Tourne à droite"
                  : u < -35
                    ? "Tourne à gauche"
                    : "Continue") +
                " sur " +
                (a.street_names?.[0] || "le tracé") +
                ".";
              n.verbal_transition_alert_instruction = n.instruction;
            }
            return n;
          }),
      );
      s.push(
        ...(r.roads?.segments || []).map((e) => ({
          ...e,
          from: e.from + f,
          to: e.to + f,
        })),
      );
      u.push(
        ...(r.elevation?.samples || [])
          .filter((e) => !u.length || e.distance > 0)
          .map((e) => ({ ...e, distance: e.distance + f })),
      );
      c += r.km;
      m += r.originalSeconds || r.seconds || 0;
      f = l(a).at(-1);
    }
    let g = {
      label: r,
      coordinates: a,
      cumulative: l(a),
      encodedPolyline: o(a),
      km: c,
      originalSeconds: m,
      seconds: m,
      steps: n,
      toll: e.some((e) => e.toll),
      highway: e.some((e) => e.highway),
      ferry: e.some((e) => e.ferry),
      modelVersion: t,
    };
    s.length &&
      e.every((e) => e.roads?.status === "ready") &&
      (g.roads = {
        status: "ready",
        version: t,
        segments: s,
        toll: e.some((e) => e.roads.toll),
        expressway: e.some((e) => e.roads.expressway),
        roughKm: e.reduce((e, t) => e + t.roads.roughKm, 0),
        urbanKm: e.reduce((e, t) => e + t.roads.urbanKm, 0),
        smallKm: e.reduce((e, t) => e + t.roads.smallKm, 0),
        km: c,
        urbanKnown: !0,
      });
    if (u.length && e.every((e) => e.elevation?.status === "ready")) {
      let e = 0,
        r = 0;
      for (let t = 1; t < u.length; t++) {
        let a = u[t].height - u[t - 1].height;
        e += Math.max(0, a);
        r += Math.max(0, -a);
      }
      g.elevation = {
        status: "ready",
        version: t,
        samples: u,
        ascent: e,
        descent: r,
        min: Math.min(...u.map((e) => e.height)),
        max: Math.max(...u.map((e) => e.height)),
        source: "Terrain filtré par tronçon",
      };
    }
    return g;
  }
  function D(e) {
    let t = e.cumulative.at(-1),
      r = 0,
      a = 0,
      n = 0,
      s = 0,
      o = 0,
      i = 0;
    for (let l of e.roads.segments) {
      l.departmental && (s += l.km);
      let e = Math.max(0, Math.min(l.to, t - 1e3) - Math.max(l.from, 1e3)),
        u = (l.km * e) / Math.max(1, l.to - l.from);
      o += l.km - u;
      let m = [
          "tertiary",
          "unclassified",
          "residential",
          "service_other",
        ].includes(l.roadClass),
        c = !l.urban && ((m && !l.departmental) || l.narrow || l.private);
      m || l.departmental || l.urban || (i += u);
      if (c && u > 0) {
        r += u;
        a += u;
        n = Math.max(n, a);
      } else a = 0;
    }
    return {
      ok:
        n <= 0.6 &&
        r <= Math.max(1, e.km * 0.025) &&
        i <= Math.max(3, e.km * 0.15),
      riskKm: r,
      majorKm: i,
      departmentalKm: s,
      endpointKm: o,
      reason:
        "Corridor insuffisamment départemental ou voies locales rurales trop présentes",
    };
  }
  function O(e, r, a) {
    if (e.length && e.every((e) => e.selectionVersion === t)) {
      let t = e
        .filter((e) => K(e, a) && I(e, a).complete)
        .map((e) => ({ ...e, energy: I(e, a) }));
      const r = { economy: 0, compromise: 1, fast: 2 };
      t.sort((e, t) => r[e.selectionRole] - r[t.selectionRole]);
      t.forEach((e) => {
        e.rank =
          e.selectionRole === "economy"
            ? "green"
            : e.selectionRole === "fast"
              ? "red"
              : "orange";
        e.color = { green: "#218267", orange: "#bf851c", red: "#b94b43" }[
          e.rank
        ];
      });
      return t;
    }
    if (e.some((e) => e.nativeFuel) || r?.route?.nativeFuel) {
      let t = e
          .filter((e) => K(e, a) && I(e, a).complete)
          .map((e) => ({
            ...e,
            isBaseline: e.mode === "reference",
            energy: I(e, a),
          })),
        n = r?.route;
      n &&
        K(n, a) &&
        I(n, a).complete &&
        t.push({ ...n, isBaseline: !0, energy: I(n, a) });
      t.sort((e, t) => e.energy.liters - t.energy.liters);
      let s = [];
      for (let e of t) {
        s.every((t) => v(e, t)) && s.push(e);
        if (s.length === 3) break;
      }
      if (n && !s.some((e) => e.isBaseline) && s.every((e) => v(e, n))) {
        s = s.slice(0, 2);
        s.push({ ...n, isBaseline: !0, energy: I(n, a) });
      }
      s.sort((e, t) => e.energy.liters - t.energy.liters);
      s.forEach((e, t) => {
        e.rank = t === 0 ? "green" : e.isBaseline ? "red" : "orange";
        e.color = { green: "#218267", orange: "#bf851c", red: "#b94b43" }[
          e.rank
        ];
      });
      return s;
    }
    let n = e
      .filter((e) => K(e, a) && I(e, a).complete)
      .map((e) => ({ ...e, isBaseline: !1, energy: I(e, a) }));
    let s = r?.route;
    if (s) {
      s = { ...s, isBaseline: !0, energy: I(s, a) };
      s.seconds = s.originalSeconds || s.energy.seconds;
      n = n.filter((e) => v(e, s));
    }
    n.sort((e, t) => e.energy.liters - t.energy.liters);
    let o = [];
    n.length && o.push(n[0]);
    let i = n.find((e) => o.every((t) => v(e, t)));
    i && o.push(i);
    s && o.push(s);
    if (!s && o.length < 3) {
      let e = n.find((e) => o.every((t) => v(e, t)));
      e && o.push(e);
    }
    o.sort((e, t) => e.energy.liters - t.energy.liters);
    let l = o[0];
    for (let e of o) {
      e.rank = e === l ? "green" : e.isBaseline ? "red" : "orange";
      e.color = { green: "#218267", orange: "#bf851c", red: "#b94b43" }[e.rank];
    }
    return o;
  }
  function V(e) {
    let t = k(e);
    return {
      extreme: !1,
      noHighways: t.noHighways,
      noTolls: t.noTolls,
      key: t.key,
      options: {
        use_highways: t.noHighways ? 0 : 1,
        use_tolls: t.noTolls ? 0 : 1,
        exclude_highways: t.noHighways,
        exclude_tolls: t.noTolls,
        top_speed: 140,
        shortest: !1,
        maneuver_penalty: 5,
      },
    };
  }
  function j(e, r) {
    let a = k(r),
      n = e.filter((e) =>
        K(e, {
          ...r,
          extreme: !1,
          noHighways: a.noHighways,
          noTolls: a.noTolls,
        }),
      );
    if (!n.length) return null;
    let s = n.reduce((e, t) => (e.originalSeconds < t.originalSeconds ? e : t));
    s.plan = {
      habitual: !0,
      extreme: !1,
      noHighways: a.noHighways,
      noTolls: a.noTolls,
    };
    s.isBaseline = !0;
    return {
      route: s,
      planKey: a.key,
      kind: a.noHighways ? "fastest-local" : "fastest",
      label: a.noHighways
        ? "Le plus rapide sans autoroute"
        : "Le plus rapide autorisé",
      version: t,
    };
  }
  function J(t, r) {
    const a =
      e.HCTolls ||
      (typeof require == "function" ? require("./toll-cost.js") : null);
    return a
      ? a.total(t, r)
      : {
          complete: !1,
          totalEuros: null,
          fuelEuros: I(t, r).cost,
          tollEuros: null,
        };
  }
  function G(e, t, r) {
    if (!t?.route || t.planKey !== k(r).key)
      return { available: !1, reason: "Référence rapide indisponible" };
    const a = I(e, r),
      n = I(t.route, r);
    if (!a.complete || !n.complete)
      return { available: !1, reason: "Estimation incomplète" };
    const s = J(e, r),
      o = J(t.route, r),
      i = s.complete && o.complete;
    if (e.isBaseline)
      return {
        available: !0,
        totalAvailable: i,
        euros: 0,
        liters: 0,
        baseline: o,
        current: s,
        basis: "fuel+tolls",
        reason: i ? null : "Péages à confirmer",
      };
    if (!i)
      return {
        available: !1,
        totalAvailable: !1,
        reason: "Péages à confirmer",
        current: s,
        baseline: o,
        fuelEuros: n.cost - a.cost,
        basis: "fuel+tolls",
      };
    return {
      available: !0,
      totalAvailable: !0,
      euros: o.totalEuros - s.totalEuros,
      liters: n.liters - a.liters,
      fuelEuros: o.fuelEuros - s.fuelEuros,
      tollEuros: o.tollEuros - s.tollEuros,
      baseline: o,
      current: s,
      basis: "fuel+tolls",
    };
  }
  function U(e, t) {
    return e <= 1
      ? "#218267"
      : e === 2
        ? t === 0
          ? "#218267"
          : "#b94b43"
        : ["#218267", "#bf851c", "#b94b43"][Math.min(t, 2)];
  }
  function W(e, t) {
    return e <= 1 || t === 0
      ? "green"
      : e === 2 || t === e - 1
        ? "red"
        : "orange";
  }
  e.HC = {
    VERSION: t,
    defaults: a,
    decode: s,
    encode: o,
    distance: i,
    cumulative: l,
    normalize: u,
    project: m,
    match: c,
    bearing: d,
    angleDelta: h,
    pointAt: p,
    sampleRoute: g,
    signature: y,
    overlap: M,
    distinctCorridor: v,
    sameCorridor: w,
    corridorPreserved: _,
    unique: x,
    rules: k,
    routingProfiles: N,
    profileText: P,
    ecoSeed: E,
    roadMetrics: S,
    allowed: K,
    elevationProfile: L,
    calibratedEfficiency: A,
    cruiseSpeed: T,
    speedProfile: H,
    consumption: I,
    pieces: q,
    mergeRoutes: B,
    departmentalPolicy: D,
    comparisonRoutes: O,
    referenceOptions: V,
    chooseReference: j,
    costBreakdown: J,
    savings: G,
    rankColor: U,
    rankName: W,
  };
  typeof module != "undefined" && (module.exports = e.HC);
})(typeof window != "undefined" ? window : globalThis);
