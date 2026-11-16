/* Local, partial traffic estimates. Current observations are not a future traffic forecast. */
(function (root) {
  'use strict';
  const C = root.HC,
    MAX_AGE = 900000,
    HORIZON = 3600;
  const clamp = (x, a, b) => Math.max(a, Math.min(b, x)),
    finite = Number.isFinite;
  function valid(f, now) {
    const p = f?.properties,
      c = f?.geometry?.coordinates;
    return (
      f?.geometry?.type === 'LineString' &&
      Array.isArray(c) &&
      c.length >= 2 &&
      c.length <= 2500 &&
      c.every(
        (q) =>
          Array.isArray(q) &&
          q.length >= 2 &&
          q.every(finite) &&
          Math.abs(q[0]) <= 180 &&
          Math.abs(q[1]) <= 85,
      ) &&
      finite(p?.observedAt) &&
      now - p.observedAt <= MAX_AGE &&
      p.observedAt <= now + 2000 &&
      finite(p.confidence) &&
      p.confidence >= 0.5 &&
      p.confidence <= 1 &&
      ((finite(p.currentSpeed) &&
        p.currentSpeed >= 0 &&
        p.currentSpeed <= 250 &&
        finite(p.freeFlowSpeed) &&
        p.freeFlowSpeed > 0 &&
        p.freeFlowSpeed <= 250) ||
        (finite(p.speedRatio) && p.speedRatio >= 0 && p.speedRatio <= 1))
    );
  }
  function persistence(seconds) {
    return seconds >= HORIZON ? 0 : Math.exp(-Math.max(0, seconds - 300) / 1000);
  }
  function baseTimeAt(r, progress) {
    const segs = r.roads?.segments || [],
      base = r.traffic?.baseSeconds ?? r.originalSeconds ?? r.seconds,
      total = r.cumulative.at(-1);
    let t = r._trafficTimeline;
    if (!t) {
      let sum = 0;
      t = segs.map((s) => {
        const out = { from: s.from, to: s.to, start: sum, seconds: s.baseSeconds || 0 };
        sum += out.seconds;
        return out;
      });
      t.sum = sum;
      r._trafficTimeline = t;
    }
    if (!t.sum) return base * clamp(progress / Math.max(1, total), 0, 1);
    let lo = 0,
      hi = t.length - 1;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (t[mid].to < progress) lo = mid + 1;
      else hi = mid;
    }
    const q = t[lo];
    return (
      ((q.start + q.seconds * clamp((progress - q.from) / Math.max(1, q.to - q.from), 0, 1)) * base) / t.sum
    );
  }
  function index(r) {
    if (r._trafficGrid) return r._trafficGrid;
    const size = 0.002,
      grid = new Map();
    for (let i = 0; i < r.coordinates.length - 1; i++) {
      const a = r.coordinates[i],
        b = r.coordinates[i + 1],
        y0 = Math.floor(Math.min(a[0], b[0]) / size),
        y1 = Math.floor(Math.max(a[0], b[0]) / size),
        x0 = Math.floor(Math.min(a[1], b[1]) / size),
        x1 = Math.floor(Math.max(a[1], b[1]) / size);
      if ((y1 - y0 + 1) * (x1 - x0 + 1) > 4000) continue;
      for (let y = y0; y <= y1; y++)
        for (let x = x0; x <= x1; x++) {
          const k = y + ':' + x;
          if (!grid.has(k)) grid.set(k, []);
          grid.get(k).push(i);
        }
    }
    return (r._trafficGrid = { size, grid });
  }
  function match(r, p) {
    const { size, grid } = index(r),
      y = Math.floor(p[0] / size),
      x = Math.floor(p[1] / size);
    let best = null;
    for (let dy = -1; dy <= 1; dy++)
      for (let dx = -1; dx <= 1; dx++)
        for (const i of grid.get(y + dy + ':' + (x + dx)) || []) {
          const q = C.project(p, r.coordinates[i], r.coordinates[i + 1]);
          if (q.meters <= 35 && (!best || q.meters < best.meters))
            best = { ...q, index: i, progress: r.cumulative[i] + C.distance(r.coordinates[i], q.pos) };
        }
    return best;
  }
  function intervals(r, features, now) {
    features = (features || []).filter((f) => valid(f, now));
    const key = features
      .map((f) => f._trafficId || (f._trafficId = JSON.stringify([f.geometry, f.properties])))
      .join('|');
    if (r._trafficIntervalKey === key) return r._trafficIntervals;
    const out = [];
    for (const f of features) {
      if (!valid(f, now)) continue;
      const line = f.geometry.coordinates,
        p = f.properties;
      let previous = null,
        budget = 600;
      for (let i = 1; i < line.length && budget > 0; i++) {
        const a = [line[i - 1][1], line[i - 1][0]],
          b = [line[i][1], line[i][0]],
          length = C.distance(a, b),
          n = Math.max(1, Math.ceil(length / 100));
        if (length > 10000) {
          previous = null;
          continue;
        }
        for (let j = 0; j <= n && budget-- > 0; j++) {
          const point = [a[0] + ((b[0] - a[0]) * j) / n, a[1] + ((b[1] - a[1]) * j) / n],
            q = match(r, point);
          if (previous && q && q.progress > previous.q.progress + 1) {
            const span = q.progress - previous.q.progress,
              ground = C.distance(previous.point, point),
              heading = C.bearing(r.coordinates[q.index], r.coordinates[q.index + 1]);
            if (
              span < 250 &&
              span <= ground * 1.35 + 10 &&
              Math.abs(C.angleDelta(C.bearing(previous.point, point), heading)) < 40
            )
              out.push({ from: previous.q.progress, to: q.progress, p });
          }
          previous = q ? { q, point } : null;
        }
      }
    }
    r._trafficIntervalKey = key;
    r._trafficIntervals = out;
    return out;
  }
  function estimate(r, features, p0, now = Date.now(), progress = 0) {
    const p = { ...C.defaults, ...p0 },
      baseSeconds = r.traffic?.baseSeconds ?? r.originalSeconds ?? r.seconds,
      total = r.cumulative.at(-1),
      remainingBase = Math.max(0, baseSeconds - baseTimeAt(r, progress)),
      raw = intervals(r, features, now).filter((s) => s.to > progress),
      cuts = new Set([progress, total]);
    for (const s of raw) {
      cuts.add(Math.max(progress, s.from));
      cuts.add(s.to);
    }
    for (const s of r.roads?.segments || [])
      if (s.to > progress) {
        cuts.add(Math.max(progress, s.from));
        cuts.add(Math.min(total, s.to));
      }
    const ordered = [...cuts].filter((x) => x >= progress && x <= total).sort((a, b) => a - b);
    let delaySeconds = 0,
      extraLiters = 0,
      observedMeters = 0,
      closures = 0,
      uncertainMeters = 0;
    const sections = [],
      closureSeen = new Set(),
      events = raw
        .flatMap((s) => [
          { at: s.from, add: s },
          { at: s.to, remove: s },
        ])
        .sort((a, b) => a.at - b.at),
      active = new Set();
    let eventIndex = 0;
    const eff = C.calibratedEfficiency(p),
      denom = eff * p.fuelEnergy;
    for (let i = 1; i < ordered.length; i++) {
      const from = ordered[i - 1],
        to = ordered[i],
        mid = (from + to) / 2;
      while (eventIndex < events.length && events[eventIndex].at <= mid) {
        const e = events[eventIndex++];
        if (e.add) active.add(e.add);
        else active.delete(e.remove);
      }
      const options = [...active];
      if (!options.length) continue;
      options.sort((a, b) => b.p.confidence - a.p.confidence || b.p.observedAt - a.p.observedAt);
      const o = options[0].p,
        base = Math.max(0.01, baseTimeAt(r, to) - baseTimeAt(r, from)),
        speed = ((to - from) / base) * 3.6,
        arrival = baseTimeAt(r, from) - baseTimeAt(r, progress) + delaySeconds,
        weight = o.confidence * persistence(Math.max(0, (now - o.observedAt) / 1000 + arrival));
      observedMeters += to - from;
      if (arrival > 900) uncertainMeters += to - from;
      const current = finite(o.currentSpeed) ? o.currentSpeed : speed * o.speedRatio,
        free = finite(o.freeFlowSpeed) ? o.freeFlowSpeed : speed,
        ratio = clamp(current / Math.max(1, free), 0, 1),
        target = Math.max(2, speed - Math.max(0, speed - current) * weight);
      let delay = Math.max(0, (to - from) / (target / 3.6) - base),
        closed = o.roadClosure && arrival < 1800 && o.confidence >= 0.7 && weight > 0.2;
      if (closed) {
        closures++;
        if (!closureSeen.has(o)) {
          delay += 900 * weight;
          closureSeen.add(o);
        }
      }
      const stopRate = ratio < 0.25 ? 1.5 : ratio < 0.5 ? 0.5 : ratio < 0.75 ? 0.15 : 0,
        stops = ((to - from) / 1000) * stopRate * weight,
        launch = (0.5 * p.mass * (Math.min(speed, 35) / 3.6) ** 2 * stops) / Math.max(1, denom),
        idle = (p.idleRate * delay) / 3600,
        fuel = idle + launch;
      delaySeconds += delay;
      extraLiters += fuel;
      if (delay > 0 || closed)
        sections.push({
          from,
          to,
          delaySeconds: delay,
          extraLiters: fuel,
          arrivalSeconds: arrival,
          confidence: o.confidence,
          closed,
        });
    }
    return {
      version: 1,
      baseSeconds,
      delaySeconds,
      extraLiters,
      remainingSeconds: remainingBase + delaySeconds,
      observedKm: observedMeters / 1000,
      coverage: clamp(observedMeters / Math.max(1, total - progress), 0, 1),
      uncertainKm: uncertainMeters / 1000,
      closedAhead: closures > 0,
      sections,
      updatedAt: now,
      partial: true,
      forecast: false,
      rangeSeconds: [Math.max(0, delaySeconds * 0.35), delaySeconds * 1.8],
      rangeLiters: [extraLiters * 0.35, extraLiters * 1.8],
    };
  }
  function apply(r, features, p, now = Date.now()) {
    r.traffic = estimate(r, features, p, now);
    r.seconds = r.traffic.baseSeconds + r.traffic.delaySeconds;
    return r;
  }
  function avoid(r) {
    const sections = r.traffic?.sections || [],
      groups = [];
    for (const s of sections) {
      const last = groups.at(-1);
      if (last && s.from - last.to < 150) {
        last.to = s.to;
        last.delaySeconds += s.delaySeconds;
        last.closed ||= s.closed;
      } else groups.push({ ...s });
    }
    return groups
      .filter(
        (s) =>
          (s.delaySeconds > 90 || s.closed) &&
          s.arrivalSeconds < 1800 &&
          s.from > 500 &&
          r.cumulative.at(-1) - s.to > 500,
      )
      .sort((a, b) => b.delaySeconds - a.delaySeconds)
      .slice(0, 2)
      .map((s) => {
        const p = C.pointAt(r, (s.from + s.to) / 2);
        return p[1] + ',' + p[0] + ',120';
      });
  }
  function sample(routes, progress = 0, max = 12) {
    const out = [];
    for (const minute of [2, 7, 15, 25, 40, 1])
      for (const r of routes) {
        const begin = routes.length === 1 ? progress : 0,
          at = baseTimeAt(r, begin) + minute * 60;
        if (at > baseTimeAt(r, r.cumulative.at(-1))) continue;
        let lo = begin,
          hi = r.cumulative.at(-1);
        for (let i = 0; i < 18; i++) {
          const mid = (lo + hi) / 2;
          if (baseTimeAt(r, mid) < at) lo = mid;
          else hi = mid;
        }
        const p = C.pointAt(r, (lo + hi) / 2);
        if (out.every((q) => C.distance([q.lat, q.lon], p) > 200)) out.push({ lat: p[0], lon: p[1] });
        if (out.length >= max) return out;
      }
    return out;
  }
  function create({ request, map, now = Date.now, enabled = () => true }) {
    let observations = [],
      status = 'unavailable',
      busy = null;
    function snapshot() {
      return observations.filter((f) => valid(f, now()));
    }
    function onMap() {
      const data = map?.getTrafficObservations?.() || [];
      return [...snapshot(), ...data.filter((f) => valid(f, now()))];
    }
    async function refresh(routes, progress = 0, max = 12) {
      if (!enabled()) {
        observations = [];
        status = 'disabled';
        return [];
      }
      if (busy) return busy;
      const points = sample(routes, progress, max);
      busy = (async () => {
        try {
          if (points.length) {
            const result = await request('trafficRoute', { points });
            const unique = new Map();
            for (const f of [...snapshot(), ...(result.features || []).filter((f) => valid(f, now()))]) {
              const c = f.geometry.coordinates,
                k = JSON.stringify([c[0], c.at(-1), c.length]);
              const old = unique.get(k);
              if (!old || f.properties.observedAt >= old.properties.observedAt) unique.set(k, f);
            }
            observations = [...unique.values()].slice(-96);
            status = result.status || 'unavailable';
          }
        } catch (_) {
          status = 'unavailable';
        } finally {
          busy = null;
        }
        return onMap();
      })();
      return busy;
    }
    return {
      refresh,
      snapshot: onMap,
      apply: (r, p, at = now()) => apply(r, enabled() ? onMap() : [], p, at),
      estimate: (r, p, progress = 0) => estimate(r, enabled() ? onMap() : [], p, now(), progress),
      avoid,
      enabled,
      getStatus: () => status,
    };
  }
  root.HCTrafficEngine = {
    create,
    estimate,
    apply,
    avoid,
    sample,
    intervals,
    persistence,
    baseTimeAt,
    valid,
    MAX_AGE,
  };
  if (typeof module !== 'undefined') module.exports = root.HCTrafficEngine;
})(typeof window !== 'undefined' ? window : globalThis);
