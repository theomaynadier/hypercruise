(function (root) {
  'use strict';
  function metrics(route) {
    const total = route.cumulative?.at(-1) || route.km * 1000,
      access = Math.min(900, total * 0.15);
    let burden = 0,
      minorKm = 0;
    for (const s of route.roads?.segments || []) {
      const km = Math.max(0, Math.min(s.to, total - access) - Math.max(s.from, access)) / 1000;
      if (!km) continue;
      const local = /^(residential|living_street|service|service_other)$/.test(s.roadClass),
        unknown = s.roadClass === 'unclassified',
        through = s.through || s.limit >= 50;
      const weight = s.rough
        ? 8
        : s.narrow
          ? 6
          : /^(service|service_other)$/.test(s.roadClass)
            ? 8
            : local
              ? 4
              : unknown
                ? through
                  ? 1
                  : 3
                : 0;
      burden += km * weight;
      if (weight) minorKm += km;
    }
    return { weightedKm: burden, minorKm, accessMeters: access };
  }
  function filter(items, p, routeOf = (x) => x) {
    if (!p.forceMainAxes || items.length < 2) return items;
    const rows = items.map((item) => ({ item, score: metrics(routeOf(item)).weightedKm })),
      best = Math.min(...rows.map((r) => r.score)),
      tolerance = Math.max(0.5, best * 0.1);
    return rows.filter((r) => r.score <= best + tolerance + 1e-9).map((r) => r.item);
  }
  root.HCMainAxes = { metrics, filter };
  if (typeof module !== 'undefined') module.exports = root.HCMainAxes;
})(typeof window === 'undefined' ? globalThis : window);
