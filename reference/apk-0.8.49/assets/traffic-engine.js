(function (e) {
  "use strict";
  const t = e.HC,
    o = 9e5,
    n = 3600;
  const r = (e, t, o) => Math.max(t, Math.min(o, e)),
    a = Number.isFinite;
  function s(e, t) {
    const n = e?.properties,
      r = e?.geometry?.coordinates;
    return (
      e?.geometry?.type === "LineString" &&
      Array.isArray(r) &&
      r.length >= 2 &&
      r.length <= 2500 &&
      r.every(
        (e) =>
          Array.isArray(e) &&
          e.length >= 2 &&
          e.every(a) &&
          Math.abs(e[0]) <= 180 &&
          Math.abs(e[1]) <= 85,
      ) &&
      a(n?.observedAt) &&
      t - n.observedAt <= o &&
      n.observedAt <= t + 2e3 &&
      a(n.confidence) &&
      n.confidence >= 0.5 &&
      n.confidence <= 1 &&
      ((a(n.currentSpeed) &&
        n.currentSpeed >= 0 &&
        n.currentSpeed <= 250 &&
        a(n.freeFlowSpeed) &&
        n.freeFlowSpeed > 0 &&
        n.freeFlowSpeed <= 250) ||
        (a(n.speedRatio) && n.speedRatio >= 0 && n.speedRatio <= 1))
    );
  }
  function i(e) {
    return e >= n ? 0 : Math.exp(-Math.max(0, e - 300) / 1e3);
  }
  function c(e, t) {
    const o = e.roads?.segments || [],
      n = e.traffic?.baseSeconds ?? e.originalSeconds ?? e.seconds,
      a = e.cumulative.at(-1);
    let s = e._trafficTimeline;
    if (!s) {
      let t = 0;
      s = o.map((e) => {
        const o = {
          from: e.from,
          to: e.to,
          start: t,
          seconds: e.baseSeconds || 0,
        };
        t += o.seconds;
        return o;
      });
      s.sum = t;
      e._trafficTimeline = s;
    }
    if (!s.sum) return n * r(t / Math.max(1, a), 0, 1);
    let i = 0,
      c = s.length - 1;
    while (i < c) {
      const e = (i + c) >> 1;
      if (s[e].to < t) i = e + 1;
      else c = e;
    }
    const f = s[i];
    return (
      ((f.start +
        f.seconds * r((t - f.from) / Math.max(1, f.to - f.from), 0, 1)) *
        n) /
      s.sum
    );
  }
  function f(e) {
    if (e._trafficGrid) return e._trafficGrid;
    const t = 0.002,
      o = new Map();
    for (let n = 0; n < e.coordinates.length - 1; n++) {
      const r = e.coordinates[n],
        a = e.coordinates[n + 1],
        s = Math.floor(Math.min(r[0], a[0]) / t),
        i = Math.floor(Math.max(r[0], a[0]) / t),
        c = Math.floor(Math.min(r[1], a[1]) / t),
        f = Math.floor(Math.max(r[1], a[1]) / t);
      if ((i - s + 1) * (f - c + 1) > 4e3) continue;
      for (let e = s; e <= i; e++)
        for (let t = c; t <= f; t++) {
          const r = e + ":" + t;
          if (!o.has(r)) o.set(r, []);
          o.get(r).push(n);
        }
    }
    return (e._trafficGrid = { size: t, grid: o });
  }
  function d(e, o) {
    const { size: n, grid: r } = f(e),
      a = Math.floor(o[0] / n),
      s = Math.floor(o[1] / n);
    let i = null;
    for (let n = -1; n <= 1; n++)
      for (let c = -1; c <= 1; c++)
        for (const f of r.get(a + n + ":" + (s + c)) || []) {
          const n = t.project(o, e.coordinates[f], e.coordinates[f + 1]);
          if (n.meters <= 35 && (!i || n.meters < i.meters))
            i = {
              ...n,
              index: f,
              progress: e.cumulative[f] + t.distance(e.coordinates[f], n.pos),
            };
        }
    return i;
  }
  function l(e, o, n) {
    o = (o || []).filter((e) => s(e, n));
    const r = o
      .map(
        (e) =>
          e._trafficId ||
          (e._trafficId = JSON.stringify([e.geometry, e.properties])),
      )
      .join("|");
    if (e._trafficIntervalKey === r) return e._trafficIntervals;
    const a = [];
    for (const r of o) {
      if (!s(r, n)) continue;
      const o = r.geometry.coordinates,
        i = r.properties;
      let c = null,
        f = 600;
      for (let n = 1; n < o.length && f > 0; n++) {
        const r = [o[n - 1][1], o[n - 1][0]],
          s = [o[n][1], o[n][0]],
          l = t.distance(r, s),
          u = Math.max(1, Math.ceil(l / 100));
        if (l > 1e4) {
          c = null;
          continue;
        }
        for (let o = 0; o <= u && f-- > 0; o++) {
          const n = [
              r[0] + ((s[0] - r[0]) * o) / u,
              r[1] + ((s[1] - r[1]) * o) / u,
            ],
            f = d(e, n);
          if (c && f && f.progress > c.q.progress + 1) {
            const o = f.progress - c.q.progress,
              r = t.distance(c.point, n),
              s = t.bearing(e.coordinates[f.index], e.coordinates[f.index + 1]);
            if (
              o < 250 &&
              o <= r * 1.35 + 10 &&
              Math.abs(t.angleDelta(t.bearing(c.point, n), s)) < 40
            )
              a.push({ from: c.q.progress, to: f.progress, p: i });
          }
          c = f ? { q: f, point: n } : null;
        }
      }
    }
    e._trafficIntervalKey = r;
    e._trafficIntervals = a;
    return a;
  }
  function u(e, o, n, s = Date.now(), f = 0) {
    const d = { ...t.defaults, ...n },
      u = e.traffic?.baseSeconds ?? e.originalSeconds ?? e.seconds,
      m = e.cumulative.at(-1),
      p = Math.max(0, u - c(e, f)),
      h = l(e, o, s).filter((e) => e.to > f),
      g = new Set([f, m]);
    for (const e of h) {
      g.add(Math.max(f, e.from));
      g.add(e.to);
    }
    for (const t of e.roads?.segments || [])
      if (t.to > f) {
        g.add(Math.max(f, t.from));
        g.add(Math.min(m, t.to));
      }
    const M = [...g].filter((e) => e >= f && e <= m).sort((e, t) => e - t);
    let v = 0,
      S = 0,
      y = 0,
      b = 0,
      x = 0;
    const w = [],
      A = new Set(),
      _ = h
        .flatMap((e) => [
          { at: e.from, add: e },
          { at: e.to, remove: e },
        ])
        .sort((e, t) => e.at - t.at),
      T = new Set();
    let F = 0;
    const I = t.calibratedEfficiency(d),
      R = I * d.fuelEnergy;
    for (let t = 1; t < M.length; t++) {
      const o = M[t - 1],
        n = M[t],
        l = (o + n) / 2;
      while (F < _.length && _[F].at <= l) {
        const e = _[F++];
        if (e.add) T.add(e.add);
        else T.delete(e.remove);
      }
      const u = [...T];
      if (!u.length) continue;
      u.sort(
        (e, t) =>
          t.p.confidence - e.p.confidence || t.p.observedAt - e.p.observedAt,
      );
      const m = u[0].p,
        p = Math.max(0.01, c(e, n) - c(e, o)),
        h = ((n - o) / p) * 3.6,
        g = c(e, o) - c(e, f) + v,
        I = m.confidence * i(Math.max(0, (s - m.observedAt) / 1e3 + g));
      y += n - o;
      if (g > 900) x += n - o;
      const q = a(m.currentSpeed) ? m.currentSpeed : h * m.speedRatio,
        E = a(m.freeFlowSpeed) ? m.freeFlowSpeed : h,
        C = r(q / Math.max(1, E), 0, 1),
        D = Math.max(2, h - Math.max(0, h - q) * I);
      let G = Math.max(0, (n - o) / (D / 3.6) - p),
        K = m.roadClosure && g < 1800 && m.confidence >= 0.7 && I > 0.2;
      if (K) {
        b++;
        if (!A.has(m)) {
          G += 900 * I;
          A.add(m);
        }
      }
      const L = C < 0.25 ? 1.5 : C < 0.5 ? 0.5 : C < 0.75 ? 0.15 : 0,
        H = ((n - o) / 1e3) * L * I,
        N = (0.5 * d.mass * (Math.min(h, 35) / 3.6) ** 2 * H) / Math.max(1, R),
        O = (d.idleRate * G) / 3600,
        j = O + N;
      v += G;
      S += j;
      if (G > 0 || K)
        w.push({
          from: o,
          to: n,
          delaySeconds: G,
          extraLiters: j,
          arrivalSeconds: g,
          confidence: m.confidence,
          closed: K,
        });
    }
    return {
      version: 1,
      baseSeconds: u,
      delaySeconds: v,
      extraLiters: S,
      remainingSeconds: p + v,
      observedKm: y / 1e3,
      coverage: r(y / Math.max(1, m - f), 0, 1),
      uncertainKm: x / 1e3,
      closedAhead: b > 0,
      sections: w,
      updatedAt: s,
      partial: true,
      forecast: false,
      rangeSeconds: [Math.max(0, v * 0.35), v * 1.8],
      rangeLiters: [S * 0.35, S * 1.8],
    };
  }
  function m(e, t, o, n = Date.now()) {
    e.traffic = u(e, t, o, n);
    e.seconds = e.traffic.baseSeconds + e.traffic.delaySeconds;
    return e;
  }
  function p(e) {
    const o = e.traffic?.sections || [],
      n = [];
    for (const e of o) {
      const t = n.at(-1);
      if (t && e.from - t.to < 150) {
        t.to = e.to;
        t.delaySeconds += e.delaySeconds;
        t.closed ||= e.closed;
      } else n.push({ ...e });
    }
    return n
      .filter(
        (t) =>
          (t.delaySeconds > 90 || t.closed) &&
          t.arrivalSeconds < 1800 &&
          t.from > 500 &&
          e.cumulative.at(-1) - t.to > 500,
      )
      .sort((e, t) => t.delaySeconds - e.delaySeconds)
      .slice(0, 2)
      .map((o) => {
        const n = t.pointAt(e, (o.from + o.to) / 2);
        return n[1] + "," + n[0] + ",120";
      });
  }
  function h(e, o = 0, n = 12) {
    const r = [];
    for (const a of [2, 7, 15, 25, 40, 1])
      for (const s of e) {
        const i = e.length === 1 ? o : 0,
          f = c(s, i) + a * 60;
        if (f > c(s, s.cumulative.at(-1))) continue;
        let d = i,
          l = s.cumulative.at(-1);
        for (let e = 0; e < 18; e++) {
          const e = (d + l) / 2;
          if (c(s, e) < f) d = e;
          else l = e;
        }
        const u = t.pointAt(s, (d + l) / 2);
        if (r.every((e) => t.distance([e.lat, e.lon], u) > 200))
          r.push({ lat: u[0], lon: u[1] });
        if (r.length >= n) return r;
      }
    return r;
  }
  function g({
    request: e,
    map: t,
    now: o = Date.now,
    enabled: n = () => true,
  }) {
    let r = [],
      a = "unavailable",
      i = null;
    function c() {
      return r.filter((e) => s(e, o()));
    }
    function f() {
      const e = t?.getTrafficObservations?.() || [];
      return [...c(), ...e.filter((e) => s(e, o()))];
    }
    async function d(t, d = 0, l = 12) {
      if (!n()) {
        r = [];
        a = "disabled";
        return [];
      }
      if (i) return i;
      const u = h(t, d, l);
      i = (async () => {
        try {
          if (u.length) {
            const t = await e("trafficRoute", { points: u });
            const n = new Map();
            for (const e of [
              ...c(),
              ...(t.features || []).filter((e) => s(e, o())),
            ]) {
              const t = e.geometry.coordinates,
                o = JSON.stringify([t[0], t.at(-1), t.length]);
              const r = n.get(o);
              if (!r || e.properties.observedAt >= r.properties.observedAt)
                n.set(o, e);
            }
            r = [...n.values()].slice(-96);
            a = t.status || "unavailable";
          }
        } catch (e) {
          a = "unavailable";
        } finally {
          i = null;
        }
        return f();
      })();
      return i;
    }
    return {
      refresh: d,
      snapshot: f,
      apply: (e, t, r = o()) => m(e, n() ? f() : [], t, r),
      estimate: (e, t, r = 0) => u(e, n() ? f() : [], t, o(), r),
      avoid: p,
      enabled: n,
      getStatus: () => a,
    };
  }
  e.HCTrafficEngine = {
    create: g,
    estimate: u,
    apply: m,
    avoid: p,
    sample: h,
    intervals: l,
    persistence: i,
    baseTimeAt: c,
    valid: s,
    MAX_AGE: o,
  };
  if (typeof module !== "undefined") module.exports = e.HCTrafficEngine;
})(typeof window !== "undefined" ? window : globalThis);
