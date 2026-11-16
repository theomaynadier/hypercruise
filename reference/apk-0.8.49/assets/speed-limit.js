(function (e) {
  "use strict";
  function t(e) {
    if (
      typeof e !== "string" ||
      /(?:^|\s)maxspeed:(?:conditional|variable|forward|backward|lanes)(?::[^= ]+)?=/.test(
        e,
      )
    )
      return null;
    const t = /(?:^|\s)maxspeed=([^=]*?)(?=\s+[\w:.-]+=|$)/
      .exec(e)?.[1]
      ?.trim();
    if (!t) return null;
    const n = /^(\d+(?:\.\d+)?)\s*(km\/h|kmh|kph|mph)?$/.exec(t);
    if (!n) return null;
    const r = Number(n[1]) * (n[2] === "mph" ? 1.609344 : 1);
    return r >= 5 && r <= 150 ? Math.round(r) : null;
  }
  function n(e, n, r) {
    if (!Array.isArray(r) || !r.length) return [];
    const i = r[0],
      s = i.indexOf("Longitude"),
      u = i.indexOf("Latitude"),
      o = i.indexOf("WayTags");
    if (s < 0 || u < 0 || o < 0) return [];
    const a = (e, t) => Math.round(e) + ":" + Math.round(t),
      l = new Map();
    e.forEach((e, t) => {
      const n = a(e[0] * 1e6, e[1] * 1e6);
      if (!l.has(n)) l.set(n, []);
      l.get(n).push(t);
    });
    let c = 0,
      f = true,
      m = [];
    for (const e of r.slice(1)) {
      const r = l.get(a(Number(e[s]), Number(e[u]))) || [];
      let i = 0,
        d = r.length;
      while (i < d) {
        const e = (i + d) >> 1;
        if (r[e] < c) i = e + 1;
        else d = e;
      }
      const h = r[i];
      if (h == null) {
        f = false;
        continue;
      }
      if (f && h > c) m.push({ from: n[c], to: n[h], value: t(e[o]) });
      c = h;
      f = true;
    }
    return m;
  }
  function r(e, t, n, r = Date.now()) {
    if (
      !n ||
      !t ||
      !Number.isFinite(t.accuracy) ||
      t.accuracy > 25 ||
      !Number.isFinite(t.time) ||
      r - t.time > 6e3 ||
      t.time - r > 2e3 ||
      n.meters > Math.max(10, Math.min(25, t.accuracy * 1.5))
    )
      return null;
    const i = e?.speedLimits;
    if (!Array.isArray(i) || !i.length) return null;
    let s = 0,
      u = i.length;
    while (s < u) {
      const e = (s + u) >> 1;
      if (i[e].to <= n.progress) s = e + 1;
      else u = e;
    }
    const o = i[s];
    return o &&
      n.progress >= o.from &&
      n.progress < o.to &&
      Number.isInteger(o.value) &&
      o.value >= 5 &&
      o.value <= 150
      ? o.value
      : null;
  }
  e.HCSpeedLimit = { parse: t, segments: n, at: r };
  if (typeof module !== "undefined") module.exports = e.HCSpeedLimit;
})(typeof window === "undefined" ? globalThis : window);
