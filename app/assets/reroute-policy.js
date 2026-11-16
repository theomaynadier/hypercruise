(function (root) {
  'use strict';
  const C = root.HC;
  function intent(route) {
    if (route?.isBaseline) return 'fast';
    if (route?.extremiling || route?.plan?.extreme || route?.mode === 'extreme') return 'extreme';
    if (route?.selectionRole === 'compromise' || route?.mode === 'compromise') return 'compromise';
    return 'eco';
  }
  function strategy(value) {
    const choice = ['compromise_choice', 'compromise_navigation_choice'].includes(value?.kind),
      timeWeight = choice && [4, 8, 12].includes(value.timeWeight) ? value.timeWeight : 8;
    return {
      kind: choice ? 'compromise_navigation_choice' : 'compromise_navigation',
      timeWeight,
      tollDisutility:
        Number.isFinite(value?.tollDisutility) &&
        (value.tollDisutility > 0 || (choice && value.tollDisutility === 0)) &&
        value.tollDisutility <= 0.16
          ? value.tollDisutility
          : 0.03,
      nogo: '',
      ...(choice
        ? {
            targetTollRatio: [0.25, 0.5, 0.75].includes(value.targetTollRatio) ? value.targetTollRatio : null,
          }
        : {}),
    };
  }
  function corridor(context, from, to) {
    const r = context?.route,
      total = r?.cumulative?.at(-1),
      progress = Number(context?.progress);
    if (
      !r?.coordinates?.length ||
      !Number.isFinite(total) ||
      total < 2500 ||
      !Number.isFinite(progress) ||
      progress < 0 ||
      progress >= total - 2500 ||
      C.distance(r.coordinates.at(-1), [to.lat, to.lon]) > 100
    )
      return null;
    const a = [from.lat, from.lon];
    let nearest = null;
    // Find the nearest forward edge, so a stale last on-route progress cannot
    // send the driver back to an exit already passed. Bounded sampling on long trips.
    const first = Math.max(0, progress - 100),
      step = Math.max(250, (total - first) / 1500);
    for (let d = first; d < total - 1000; d += step) {
      const q = C.pointAt(r, d),
        meters = C.distance(a, q);
      if (!nearest || meters < nearest.meters) nearest = { d, meters };
    }
    if (!nearest || nearest.meters > 3000) return null;
    const begin = Math.max(progress, nearest.d) + Math.max(1500, nearest.meters * 1.5),
      span = total - begin;
    if (span < 1200) return null;
    const spacing = Math.max(25000, span / 10),
      distances = [];
    for (let d = begin; d < total - 1000 && distances.length < 11; d += spacing) distances.push(d);
    const anchors = distances.map((d) => C.pointAt(r, d));
    return {
      points: [[from.lon, from.lat], ...anchors.map((p) => [p[1], p[0]]), [to.lon, to.lat]]
        .map((p) => p.join(','))
        .join('|'),
      anchors,
      distances,
      nearestMeters: nearest.meters,
    };
  }
  function score(route, p, weight = 8) {
    const cost = C.costBreakdown(route, p);
    return cost.complete ? cost.totalEuros + (weight * p.price * route.seconds) / 3600 : Infinity;
  }
  function localShare(route) {
    const segments = route?.roads?.segments || [];
    return (
      segments.reduce(
        (n, s) =>
          n + (/^(residential|living_street|service|unclassified)$/.test(s.roadClass) || s.narrow ? s.km : 0),
        0,
      ) / Math.max(0.001, route.km)
    );
  }
  function betterTraffic(candidate, current, p) {
    const weight = strategy(current.routingStrategy).timeWeight;
    return (
      Number.isFinite(score(candidate, p, weight)) &&
      score(candidate, p, weight) < score(current, p, weight) - 0.05 &&
      localShare(candidate) <= Math.max(0.1, localShare(current) + 0.05)
    );
  }
  root.HCReroutePolicy = { intent, strategy, corridor, score, localShare, betterTraffic };
  if (typeof module !== 'undefined') module.exports = root.HCReroutePolicy;
})(typeof window === 'undefined' ? globalThis : window);
