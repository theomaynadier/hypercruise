/* Display-only colored edges, clipped to the selected route. No ETA/model changes. */
(function (root) {
  'use strict';
  function classify(p) {
    const ratio = Number.isFinite(p.speedRatio)
      ? p.speedRatio
      : Number.isFinite(p.currentSpeed) && p.freeFlowSpeed > 0
        ? p.currentSpeed / p.freeFlowSpeed
        : null;
    if (p.roadClosure === true) return 'jam';
    if (ratio !== null)
      return ratio >= 0 && ratio < 0.35 ? 'jam' : ratio >= 0.35 && ratio < 0.5 ? 'slow' : null;
    return p.status === 'jam' ? 'jam' : null;
  }
  function build(points, observations, now = Date.now()) {
    const C = root.HC,
      E = root.HCTrafficEngine,
      empty = { type: 'FeatureCollection', features: [] };
    if (!C || !E || !Array.isArray(points) || points.length < 2) return empty;
    const r = { coordinates: points, cumulative: C.cumulative(points) },
      features = [];
    for (const f of observations || []) {
      const p = f?.properties || {},
        ratio = Number.isFinite(p.speedRatio)
          ? p.speedRatio
          : Number.isFinite(p.currentSpeed) && p.freeFlowSpeed > 0
            ? p.currentSpeed / p.freeFlowSpeed
            : null;
      const status = classify(p);
      if (!status) continue;
      // Public categorical observations need a valid matching record, never a new
      // traffic speed estimate: these values are used only for geometric clipping.
      features.push({
        ...f,
        properties: {
          ...p,
          status,
          confidence: Number.isFinite(p.confidence) ? p.confidence : 1,
          speedRatio: ratio === null ? (status === 'jam' ? 0.2 : 0.6) : Math.max(0, Math.min(1, ratio)),
        },
      });
    }
    const intervals = E.intervals(r, features, now).sort((a, b) => a.from - b.from || a.to - b.to),
      runs = [];
    for (const s of intervals) {
      const status = s.p.status,
        last = runs.at(-1);
      if (last && last.status === status && s.from <= last.to + 1) last.to = Math.max(last.to, s.to);
      else runs.push({ from: s.from, to: s.to, status });
    }
    const out = [];
    for (const s of runs) {
      const coords = [C.pointAt(r, s.from)];
      for (let i = 1; i < points.length - 1; i++)
        if (r.cumulative[i] > s.from && r.cumulative[i] < s.to) coords.push(points[i]);
      coords.push(C.pointAt(r, s.to));
      out.push({
        type: 'Feature',
        properties: { status: s.status },
        geometry: { type: 'LineString', coordinates: coords.map((p) => [p[1], p[0]]) },
      });
    }
    out.sort((a, b) => (a.properties.status === 'jam') - (b.properties.status === 'jam'));
    return { type: 'FeatureCollection', features: out };
  }
  root.HCRouteTraffic = { build, classify };
  if (typeof module !== 'undefined') module.exports = root.HCRouteTraffic;
})(typeof window !== 'undefined' ? window : globalThis);
