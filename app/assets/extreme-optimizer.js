(function (root) {
  'use strict';
  const C = root.HC;
  function metrics(r, p) {
    const energy = C.consumption(r, p),
      cost = C.costBreakdown(r, p);
    return {
      liters: energy.liters,
      seconds: r.seconds,
      cost: cost.complete ? cost.totalEuros : null,
      complete: energy.complete && cost.complete,
    };
  }
  function compare(a, b, p) {
    const x = metrics(a, p),
      y = metrics(b, p);
    return (x.cost ?? Infinity) - (y.cost ?? Infinity) || x.seconds - y.seconds || x.liters - y.liters;
  }
  function axisPool(routes, p) {
    const axes = root.HCMainAxes || (typeof require === 'function' ? require('./main-axes.js') : null);
    return axes.filter(routes, p);
  }
  function cheapest(routes, p) {
    return (
      axisPool(routes, p)
        .filter((r) => C.allowed(r, p) && C.consumption(r, p).complete)
        .sort((a, b) => compare(a, b, p))[0] || null
    );
  }
  // Replay distinct corridors, including fuel and toll frontiers instead of only
  // the first three cost-ranked candidates. The number bounds computation only.
  function seeds(routes, eco, p, limit = 6) {
    const pool = axisPool(routes, p).filter(
      (r) => C.allowed(r, p) && !r.traffic?.closedAhead && metrics(r, p).complete,
    );
    const ordered = pool.slice().sort((a, b) => compare(a, b, p)),
      byFuel = pool.slice().sort((a, b) => metrics(a, p).liters - metrics(b, p).liters || compare(a, b, p)),
      byToll = pool
        .slice()
        .sort(
          (a, b) => C.costBreakdown(a, p).tollEuros - C.costBreakdown(b, p).tollEuros || compare(a, b, p),
        );
    const out = [],
      seen = new Set();
    for (const r of [eco, ordered[0], byFuel[0], byToll[0], ...ordered]) {
      if (!r || !pool.includes(r)) continue;
      const geometry = JSON.stringify(r.coordinates);
      if (seen.has(geometry)) continue;
      seen.add(geometry);
      out.push(r);
      if (out.length >= limit) break;
    }
    return out;
  }
  function choose(routes, eco, p) {
    routes = axisPool(routes, p);
    const base = metrics(eco, p);
    let route = eco;
    // Keep the real Eco result unless a fully evaluated alternative improves
    // cost AND fuel. A slower route with equal rounded cents is not a saving.
    const eligible = routes.filter((r) => {
      if (!C.allowed(r, p) || r.traffic?.closedAhead) return false;
      const q = metrics(r, p);
      if (!base.complete || !q.complete) return r === eco;
      return (
        q.cost <= base.cost + 1e-9 &&
        q.liters <= base.liters + 1e-9 &&
        (q.cost < base.cost - 0.005 || (q.seconds < base.seconds - 1 && q.cost <= base.cost + 1e-9))
      );
    });
    if (eligible.length) route = eligible.sort((a, b) => compare(a, b, p))[0];
    const chosen = metrics(route, p),
      fallback = route === eco;
    return {
      route,
      fallback,
      diagnostic: {
        fallback,
        comparisonComplete: base.complete && chosen.complete,
        eco: base,
        selected: chosen,
        extraSavingEuros: base.complete && chosen.complete ? Math.max(0, base.cost - chosen.cost) : null,
        extraSavingLiters: Math.max(0, base.liters - chosen.liters),
        drivingPolicy: route.mode === 'extreme' ? 'adaptive-70' : 'eco',
        reason: fallback
          ? 'Aucun gain supplémentaire vérifié : solution Éco conservée.'
          : 'Coût et carburant vérifiés face à la solution Éco.',
      },
    };
  }
  root.HCExtreme = { metrics, compare, cheapest, seeds, choose };
  if (typeof module !== 'undefined') module.exports = root.HCExtreme;
})(typeof window === 'undefined' ? globalThis : window);
