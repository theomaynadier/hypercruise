(function (e) {
  "use strict";
  const t = e.HC,
    s =
      e.HCTollData ||
      (typeof require === "function" ? require("./toll-data.js") : null);
  function o(e, o = 5) {
    if (!e?.coordinates?.length || e.km < 35) return [];
    const n = new Map(),
      r = e.coordinates,
      i = e.cumulative;
    for (const e of s.stations) {
      if (e.kind !== "closed") continue;
      let s = null;
      for (let o = 1; o < r.length; o++) {
        const n = r[o - 1],
          l = r[o];
        if (
          e.lat < Math.min(n[0], l[0]) - 0.025 ||
          e.lat > Math.max(n[0], l[0]) + 0.025 ||
          e.lon < Math.min(n[1], l[1]) - 0.035 ||
          e.lon > Math.max(n[1], l[1]) + 0.035
        )
          continue;
        const a = t.project([e.lat, e.lon], n, l);
        if (a.meters > 2500 || (s && s.meters <= a.meters)) continue;
        s = {
          ...e,
          meters: a.meters,
          progress: i[o - 1] + a.t * (i[o] - i[o - 1]),
        };
      }
      if (s && (!n.has(e.key) || s.meters < n.get(e.key).meters))
        n.set(e.key, s);
    }
    const l = [...n.values()].sort((e, t) => e.progress - t.progress),
      a = [];
    for (let o = 1; o < l.length; o++) {
      const n = l[o - 1],
        r = l[o],
        c = r.progress - n.progress,
        f = s.pricesCents[[n.key, r.key].sort().join("~")];
      if (c < 2e3 || c > 6e4 || !Number.isFinite(f) || f <= 0) continue;
      const u = (n.progress + r.progress) / 2;
      if (u < 4e3 || u > i.at(-1) - 4e3) continue;
      const p = e.roads.segments.find((e) => u >= e.from && u <= e.to);
      if (p?.roadClass !== "motorway" || !p.toll) continue;
      const m = t.pointAt(e, u);
      a.push({
        label: n.label + " / " + r.label,
        nogo: [m[1], m[0], 150].join(","),
        progress: u,
        span: c,
        cents: f,
        from: n.key,
        to: r.key,
      });
    }
    const c = [];
    for (const e of a.sort((e, t) => t.cents - e.cents || e.span - t.span))
      if (c.every((t) => Math.abs(t.progress - e.progress) > 5e3)) {
        c.push(e);
        if (c.length === o) break;
      }
    return c;
  }
  e.HCMixSeeds = { seeds: o };
  if (typeof module !== "undefined") module.exports = e.HCMixSeeds;
})(typeof window !== "undefined" ? window : globalThis);
