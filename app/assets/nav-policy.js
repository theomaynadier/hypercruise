/* Guidance presentation and speed feedback. No changes to routing or fuel estimates. */
(function (root) {
  'use strict';
  const ordinary = new Set([9, 10, 11, 14, 15, 16]),
    text = {
      8: 'Continue tout droit',
      9: 'Tourne légèrement à droite',
      10: 'Tourne à droite',
      11: 'Tourne franchement à droite',
      14: 'Tourne légèrement à gauche',
      15: 'Tourne à gauche',
      16: 'Tourne franchement à gauche',
    };
  function classify(angle) {
    if (!Number.isFinite(angle) || Math.abs(angle) > 180) return null;
    const a = Math.abs(angle);
    return a < 18
      ? 8
      : a < 45
        ? angle > 0
          ? 9
          : 14
        : a < 125
          ? angle > 0
            ? 10
            : 15
          : a < 165
            ? angle > 0
              ? 11
              : 16
            : angle > 0
              ? 12
              : 13;
  }
  function geometryAngle(route, step, index) {
    const C = root.HC,
      c = route.cumulative,
      d = c?.[step.begin],
      total = c?.at(-1);
    if (!Number.isFinite(d) || !total) return null;
    let before = Math.min(18, d),
      after = Math.min(18, total - d);
    for (let i = index - 1; i >= 0; i--) {
      const gap = d - c[route.steps[i].begin];
      if (gap > 1) {
        before = Math.min(before, gap * 0.45);
        break;
      }
    }
    for (let i = index + 1; i < route.steps.length; i++) {
      const gap = c[route.steps[i].begin] - d;
      if (gap > 1) {
        after = Math.min(after, gap * 0.45);
        break;
      }
    }
    if (before < 2 || after < 2) return null;
    const a = C.pointAt(route, d - before),
      b = C.pointAt(route, d),
      e = C.pointAt(route, d + after);
    if (C.distance(a, b) < 1 || C.distance(b, e) < 1) return null;
    return C.angleDelta(C.bearing(a, b), C.bearing(b, e));
  }
  function apply(route) {
    if (!route?.steps || route.guidancePolicy === 1) return route;
    route.steps = route.steps.map((step, index) => {
      const sourceType = step.sourceType ?? step.type;
      if (!ordinary.has(sourceType)) return step;
      const native = step.turnAngle,
        angle =
          Number.isFinite(native) && Math.abs(native) <= 180 ? native : geometryAngle(route, step, index),
        type = classify(angle);
      if (type === null) return step;
      let instruction = text[type] || (type === 12 || type === 13 ? 'Fais demi-tour' : step.instruction);
      const street = step.street_names?.[0];
      if (street && typeof street === 'string') instruction += ' sur ' + street;
      return {
        ...step,
        sourceType,
        sourceInstruction: step.sourceInstruction || step.instruction,
        type,
        instruction: instruction + '.',
        guidanceAngle: angle,
      };
    });
    route.guidancePolicy = 1;
    return route;
  }
  function path(step) {
    const type = Number(step?.type);
    let d = 'M12 21V3M6 9L12 3L18 9';
    if ([12, 13].includes(type)) d = 'M18 21V9C18 1 6 1 6 9V15M2 11L6 15L10 11';
    else if ([9, 14].includes(type))
      d = type === 9 ? 'M7 21V15Q7 12 10 9L18 3M11 3H18V10' : 'M17 21V15Q17 12 14 9L6 3M13 3H6V10';
    else if ([10, 15].includes(type))
      d = type === 10 ? 'M6 21V10Q6 6 10 6H21M15 1L21 6L15 11' : 'M18 21V10Q18 6 14 6H3M9 1L3 6L9 11';
    else if ([11, 16].includes(type))
      d = type === 11 ? 'M5 21V8Q5 3 9 6L20 16M20 9V16H13' : 'M19 21V8Q19 3 15 6L4 16M4 9V16H11';
    else if ([18, 20, 23].includes(type)) d = 'M7 21V4M7 14Q7 10 11 8L20 3M13 3H20V10';
    else if ([19, 21, 24].includes(type)) d = 'M17 21V4M17 14Q17 10 13 8L4 3M11 3H4V10';
    else if ([26, 27].includes(type)) d = 'M12 21V16A6 6 0 1 1 18 10H22M18 6L22 10L18 14';
    return d;
  }
  function roundabout(step) {
    if (![26, 27].includes(Number(step?.type))) return null;
    const n = Number(step.exit ?? /sortie\s+(\d+)/i.exec(step.instruction || '')?.[1]),
      count = Number.isInteger(n) && n > 0 && n < 100 ? String(n) : '',
      circle =
        step.type === 27
          ? 'M16 27V23M8 20A10 10 0 1 0 9 7M5 7H10V2'
          : 'M16 27V23M24 20A10 10 0 1 1 23 7M27 7H22V2';
    return (
      '<svg viewBox="0 0 32 32" role="img" aria-label="Rond-point' +
      (count ? ' · sortie ' + count : '') +
      '" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="' +
      circle +
      '"/>' +
      (count
        ? '<text x="16" y="17" dy=".3em" text-anchor="middle" fill="currentColor" stroke="none" font-family="inherit" font-size="' +
          (count.length > 1 ? '11' : '13') +
          '" font-weight="800">' +
          count +
          '</text>'
        : '') +
      '</svg>'
    );
  }
  function target(limit, route, comfortCap = Infinity, expressway = false) {
    if (!(limit > 0)) return null;
    if (route.isBaseline || route.mode === 'reference' || route.mode === 'fast') return limit;
    const eco =
        limit > 120 ? 110 : limit > 110 ? 105 : limit > 100 ? 100 : limit > 90 ? 95 : limit > 80 ? 85 : limit,
      normal = Math.min(130, limit, comfortCap),
      cappedEco = Math.min(eco, normal);
    if (route.plan?.extreme || route.mode === 'extreme')
      return route.extremiling?.drivingPolicy === 'adaptive-70' && expressway
        ? cappedEco
        : Math.min(70, cappedEco);
    return route.mode === 'compromise'
      ? Math.min(normal, Math.max(cappedEco, Math.floor((cappedEco + normal) / 10) * 5))
      : cappedEco;
  }
  function feedback(route, p, match, meta, now = Date.now()) {
    const neutral = {
      state: 'neutral',
      target: null,
      limit: null,
      label: '',
      description: 'Vitesse GPS · limitation ou position indisponible',
    };
    if (
      !route ||
      !p ||
      !match ||
      !meta ||
      !Number.isFinite(p.speed) ||
      p.speed < 0 ||
      !Number.isFinite(p.accuracy) ||
      p.accuracy > 25 ||
      !Number.isFinite(p.time) ||
      now - p.time > 6000 ||
      p.time > now + 2000 ||
      !Number.isFinite(match.progress) ||
      !Number.isFinite(match.meters) ||
      match.meters > Math.max(10, Math.min(25, p.accuracy * 1.5)) ||
      !(meta.value >= 5 && meta.value <= 150)
    )
      return neutral;
    const limit = meta.value,
      advice = target(
        limit,
        route,
        Number.isFinite(meta.comfortCap) ? meta.comfortCap : Infinity,
        !!route.roads?.segments?.find((s) => match.progress >= s.from && match.progress < s.to)?.expressway,
      ),
      state = p.speed > limit + 5 ? 'red' : p.speed > advice || p.speed > limit ? 'orange' : 'green',
      over = p.speed > limit,
      label = over
        ? 'Limite dépassée'
        : route.isBaseline || route.mode === 'fast' || route.mode === 'reference'
          ? ''
          : 'Conseil ' + advice;
    return {
      state,
      target: advice,
      limit,
      label,
      description:
        'Vitesse GPS : ' +
        Math.round(p.speed) +
        ' km/h · limite cartographiée ' +
        limit +
        ' · conseil ' +
        advice +
        ' · ' +
        (over ? 'au-dessus de la limite' : state === 'orange' ? 'au-dessus du conseil' : 'sous le conseil'),
    };
  }
  root.HCNavPolicy = { classify, geometryAngle, apply, path, roundabout, target, feedback };
  if (typeof module !== 'undefined') module.exports = root.HCNavPolicy;
})(typeof window === 'undefined' ? globalThis : window);
