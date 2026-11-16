/* Broad zones from published devices, including approximate nearby locations. */
(function (root) {
  'use strict';
  const DATA = root.HCDangerData || (typeof require === 'function' ? require('./danger-data.js') : null),
    cache = new WeakMap(),
    MAX_DISTANCE = 250,
    DIRECT_DISTANCE = 30;
  function projection(p, a, b) {
    const x = 111320 * Math.cos((p[0] * Math.PI) / 180),
      y = 111320,
      ax = (a[1] - p[1]) * x,
      ay = (a[0] - p[0]) * y,
      dx = (b[1] - a[1]) * x,
      dy = (b[0] - a[0]) * y,
      t = Math.max(0, Math.min(1, -(ax * dx + ay * dy) / (dx * dx + dy * dy || 1)));
    return { meters: Math.hypot(ax + t * dx, ay + t * dy), t };
  }
  function prepare(route, data = DATA) {
    if (
      !Array.isArray(route?.coordinates) ||
      !Array.isArray(route.cumulative) ||
      !Array.isArray(data?.entries)
    )
      return [];
    const points = route.coordinates,
      cum = route.cumulative,
      total = cum.at(-1),
      old = data === DATA ? cache.get(route) : null;
    if (
      old &&
      old.points === points &&
      old.cum === cum &&
      old.entries === data.entries &&
      old.version === data.version
    )
      return old.zones;
    if (points.length < 2 || points.length !== cum.length || !Number.isFinite(total) || total <= 0) return [];
    const grid = new Map(),
      cell = 0.02,
      hits = new Map();
    for (const row of data.entries) {
      if (!row || !Number.isFinite(row[1]) || !Number.isFinite(row[2])) continue;
      const key = Math.floor(row[1] / cell) + ':' + Math.floor(row[2] / cell);
      if (!grid.has(key)) grid.set(key, []);
      grid.get(key).push(row);
    }
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1],
        b = points[i];
      if (
        !a ||
        !b ||
        !a.every(Number.isFinite) ||
        !b.every(Number.isFinite) ||
        !Number.isFinite(cum[i - 1]) ||
        !Number.isFinite(cum[i]) ||
        cum[i] <= cum[i - 1]
      )
        continue;
      const latMargin = MAX_DISTANCE / 111320,
        lonMargin =
          latMargin / Math.max(0.1, Math.cos((Math.max(Math.abs(a[0]), Math.abs(b[0])) * Math.PI) / 180)),
        south = Math.min(a[0], b[0]) - latMargin,
        north = Math.max(a[0], b[0]) + latMargin,
        west = Math.min(a[1], b[1]) - lonMargin,
        east = Math.max(a[1], b[1]) + lonMargin,
        s = Math.floor(south / cell),
        n = Math.floor(north / cell),
        w = Math.floor(west / cell),
        e = Math.floor(east / cell);
      const candidates = [];
      // Coarse geometry still gets coverage; avoid scanning millions of empty cells.
      if ((n - s + 1) * (e - w + 1) > 200) {
        for (const row of data.entries)
          if (row && row[1] >= south && row[1] <= north && row[2] >= west && row[2] <= east)
            candidates.push(row);
      } else
        for (let lat = s; lat <= n; lat++)
          for (let lon = w; lon <= e; lon++) candidates.push(...(grid.get(lat + ':' + lon) || []));
      for (const row of candidates) {
        const q = projection([row[1], row[2]], a, b);
        if (q.meters > MAX_DISTANCE) continue;
        const distance = cum[i - 1] + q.t * (cum[i] - cum[i - 1]),
          list = hits.get(row[0]) || [],
          near = list.find((h) => Math.abs(h.distance - distance) <= MAX_DISTANCE * 2 + 100);
        if (!near)
          list.push({
            distance,
            meters: q.meters,
            id: row[0],
            speed: Number.isInteger(row[4]) && row[4] >= 5 && row[4] <= 150 ? row[4] : null,
          });
        else if (q.meters < near.meters) Object.assign(near, { distance, meters: q.meters });
        hits.set(row[0], list);
      }
    }
    const zones = [];
    for (const list of hits.values())
      for (const h of list) {
        const road = route.roads?.segments?.find((s) => h.distance >= s.from && h.distance < s.to),
          motorway = road?.roadClass === 'motorway',
          urban = road?.urban === true,
          span = motorway ? 4000 : urban ? 500 : 2000,
          quantum = motorway ? 1000 : urban ? 250 : 500,
          uncertainty = data.coordinateUncertainty?.[h.id] || 0;
        zones.push({
          from: Math.max(0, Math.floor((h.distance - span / 2) / quantum) * quantum),
          to: Math.min(total, Math.ceil((h.distance + span / 2) / quantum) * quantum),
          approximate: h.meters > DIRECT_DISTANCE || uncertainty > DIRECT_DISTANCE,
          speed: h.speed,
        });
      }
    zones.sort((a, b) => a.from - b.from);
    const merged = [];
    for (const z of zones) {
      const prev = merged.at(-1);
      if (prev && z.from <= prev.to + 50) {
        prev.to = Math.max(prev.to, z.to);
        prev.approximate ||= z.approximate;
        if (prev.speed !== z.speed) prev.speed = null;
      } else merged.push({ ...z });
    }
    if (data === DATA)
      cache.set(route, { points, cum, entries: data.entries, version: data.version, zones: merged });
    return merged;
  }
  function current(route, p, match, now = Date.now(), zones = null) {
    if (
      !p ||
      !match ||
      !Number.isFinite(p.accuracy) ||
      p.accuracy > 25 ||
      !Number.isFinite(p.time) ||
      now - p.time > 6000 ||
      p.time > now + 2000 ||
      !Number.isFinite(match.progress) ||
      !Number.isFinite(match.meters) ||
      match.meters > Math.max(10, Math.min(25, p.accuracy * 1.5))
    )
      return null;
    for (const z of zones || prepare(route)) {
      if (match.progress > z.to) continue;
      if (match.progress < z.from - 500) return null;
      return {
        active: match.progress >= z.from,
        meters: Math.max(0, Math.round((match.progress >= z.from ? z.to : z.from) - match.progress)),
        approximate: !!z.approximate,
      };
    }
    return null;
  }
  function label(value) {
    if (!value) return '';
    const d =
      value.meters >= 1000
        ? (Math.ceil(value.meters / 100) / 10).toLocaleString('fr-FR') + ' km'
        : Math.max(0, Math.ceil(value.meters / 50) * 50) + ' m';
    return value.active ? d + ' restants' : 'Dans ' + d;
  }
  root.HCDangerZones = { prepare, current, label };
  if (typeof module !== 'undefined') module.exports = root.HCDangerZones;
})(typeof window === 'undefined' ? globalThis : window);
