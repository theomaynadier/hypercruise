/* Filled maneuver ribbons, projected on the real route. Display only.
 * 0.8.85 (Théo : flèches « dégueulasses », une flèche qui poursuit le conducteur) : comme les GPS
 * courants, une seule flèche, celle du prochain virage (quand il est à l’écran), qui épouse le virage ; corps et pointe
 * plus épais ; plus de flèche de secours devant le véhicule en ligne droite. */
(function (root) {
  'use strict';
  // Pointe 16 px de long, 24 de large ; corps 11 px (≈ 60 % du tracé de guidage).
  const HEAD = 16,
    HALF = 12,
    BODY = 11,
    AHEAD = Infinity;
  const TURN = new Set([9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20, 21, 23, 24, 26, 27]),
    clamp = (x, a, b) => Math.max(a, Math.min(b, x));
  const len = (a, b) => Math.hypot(a.x - b.x, a.y - b.y),
    finite = (p) => Number.isFinite(p?.x) && Number.isFinite(p?.y),
    fmt = (p) => p.x.toFixed(2) + ',' + p.y.toFixed(2),
    mix = (a, b, t) => ({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
  function roundaboutExit(r, d) {
    const C = root.HC,
      total = r.cumulative.at(-1);
    let previous = null,
      curved = false,
      steady = 0;
    for (let s = d + 3; s < Math.min(total - 3, d + 500); s += 3) {
      const a = C.pointAt(r, Math.max(0, s - 3)),
        b = C.pointAt(r, s + 3),
        h = C.bearing(a, b);
      if (previous !== null) {
        const change = Math.abs(C.angleDelta(previous, h));
        if (change > 1.8) curved = true;
        steady = curved && change < 1 ? steady + 3 : 0;
        if (steady >= 18 && s - d > 24) return s;
      }
      previous = h;
    }
    return Math.min(total, d + 45);
  }
  function prepare(route) {
    if (!route?.coordinates || route.coordinates.length < 2) return null;
    const r = {
        coordinates: route.coordinates,
        cumulative: route.cumulative || root.HC.cumulative(route.coordinates),
      },
      total = r.cumulative.at(-1),
      turns = [],
      seen = new Set();
    for (const step of route.steps || []) {
      const d = r.cumulative[step.begin];
      if (TURN.has(step.type) && Number.isFinite(d) && d > 0 && d < total && !seen.has(d)) {
        const circle = step.type === 26 || step.type === 27;
        turns.push({ at: d, end: circle ? roundaboutExit(r, d) : d, circle });
        seen.add(d);
      }
    }
    turns.sort((a, b) => a.at - b.at);
    return { route: r, total, turns };
  }
  function at(points, c, d) {
    d = clamp(d, 0, c.at(-1));
    let i = 1;
    while (i < c.length - 1 && c[i] < d) i++;
    return mix(points[i - 1], points[i], (d - c[i - 1]) / (c[i] - c[i - 1] || 1));
  }
  function cumulative(points) {
    const c = [0];
    for (let i = 1; i < points.length; i++) c.push(c.at(-1) + len(points[i - 1], points[i]));
    return c;
  }
  function smooth(points) {
    const p = [];
    for (const q of points) if (!p.length || len(p.at(-1), q) > 0.25) p.push(q);
    for (let i = 1; i < p.length - 1; ) {
      const a = p[i - 1],
        b = p[i],
        c = p[i + 1],
        n = len(a, c),
        off = n ? Math.abs((c.x - a.x) * (a.y - b.y) - (a.x - b.x) * (c.y - a.y)) / n : 0;
      if (off < 0.2) p.splice(i, 1);
      else i++;
    }
    if (p.length < 2 && points.length > 1 && len(points[0], points.at(-1)) > 0.000001) p.push(points.at(-1));
    if (p.length < 2) return p;
    const out = [p[0]];
    for (let i = 1; i < p.length - 1; i++) {
      const a = p[i - 1],
        b = p[i],
        c = p[i + 1],
        radius = Math.min(6, len(a, b) * 0.4, len(b, c) * 0.4),
        u = mix(b, a, radius / len(a, b)),
        v = mix(b, c, radius / len(b, c));
      out.push(u);
      for (let j = 1; j <= 5; j++) {
        const t = j / 5;
        out.push({
          x: (1 - t) ** 2 * u.x + 2 * (1 - t) * t * b.x + t * t * v.x,
          y: (1 - t) ** 2 * u.y + 2 * (1 - t) * t * b.y + t * t * v.y,
        });
      }
    }
    out.push(p.at(-1));
    return out;
  }
  function ribbon(points, compact = false) {
    if (points.length < 2) return null;
    const c = cumulative(points),
      total = c.at(-1),
      tip = points.at(-1),
      back = at(points, c, Math.max(0, total - 5)),
      n = len(back, tip);
    if (n < 0.001) return null;
    const t = { x: (tip.x - back.x) / n, y: (tip.y - back.y) / n },
      normal = { x: -t.y, y: t.x },
      head = HEAD,
      half = HALF,
      neck = { x: tip.x - t.x * head, y: tip.y - t.y * head },
      wingA = { x: neck.x + normal.x * half, y: neck.y + normal.y * half },
      wingB = { x: neck.x - normal.x * half, y: neck.y - normal.y * half };
    if (compact || total < 40) {
      const notch = { x: neck.x + t.x * 3, y: neck.y + t.y * 3 };
      return {
        path: 'M' + fmt(wingA) + 'L' + fmt(tip) + 'L' + fmt(wingB) + 'L' + fmt(notch) + 'Z',
        tip,
        shaft: false,
      };
    }
    const stop = total - head,
      shaft = [points[0]];
    for (let i = 1; i < points.length - 1; i++) if (c[i] < stop) shaft.push(points[i]);
    shaft.push(at(points, c, stop));
    const left = [],
      right = [],
      radius = BODY / 2;
    for (let i = 0; i < shaft.length; i++) {
      const a = shaft[Math.max(0, i - 1)],
        b = shaft[Math.min(shaft.length - 1, i + 1)],
        size = len(a, b);
      if (size < 0.001) continue;
      const dx = (b.x - a.x) / size,
        dy = (b.y - a.y) / size;
      left.push({ x: shaft[i].x - dy * radius, y: shaft[i].y + dx * radius });
      right.push({ x: shaft[i].x + dy * radius, y: shaft[i].y - dx * radius });
    }
    if (left.length < 2) return null;
    return {
      path:
        'M' +
        left.map(fmt).join('L') +
        'L' +
        fmt(wingA) +
        'L' +
        fmt(tip) +
        'L' +
        fmt(wingB) +
        'L' +
        right.reverse().map(fmt).join('L') +
        'A' +
        radius +
        ',' +
        radius +
        ' 0 0 0 ' +
        fmt(left[0]) +
        'Z',
      tip,
      shaft: true,
    };
  }
  function arrow(prepared, progress, turn, project, width, height) {
    const C = root.HC,
      r = prepared.route,
      d = turn.end,
      ll = C.pointAt(r, d),
      anchor = project([ll[1], ll[0]]);
    if (
      !finite(anchor) ||
      anchor.x < -100 ||
      anchor.y < -100 ||
      anchor.x > width + 100 ||
      anchor.y > height + 100
    )
      return null;
    const from = Math.max(progress, turn.at - (turn.circle ? 65 : 140)),
      to = Math.min(prepared.total, d + 100);
    if (to - from < 0.5) return null;
    const count = Math.min(192, Math.max(8, Math.ceil((to - from) / 3))),
      points = [];
    for (let i = 0; i <= count; i++) {
      const p = C.pointAt(r, from + ((to - from) * i) / count),
        q = project([p[1], p[0]]);
      if (!finite(q)) return null;
      points.push({ x: q.x, y: q.y });
    }
    const c = cumulative(points),
      distance = (s) => {
        const t = clamp((s - from) / (to - from), 0, 1) * count,
          i = Math.min(count - 1, Math.floor(t));
        return c[i] + (c[i + 1] - c[i]) * (t - i);
      },
      center = distance(d),
      end = Math.min(c.at(-1), center + (turn.circle ? 18 : 40)),
      start = Math.max(0, center - (turn.circle ? 86 : 56)),
      part = [at(points, c, start)];
    for (let i = 1; i < points.length - 1; i++) if (c[i] > start && c[i] < end) part.push(points[i]);
    part.push(at(points, c, end));
    const shape = ribbon(smooth(part), turn.circle && center - distance(turn.at) < 22);
    if (!shape) return null;
    const p = shape.tip;
    if (p.x < 14 || p.y < 14 || p.x > width - 14 || p.y > height - 14) return null;
    return { ...shape, headPixels: HEAD, bodyPixels: BODY, at: turn.at, end: d, circle: turn.circle };
  }
  function build(prepared, progress, project, width, height) {
    if (
      !prepared ||
      !Number.isFinite(progress) ||
      progress >= prepared.total - 1 ||
      width < 28 ||
      height < 28
    )
      return [];
    let first = 0;
    while (first < prepared.turns.length && prepared.turns[first].end <= progress + 2) first++;
    // Le prochain virage seulement, s'il est proche ; sinon rien (pas de flèche en ligne droite).
    const next = prepared.turns[first];
    if (!next || next.at - progress > AHEAD) return [];
    const item = arrow(prepared, progress, next, project, width, height);
    return item ? [item] : [];
  }
  function create(map) {
    const doc = map.getContainer().ownerDocument || root.document,
      svg = doc.createElementNS('http://www.w3.org/2000/svg', 'svg');
    svg.setAttribute('class', 'hc-nav-arrows');
    svg.setAttribute('aria-hidden', 'true');
    svg.style.cssText =
      'position:absolute;inset:0;width:100%;height:100%;pointer-events:none;overflow:hidden;z-index:1;' +
      'filter:drop-shadow(0 1.5px 2px rgba(11,31,92,.35))';
    map.getContainer().appendChild(svg);
    let prepared = null,
      route = null,
      progress = 0,
      lastKey = '',
      lastMarkup = '';
    const render = () => {
      if (!prepared) return;
      const box = map.getContainer(),
        center = map.getCenter(),
        key = [
          map.getZoom(),
          map.getPitch(),
          map.getBearing(),
          center.lng,
          center.lat,
          box.clientWidth,
          box.clientHeight,
          progress,
        ].join(':');
      if (key === lastKey) return;
      lastKey = key;
      const cues = build(prepared, progress, (p) => map.project(p), box.clientWidth, box.clientHeight),
        markup = cues
          .map(
            (a) =>
              '<g class="hc-nav-arrow"><path class="hc-nav-arrow-head hc-nav-arrow-ribbon" d="' +
              a.path +
              '" fill="#fff" stroke="#0b1f5c" stroke-width="1.6" stroke-linejoin="round"/></g>',
          )
          .join('');
      if (markup !== lastMarkup) {
        svg.innerHTML = markup;
        lastMarkup = markup;
      }
      svg.setAttribute('viewBox', '0 0 ' + box.clientWidth + ' ' + box.clientHeight);
    };
    map.on('render', render);
    return {
      set(next, value = 0) {
        if (next !== route) {
          route = next;
          prepared = prepare(next);
        }
        progress = Number.isFinite(value) ? Math.max(0, value) : 0;
        lastKey = '';
        svg.style.display = prepared ? '' : 'none';
        if (!prepared) {
          svg.innerHTML = '';
          lastMarkup = '';
        } else render();
      },
      destroy() {
        map.off('render', render);
        svg.remove();
      },
      element: svg,
    };
  }
  root.HCNavArrows = { prepare, build, create };
  if (typeof module !== 'undefined') module.exports = root.HCNavArrows;
})(typeof window === 'undefined' ? globalThis : window);
