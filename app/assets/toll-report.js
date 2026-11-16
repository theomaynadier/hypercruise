(function (root) {
  'use strict';
  function sections(route) {
    const out = [];
    for (const s of route.roads?.segments || []) {
      if (s.roadClass !== 'motorway' && s.roadClass !== 'trunk') continue;
      const prev = out.at(-1),
        paid = !!s.toll,
        road = s.roadRef || '';
      if (prev && prev.paid === paid && prev.road === road && Math.abs(prev.to - s.from) < 50) {
        prev.to = s.to;
        prev.km += s.km;
      } else out.push({ from: s.from, to: s.to, km: s.km, paid, road, roadClass: s.roadClass });
    }
    return out;
  }
  function summary(route) {
    const spans = sections(route);
    return {
      sections: spans,
      freeFastKm: spans.filter((s) => !s.paid).reduce((a, b) => a + b.km, 0),
      freeMotorwayKm: spans
        .filter((s) => s.roadClass === 'motorway' && !s.paid)
        .reduce((a, b) => a + b.km, 0),
      paidFastKm: spans.filter((s) => s.paid).reduce((a, b) => a + b.km, 0),
    };
  }
  root.HCTollReport = { sections, summary };
  if (typeof module !== 'undefined') module.exports = root.HCTollReport;
})(typeof window === 'undefined' ? globalThis : window);
