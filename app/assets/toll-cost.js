(function (root) {
  'use strict';
  const RULES = root.HCTollRules || (typeof require === 'function' ? require('./toll-rules.js') : null);
  const DATA = root.HCTollData || (typeof require === 'function' ? require('./toll-data.js') : null);
  function projection(p, a, b) {
    const x = 111320 * Math.cos((p[0] * Math.PI) / 180),
      y = 111320,
      ax = (a[1] - p[1]) * x,
      ay = (a[0] - p[0]) * y,
      bx = (b[1] - p[1]) * x,
      by = (b[0] - p[0]) * y,
      dx = bx - ax,
      dy = by - ay,
      t = Math.max(0, Math.min(1, -(ax * dx + ay * dy) / (dx * dx + dy * dy || 1)));
    return { meters: Math.hypot(ax + t * dx, ay + t * dy), t };
  }
  function computeQuote(route, { asOf = new Date().toISOString().slice(0, 10), vehicleClass = 1 } = {}) {
    const unknown = (reason) => ({
      status: 'unknown',
      complete: false,
      euros: null,
      reason,
      version: DATA.version,
      vehicleClass,
      source: DATA.priceSource,
    });
    if (vehicleClass !== 1) return unknown('Classe de véhicule non couverte');
    if (asOf < DATA.validFrom || asOf >= DATA.validUntil) return unknown('Tarifs à actualiser');
    const points = route.coordinates,
      cum = route.cumulative,
      segs = route.roads?.segments;
    if (
      !Array.isArray(points) ||
      points.length < 2 ||
      !Array.isArray(cum) ||
      !Array.isArray(segs) ||
      route.roads.status !== 'ready'
    )
      return unknown('Tracé routier incomplet');
    // Match the government's physical plaza locations to the actual driven road.
    // Opposite lanes are one logical station, never two successive charges.
    const box = [Infinity, -Infinity, Infinity, -Infinity];
    for (const p of points) {
      box[0] = Math.min(box[0], p[0]);
      box[1] = Math.max(box[1], p[0]);
      box[2] = Math.min(box[2], p[1]);
      box[3] = Math.max(box[3], p[1]);
    }
    const hits = [];
    for (const s of DATA.stations) {
      if (
        s.lat < box[0] - 0.0005 ||
        s.lat > box[1] + 0.0005 ||
        s.lon < box[2] - 0.0007 ||
        s.lon > box[3] + 0.0007
      )
        continue;
      let best = null;
      for (let i = 1; i < points.length; i++) {
        const a = points[i - 1],
          b = points[i];
        if (
          s.lat < Math.min(a[0], b[0]) - 0.0005 ||
          s.lat > Math.max(a[0], b[0]) + 0.0005 ||
          s.lon < Math.min(a[1], b[1]) - 0.0007 ||
          s.lon > Math.max(a[1], b[1]) + 0.0007
        )
          continue;
        if (Number.isFinite(s.heading)) {
          const heading =
            ((Math.atan2((b[1] - a[1]) * Math.cos((a[0] * Math.PI) / 180), b[0] - a[0]) * 180) / Math.PI +
              360) %
            360;
          if (Math.abs(((heading - s.heading + 540) % 360) - 180) > 80) continue;
        }
        const q = projection([s.lat, s.lon], a, b);
        if (q.meters > 40 || (best && q.meters >= best.meters)) continue;
        const distance = cum[i - 1] + (cum[i] - cum[i - 1]) * q.t;
        const seg = segs.find((x) => distance >= x.from - 8 && distance <= x.to + 8);
        if (
          !(
            ((!route.tollEvents?.length || s.detectWithoutNode) && q.meters <= 15) ||
            (s.osmNode && q.meters <= 3 && seg?.toll && /^motorway|^trunk/.test(seg.roadClass))
          ) &&
          !route.tollEvents?.some((e) => Math.abs(e.distance - distance) < (s.barrier ? 800 : 400))
        )
          continue;
        if (
          !seg ||
          (!seg.toll &&
            !/^motorway|^trunk/.test(seg.roadClass) &&
            !route.tollEvents?.some((e) => Math.abs(e.distance - distance) < 60))
        )
          continue;
        best = { ...s, distance, meters: q.meters };
      }
      if (best) {
        const near = (route.tollEvents || [])
          .filter((e) => Math.abs(e.distance - best.distance) < (s.barrier ? 800 : 400))
          .sort((a, b) => Math.abs(a.distance - best.distance) - Math.abs(b.distance - best.distance))[0];
        if (near) {
          best.distance = near.distance;
          best.meters = projection(near.point, [s.lat, s.lon], [s.lat, s.lon]).meters;
        }
        hits.push(best);
      }
    }
    // Some published ramp points are displaced from the mapped booth itself.
    // Recover only an unambiguous nearby logical plaza, never a remote station.
    for (const e of route.tollEvents || []) {
      if (hits.some((h) => Math.abs(h.distance - e.distance) < 110)) continue;
      const grouped = new Map();
      for (const st of DATA.stations) {
        const d = projection(e.point, [st.lat, st.lon], [st.lat, st.lon]).meters;
        if (d > 550) continue;
        if (Number.isFinite(st.heading)) {
          let i = 1;
          while (i < cum.length - 1 && cum[i] < e.distance) i++;
          const a = points[i - 1],
            b = points[i],
            heading =
              ((Math.atan2((b[1] - a[1]) * Math.cos((a[0] * Math.PI) / 180), b[0] - a[0]) * 180) / Math.PI +
                360) %
              360;
          if (Math.abs(((heading - st.heading + 540) % 360) - 180) > 80) continue;
        }
        const old = grouped.get(st.key);
        if (!old || d < old.meters)
          grouped.set(st.key, {
            ...st,
            meters: d,
            distance: e.distance,
            positionMatch: 'nearby-published-plaza',
          });
      }
      const near = [...grouped.values()].sort((a, b) => a.meters - b.meters);
      if (near[0] && (!near[1] || near[1].meters > near[0].meters + 150)) hits.push(near[0]);
    }
    // One native crossing is one plaza: a nearby ramp must not add a second charge.
    const resolved = [];
    if (route.tollEvents?.length) {
      for (const e of route.tollEvents) {
        const group = hits.filter((h) => Math.abs(h.distance - e.distance) < 110),
          logical = new Map();
        for (const h of group) {
          const old = logical.get(h.key);
          if (!old || h.meters < old.meters) logical.set(h.key, h);
        }
        const choices = [...logical.values()].sort((a, b) => a.meters - b.meters);
        if (choices.length > 1 && choices[1].meters - choices[0].meters < 8)
          return { ...unknown('Gare de péage ambiguë entre chaussée et bretelle'), events: choices };
        if (choices[0]) resolved.push(choices[0]);
      }
      const projected = hits.filter(
        (h) => !route.tollEvents.some((e) => Math.abs(h.distance - e.distance) < 110),
      );
      hits.splice(0, hits.length, ...resolved, ...projected);
    }
    hits.sort((a, b) => a.distance - b.distance);
    const events = [];
    for (const h of hits) {
      const prev = events.at(-1);
      if (prev && prev.key === h.key && h.distance - prev.distance < (h.dedupeMeters || 250)) {
        if (h.meters < prev.meters) events[events.length - 1] = h;
      } else events.push(h);
    }
    // A mapped booth not recognized by a tariff station is never assumed free.
    for (const e of route.tollEvents || [])
      if (!events.some((h) => Math.abs(h.distance - e.distance) < 110))
        return { ...unknown('Gare de péage non identifiée'), events };
    // Consecutive operators may share one ticket: there is no physical booth at
    // their concession boundary. Split at a proven A65 passage, then use each
    // operator's published boundary tariff. Never search a cheapest path in the
    // price matrix: that would invent exits the driver did not actually take.
    for (const t of DATA.tariffTransitions || []) {
      const passages = [];
      for (const point of t.witnesses) {
        const near = [];
        for (let i = 1; i < points.length; i++) {
          const a = points[i - 1],
            b = points[i];
          if (Math.abs(a[0] - point[0]) > 0.03 && Math.abs(b[0] - point[0]) > 0.03) continue;
          const q = projection(point, a, b);
          if (q.meters > t.radius) continue;
          const d = cum[i - 1] + (cum[i] - cum[i - 1]) * q.t,
            dy = (b[0] - a[0]) * 111320,
            dx = (b[1] - a[1]) * 111320 * Math.cos((point[0] * Math.PI) / 180);
          if (
            Math.abs(dy) < Math.abs(dx) * 1.5 ||
            !segs.some((s) => s.roadClass === 'motorway' && s.toll && d >= s.from - 35 && d <= s.to + 35)
          )
            continue;
          near.push({ distance: d, meters: q.meters, north: dy > 0 });
        }
        near.sort((a, b) => a.distance - b.distance);
        const groups = [];
        for (const n of near) {
          let g = groups.at(-1);
          if (!g || n.distance - g.at(-1).distance > 250) {
            g = [];
            groups.push(g);
          }
          g.push(n);
        }
        if (groups.length > 1)
          return { ...unknown('Interconnexion tarifaire traversée plusieurs fois'), events };
        passages.push(groups[0]?.reduce((a, b) => (a.meters < b.meters ? a : b)));
      }
      if (passages.some((p) => !p)) continue;
      const [a, b] = passages,
        span = Math.abs(b.distance - a.distance);
      if (a.north !== b.north || span < 700 || span > 2200 || b.distance > a.distance !== a.north) continue;
      const distance = (a.distance + b.distance) / 2,
        keys = a.north ? t.northKeys : [...t.northKeys].reverse(),
        labels = a.north ? t.labels : [...t.labels].reverse();
      for (let i = 0; i < 2; i++)
        events.push({
          key: keys[i],
          label: labels[i],
          distance,
          kind: 'closed',
          virtual: true,
          transition: t.id,
          sequence: i,
          meters: 0,
        });
    }
    events.sort((a, b) => a.distance - b.distance || (a.sequence || 0) - (b.sequence || 0));
    const billing = RULES.evaluate(events, route, { ...arguments[1] }, DATA),
      { charges, covered } = billing;
    if (billing.error) return { ...unknown(billing.error), events, charges };
    // toll=yes stretches must be covered by the charged closed system or an open gate.
    // An open-system road can extend beyond its booth. It is bounded by the same
    // contiguous marked toll section; a booth does not price an unrelated motorway.
    function openScope(c, a, b) {
      const facilities = {
        'TUNNEL|MAURICE-LEMAIRE': [48.23, 48.31, 7.08, 7.22, 11000],
        'TUNNEL|MONTBLANC': [45.78, 45.92, 6.84, 7.03, 16000],
        'TUNNEL|FREJUS': [45.06, 45.21, 6.65, 6.76, 16000],
        'TUNNEL|PUYMORENS': [42.53, 42.62, 1.79, 1.84, 8000],
      };
      if (facilities[c.key]) {
        const [south, north, west, east, span] = facilities[c.key];
        if (a < c.from - span || b > c.from + span) return false;
        for (const d of [a, (a + b) / 2, b]) {
          let i = 1;
          while (i < cum.length - 1 && cum[i] < d) i++;
          const t = Math.max(0, Math.min(1, (d - cum[i - 1]) / (cum[i] - cum[i - 1] || 1))),
            lat = points[i - 1][0] + t * (points[i][0] - points[i - 1][0]),
            lon = points[i - 1][1] + t * (points[i][1] - points[i - 1][1]);
          if (lat < south || lat > north || lon < west || lon > east) return false;
        }
        return true;
      }
      if (c.key !== 'A68|TOULOUSE EST' || a < c.from - 25000 || b > c.from + 25000) return false;
      // ASF Toulouse Est prices the A68/A680 open system, including its separated
      // toll=yes stretches; gaps in cartographic tagging do not create a new toll.
      for (const d of [a, (a + b) / 2, b]) {
        let i = 1;
        while (i < cum.length - 1 && cum[i] < d) i++;
        const f = Math.max(0, Math.min(1, (d - cum[i - 1]) / (cum[i] - cum[i - 1] || 1))),
          lat = points[i - 1][0] + f * (points[i][0] - points[i - 1][0]),
          lon = points[i - 1][1] + f * (points[i][1] - points[i - 1][1]);
        if (lat < 43.62 || lat > 43.72 || lon < 1.47 || lon > 1.68) return false;
      }
      return true;
    }
    const paid = segs.filter((s) => s.toll),
      runs = [];
    for (const s of paid) {
      const prev = runs.at(-1);
      if (prev && s.from - prev[1] < 250) prev[1] = s.to;
      else runs.push([s.from, s.to]);
    }
    for (const [a, b] of runs) {
      if (covered.some((q) => a >= q[0] - 150 && b <= q[1] + 150)) continue;
      const opens = charges.filter((c) => c.kind === 'open' && c.from >= a - 250 && c.from <= b + 250);
      const closed = charges.filter((c) => c.kind === 'closed' && c.from <= b && c.to >= a);
      if (!opens.length && !closed.length && !charges.some((c) => c.kind === 'open' && openScope(c, a, b)))
        return { ...unknown('Portion payante sans tarif identifiable'), events, charges };
    }
    const cents = charges.reduce((n, c) => n + c.cents, 0);
    return {
      status: cents ? 'priced' : 'no-mapped-toll',
      complete: true,
      euros: cents / 100,
      cents,
      charges,
      events,
      source: DATA.priceSource,
      locationSource: DATA.locationSource,
      checkedAt: DATA.checkedAt,
      version: DATA.version,
      vehicleClass,
      timeDependent: charges.some((c) => c.timeDependent),
      estimate: true,
    };
  }
  function quote(route, options = {}) {
    const key =
        DATA.version +
        '|' +
        (options.asOf || new Date().toISOString().slice(0, 10)) +
        '|' +
        (options.vehicleClass || 1) +
        '|' +
        Math.floor((options.departureTime ?? Date.now()) / 60000) +
        '|' +
        route.seconds,
      c = route._tollCache;
    if (
      c &&
      c.key === key &&
      c.coordinates === route.coordinates &&
      c.roads === route.roads &&
      c.events === route.tollEvents
    )
      return c.value;
    const value = computeQuote(route, options);
    route._tollCache = {
      key,
      coordinates: route.coordinates,
      roads: route.roads,
      events: route.tollEvents,
      value,
    };
    return value;
  }
  function total(route, p) {
    const fuel = root.HC?.consumption
        ? root.HC.consumption(route, p).liters
        : (route.nativeFuel?.liters ?? route.energy?.liters),
      price = Number(p?.price),
      q = quote(route, { vehicleClass: Number(p?.tollClass || 1) });
    if (!Number.isFinite(fuel) || fuel < 0 || !Number.isFinite(price) || price <= 0)
      return { complete: false, fuelEuros: null, tollEuros: q.euros, totalEuros: null, toll: q };
    return {
      complete: q.complete,
      fuelEuros: fuel * price,
      tollEuros: q.euros,
      totalEuros: q.complete ? fuel * price + q.euros : null,
      toll: q,
    };
  }
  root.HCTolls = { quote, total, projection };
  if (typeof module !== 'undefined') module.exports = root.HCTolls;
})(typeof window !== 'undefined' ? window : globalThis);
