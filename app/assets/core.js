/* Hypercruise 0.7. Physical estimates, never measured fuel or live traffic. */
(function (root) {
  'use strict';
  const VERSION = 13,
    G = 9.80665;
  const defaults = {
    name: 'Peugeot 306 · 1.9 TD',
    base: 3.5,
    price: 1.75,
    tollClass: 1,
    voice: true,
    noTolls: false,
    mass: 1300,
    calibrationMass: 1300,
    fuelEnergy: 36e6,
    crr: 0.012,
    cdA: 0.65,
    airDensity: 1.2,
    auxPower: 700,
    idleRate: 0.7,
    urbanStops: 1,
    lowSpeedLoss: 0.4,
    enginePower: 66000,
    driveEfficiency: 0.88,
    highLoadLoss: 0.12,
    headingUp: true,
    noHighways: false,
    forceMainAxes: false,
    extreme: false,
    flatPriority: 2,
    urbanPriority: 3,
    smallPriority: 3,
  };
  const clamp = (n, a, b) => Math.max(a, Math.min(b, n));
  function decode(str) {
    let i = 0,
      lat = 0,
      lon = 0,
      out = [];
    function next() {
      let b,
        shift = 0,
        r = 0;
      do {
        if (i >= str.length) throw Error('Géométrie invalide');
        b = str.charCodeAt(i++) - 63;
        r |= (b & 31) << shift;
        shift += 5;
      } while (b >= 32);
      return r & 1 ? ~(r >> 1) : r >> 1;
    }
    while (i < str.length) {
      lat += next();
      lon += next();
      out.push([lat / 1e6, lon / 1e6]);
    }
    return out;
  }
  function encode(points) {
    let lastLat = 0,
      lastLon = 0,
      out = '';
    function emit(n) {
      n = n < 0 ? ~(n << 1) : n << 1;
      while (n >= 32) {
        out += String.fromCharCode((32 | (n & 31)) + 63);
        n >>>= 5;
      }
      out += String.fromCharCode(n + 63);
    }
    for (let p of points) {
      let lat = Math.round(p[0] * 1e6),
        lon = Math.round(p[1] * 1e6);
      emit(lat - lastLat);
      emit(lon - lastLon);
      lastLat = lat;
      lastLon = lon;
    }
    return out;
  }
  function distance(a, b) {
    let r = Math.PI / 180,
      dy = (b[0] - a[0]) * r,
      dx = (b[1] - a[1]) * r;
    let h = Math.sin(dy / 2) ** 2 + Math.cos(a[0] * r) * Math.cos(b[0] * r) * Math.sin(dx / 2) ** 2;
    return 6371000 * 2 * Math.atan2(Math.sqrt(h), Math.sqrt(Math.max(0, 1 - h)));
  }
  function cumulative(points) {
    let c = [0];
    for (let i = 1; i < points.length; i++) c.push(c[i - 1] + distance(points[i - 1], points[i]));
    return c;
  }
  function normalize(trip, label) {
    if (!trip?.legs?.length) throw Error('Tracé routier absent');
    let coordinates = [],
      steps = [],
      offset = 0;
    for (let leg of trip.legs) {
      let pts = decode(leg.shape);
      for (let s of leg.maneuvers)
        steps.push({ ...s, begin: s.begin_shape_index + offset, end: s.end_shape_index + offset });
      coordinates.push(...pts);
      offset += pts.length;
    }
    let c = cumulative(coordinates);
    return {
      label,
      km: trip.summary.length,
      seconds: trip.summary.time,
      originalSeconds: trip.summary.time,
      toll: trip.summary.has_toll,
      highway: trip.summary.has_highway,
      ferry: trip.summary.has_ferry,
      encodedPolyline: encode(coordinates),
      coordinates,
      steps,
      cumulative: c,
      modelVersion: VERSION,
    };
  }
  function project(point, a, b) {
    let scale = Math.cos((point[0] * Math.PI) / 180),
      x = (point[1] - a[1]) * scale,
      y = point[0] - a[0],
      dx = (b[1] - a[1]) * scale,
      dy = b[0] - a[0],
      t = clamp((x * dx + y * dy) / (dx * dx + dy * dy || 1), 0, 1);
    let pos = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    return { t, pos, meters: distance(point, pos) };
  }
  function match(r, point, last) {
    let best = { meters: Infinity, index: 0, t: 0 };
    let start = last == null ? 0 : Math.max(0, last - 15),
      end = last == null ? r.coordinates.length - 1 : Math.min(r.coordinates.length - 1, last + 220);
    for (let i = start; i < end; i++) {
      let p = project(point, r.coordinates[i], r.coordinates[i + 1]);
      if (p.meters < best.meters) best = { ...p, index: i };
    }
    if (last != null && best.meters > 200) return match(r, point, null);
    best.progress = r.cumulative[best.index] + distance(r.coordinates[best.index], best.pos);
    return best;
  }
  function bearing(a, b) {
    let rad = Math.PI / 180,
      p1 = a[0] * rad,
      p2 = b[0] * rad,
      dl = (b[1] - a[1]) * rad;
    return (
      (Math.atan2(
        Math.sin(dl) * Math.cos(p2),
        Math.cos(p1) * Math.sin(p2) - Math.sin(p1) * Math.cos(p2) * Math.cos(dl),
      ) /
        rad +
        360) %
      360
    );
  }
  function angleDelta(a, b) {
    return ((b - a + 540) % 360) - 180;
  }
  function indexAt(c, d) {
    let lo = 0,
      hi = c.length - 1;
    while (lo < hi) {
      let mid = (lo + hi + 1) >> 1;
      if (c[mid] <= d) lo = mid;
      else hi = mid - 1;
    }
    return Math.min(lo, c.length - 2);
  }
  function pointAt(r, d) {
    let c = r.cumulative,
      i = indexAt(c, clamp(d, 0, c.at(-1))),
      t = clamp((d - c[i]) / (c[i + 1] - c[i] || 1), 0, 1),
      a = r.coordinates[i],
      b = r.coordinates[i + 1];
    return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
  }
  function sampleRoute(r, max = 1600, spacing = 80) {
    let total = r.cumulative.at(-1),
      n = Math.min(max - 1, Math.max(1, Math.ceil(total / spacing)));
    return Array.from({ length: n + 1 }, (_, i) => {
      let d = (total * i) / n,
        p = pointAt(r, d);
      return { distance: d, lat: p[0], lon: p[1] };
    });
  }
  function signature(r) {
    return encode(sampleRoute(r, 24).map((p) => [p.lat, p.lon]));
  }
  function nearRoute(r, point, radius) {
    const size = 0.005;
    let grid = r._grid;
    if (!grid) {
      grid = new Map();
      for (let i = 0; i < r.coordinates.length - 1; i++) {
        let a = r.coordinates[i],
          b = r.coordinates[i + 1],
          ys = [Math.floor(Math.min(a[0], b[0]) / size), Math.floor(Math.max(a[0], b[0]) / size)],
          xs = [Math.floor(Math.min(a[1], b[1]) / size), Math.floor(Math.max(a[1], b[1]) / size)];
        if ((ys[1] - ys[0] + 1) * (xs[1] - xs[0] + 1) > 20000) throw Error('Géométrie trop discontinue');
        for (let y = ys[0]; y <= ys[1]; y++)
          for (let x = xs[0]; x <= xs[1]; x++) {
            let k = y + ':' + x;
            if (!grid.has(k)) grid.set(k, []);
            grid.get(k).push(i);
          }
      }
      r._grid = grid;
    }
    let dy = radius / 110000,
      dx = dy / Math.max(0.1, Math.cos((point[0] * Math.PI) / 180)),
      seen = new Set();
    for (let y = Math.floor((point[0] - dy) / size); y <= Math.floor((point[0] + dy) / size); y++)
      for (let x = Math.floor((point[1] - dx) / size); x <= Math.floor((point[1] + dx) / size); x++)
        for (let i of grid.get(y + ':' + x) || []) {
          if (seen.has(i)) continue;
          seen.add(i);
          if (project(point, r.coordinates[i], r.coordinates[i + 1]).meters <= radius) return true;
        }
    return false;
  }
  function overlap(a, b, radius = 65) {
    let pts = sampleRoute(a, 700, 350),
      hits = 0;
    for (let p of pts) if (nearRoute(b, [p.lat, p.lon], radius)) hits++;
    return hits / pts.length;
  }
  function distinctCorridor(a, b) {
    let shared = Math.min(overlap(a, b, 100), overlap(b, a, 100)),
      divergence = Math.min(a.km, b.km) * (1 - shared);
    return shared < 0.9 && divergence > Math.max(0.4, Math.min(6, 0.04 * Math.min(a.km, b.km)));
  }
  function sameCorridor(a, b) {
    return (
      Math.abs(a.km - b.km) < Math.max(0.08, 0.002 * Math.max(a.km, b.km)) &&
      overlap(a, b, 25) > 0.995 &&
      overlap(b, a, 25) > 0.995
    );
  }
  function unique(routes) {
    let out = [];
    for (let r of routes) {
      let i = out.findIndex((x) => sameCorridor(x, r));
      if (i < 0) out.push(r);
      else if (Number.isFinite(r.energy?.liters) && r.energy.liters < (out[i].energy?.liters ?? Infinity))
        out[i] = r;
    }
    return out;
  }
  function corridorPreserved(seed, route) {
    let ratio = route.cumulative.at(-1) / seed.cumulative.at(-1);
    return (
      ratio > 0.92 &&
      ratio < 1.08 &&
      overlap(seed, route, 85) > 0.96 &&
      overlap(route, seed, 85) > 0.96 &&
      distance(seed.coordinates[0], route.coordinates[0]) < 160 &&
      distance(seed.coordinates.at(-1), route.coordinates.at(-1)) < 160
    );
  }
  function rules(p) {
    let extreme = !!p.extreme,
      noHighways = !!p.noHighways,
      noTolls = !!p.noTolls;
    return {
      extreme,
      noHighways,
      noTolls,
      ...(p.forceMainAxes ? { forceMainAxes: true } : {}),
      cruise: extreme ? 70 : 110,
      key: JSON.stringify([
        VERSION,
        extreme,
        noHighways,
        noTolls,
        p.mass,
        p.base,
        p.calibrationMass,
        p.price,
        p.tollClass || 1,
        ...(p.forceMainAxes ? ['main-axes'] : []),
      ]),
    };
  }
  function routingProfiles(p) {
    let f = clamp(Number(p.flatPriority) || 2, 1, 3),
      u = clamp(Number(p.urbanPriority) || 3, 1, 3),
      local = clamp(Number(p.smallPriority) || 3, 1, 3);
    return [
      {
        label: 'Départementales fluides',
        speed: 65,
        massFactor: 1,
        town: 0.025 * u,
        small: 0.35 * local,
        main: 0.12,
      },
      {
        label: 'Vallées et plat',
        speed: 60,
        massFactor: 1 + 0.2 * f,
        town: 0.03 * u,
        small: 0.4 * local,
        main: 0.06,
      },
      {
        label: 'Contournement des villes',
        speed: 65,
        massFactor: 1 + 0.1 * f,
        town: 0.065 * u,
        small: 0.4 * local,
        main: 0.1,
      },
    ];
  }
  function profileText(template, p, pref) {
    let r = rules(p),
      v = {
        NO_TOLLS: r.noTolls ? 'true' : 'false',
        NO_HIGHWAYS: r.noHighways ? 'true' : 'false',
        SPEED: pref.speed,
        SEARCH_MASS: Math.round(p.mass * pref.massFactor),
        ROLL: (p.mass * G * p.crr).toFixed(3),
        AIR: (0.5 * p.airDensity * p.cdA).toFixed(5),
        AUX: p.auxPower,
        TOWN: pref.town.toFixed(3),
        SMALL: pref.small.toFixed(3),
        MAIN: pref.main.toFixed(3),
      };
    return template.replace(/@([A-Z_]+)@/g, (_, k) => {
      if (!(k in v)) throw Error('Profil incomplet');
      return String(v[k]);
    });
  }
  function ecoSeed(data, label) {
    let f = data.features?.find((x) => x.geometry?.type === 'LineString'),
      points = f?.geometry.coordinates;
    if (!points || points.length < 2) throw Error('Aucune variante économe trouvée');
    let coordinates = points.map((p) => [p[1], p[0]]),
      c = cumulative(coordinates);
    return {
      label,
      coordinates,
      cumulative: c,
      km: c.at(-1) / 1000,
      seconds: Number(f.properties['total-time']),
      searchEnergy: Number(f.properties['total-energy']),
      searchAscent: Number(f.properties['filtered ascend']),
      provider: 'BRouter',
    };
  }
  function roadMetrics(route, data) {
    let edges = data.edges;
    if (
      !Array.isArray(edges) ||
      !edges.length ||
      edges.some(
        (e) =>
          ![
            'motorway',
            'trunk',
            'primary',
            'secondary',
            'tertiary',
            'unclassified',
            'residential',
            'service_other',
          ].includes(e.road_class) ||
          typeof e.toll !== 'boolean' ||
          !Number.isFinite(e.length) ||
          e.length < 0 ||
          !Number.isFinite(e.density) ||
          !Number.isFinite(e.speed),
      )
    )
      return { status: 'unavailable', reason: 'Attributs routiers incomplets' };
    let km = edges.reduce((a, e) => a + e.length, 0);
    if (Math.abs(km - route.km) > Math.max(0.3, route.km * 0.04))
      return { status: 'unavailable', reason: 'Tracé routier incomplet' };
    let points = data.shape ? decode(data.shape) : route.coordinates,
      c = cumulative(points),
      scale = route.cumulative.at(-1) / c.at(-1),
      last = 0;
    let segments = edges.map((e) => {
      let from = Number.isInteger(e.begin_shape_index) ? c[e.begin_shape_index] * scale : last,
        to = Number.isInteger(e.end_shape_index)
          ? c[e.end_shape_index] * scale
          : from + (e.length * 1000 * route.cumulative.at(-1)) / (km * 1000);
      last = to;
      let express = ['motorway', 'trunk'].includes(e.road_class),
        urban =
          !express &&
          ((e.road_class === 'residential' &&
            (e.density >= 4 || (e.speed_limit > 0 && e.speed_limit <= 50))) ||
            (e.road_class === 'service_other' && e.density >= 6) ||
            (e.density >= 8 && e.speed_limit > 0 && e.speed_limit <= 60));
      return {
        from,
        to,
        km: e.length,
        roadClass: e.road_class,
        names: e.names || [],
        wayId: e.way_id || null,
        departmental: (e.names || []).some((n) =>
          /(?:^|[; ])D\s*\d+[A-Z]?\b/i.test(typeof n === 'string' ? n : n.value || n.name || ''),
        ),
        speed: e.speed,
        limit: e.speed_limit || 0,
        density: e.density,
        urban,
        small: ['unclassified', 'service_other'].includes(e.road_class),
        surface: e.surface || 'unknown',
        unpaved: e.unpaved === true,
        bridge: e.bridge === true,
        tunnel: e.tunnel === true,
        roundabout: e.roundabout === true,
        trafficSignal: e.traffic_signal === true || e.end_node?.traffic_signal === true,
        stopImpact: e.end_node?.stop_impact || 0,
        use: e.use,
        toll: e.toll,
        lanes: e.lane_count || 0,
      };
    });
    if (segments.some((e) => !Number.isFinite(e.from) || !Number.isFinite(e.to) || e.to < e.from))
      return { status: 'unavailable', reason: 'Attributs mal positionnés' };
    let expressway = edges.some((e) => ['motorway', 'trunk'].includes(e.road_class) || e.speed_limit > 90),
      toll = edges.some((e) => e.toll),
      urbanKm = segments.filter((e) => e.urban).reduce((a, e) => a + e.km, 0),
      smallKm = segments.filter((e) => e.small).reduce((a, e) => a + e.km, 0),
      roughKm = segments
        .filter(
          (e) =>
            ['compacted', 'dirt', 'gravel', 'path', 'impassable'].includes(e.surface) ||
            (e.unpaved && e.surface === 'unknown'),
        )
        .reduce((a, e) => a + e.km, 0);
    return {
      status: 'ready',
      expressway,
      toll,
      urbanKm,
      smallKm,
      roughKm,
      urbanKnown: true,
      km,
      segments,
      version: VERSION,
      source: 'Valhalla · classes, limites, densité et intersections',
    };
  }
  function allowed(route, p) {
    let r = rules(p);
    if (route.roads?.status !== 'ready') return false;
    if (r.noTolls && (route.toll !== false || route.roads.toll || (route.tollQuote?.euros || 0) > 0))
      return false;
    if (r.noHighways && route.roads.segments?.some((s) => s.roadClass === 'motorway')) return false;
    if (route.ferry || route.roads.roughKm > 0.05 || route.roads.segments?.some((e) => e.private))
      return false;
    return true;
  }
  function elevationProfile(samples, response, roads) {
    let values = response.height || response.range_height?.map((a) => a[1]);
    if (
      !values ||
      values.length !== samples.length ||
      values.some((x) => typeof x !== 'number' || !Number.isFinite(x) || x < -500 || x > 9000)
    )
      return { status: 'unavailable', reason: 'Altitude manquante sur le trajet' };
    values = values.slice();
    let corrected = 0;
    for (let e of roads?.segments || []) {
      if (!e.bridge && !e.tunnel) continue;
      let inside = samples
        .map((p, i) => (p.distance > e.from && p.distance < e.to ? i : -1))
        .filter((i) => i >= 0);
      if (!inside.length) continue;
      let l = Math.max(0, inside[0] - 1),
        r = Math.min(samples.length - 1, inside.at(-1) + 1);
      for (let i of inside) {
        values[i] =
          values[l] +
          ((values[r] - values[l]) * (samples[i].distance - samples[l].distance)) /
            (samples[r].distance - samples[l].distance || 1);
        corrected++;
      }
    }
    if (values.length > 6)
      values = values.map((h, i, a) =>
        i === 0 || i === a.length - 1 ? h : [a[i - 1], h, a[i + 1]].sort((x, y) => x - y)[1],
      );
    let anchors = [0],
      trend = 0,
      anchor = 0,
      peak = 0;
    for (let i = 1; i < values.length; i++) {
      if (!trend) {
        if (Math.abs(values[i] - values[anchor]) >= 5) {
          trend = values[i] > values[anchor] ? 1 : -1;
          peak = i;
        }
      } else if (trend === 1) {
        if (values[i] > values[peak]) peak = i;
        else if (values[peak] - values[i] >= 5) {
          anchors.push(peak);
          anchor = peak;
          peak = i;
          trend = -1;
        }
      } else if (values[i] < values[peak]) peak = i;
      else if (values[i] - values[peak] >= 5) {
        anchors.push(peak);
        anchor = peak;
        peak = i;
        trend = 1;
      }
    }
    if (trend && peak > anchors.at(-1)) anchors.push(peak);
    if (anchors.at(-1) !== values.length - 1) anchors.push(values.length - 1);
    let filtered = [],
      previous = values[0];
    for (let section = 1; section < anchors.length; section++) {
      let l = anchors[section - 1],
        r = anchors[section],
        dh = values[r] - values[l];
      for (let i = l + (section === 1 ? 0 : 1); i <= r; i++) {
        let h =
          Math.abs(dh) < 5
            ? previous
            : dh > 0
              ? Math.max(previous, clamp(values[i], values[l], values[r]))
              : Math.min(previous, clamp(values[i], values[r], values[l]));
        filtered.push({ distance: samples[i].distance, height: h });
        previous = h;
      }
    }
    let ascent = 0,
      descent = 0;
    for (let i = 1; i < filtered.length; i++) {
      let dh = filtered[i].height - filtered[i - 1].height;
      ascent += Math.max(0, dh);
      descent += Math.max(0, -dh);
    }
    return {
      status: 'ready',
      ascent,
      descent,
      min: Math.min(...filtered.map((p) => p.height)),
      max: Math.max(...filtered.map((p) => p.height)),
      spacing: Math.round(samples[1]?.distance || 0),
      samples: filtered,
      bridgeTunnelSamples: corrected,
      source: 'Valhalla · terrain filtré, ponts/tunnels interpolés',
      version: VERSION,
    };
  }
  function calibratedEfficiency(p) {
    let v = 75 / 3.6,
      force = p.calibrationMass * G * p.crr + 0.5 * p.airDensity * p.cdA * v * v,
      energy = force * 100000 + (p.auxPower * 100000) / v;
    return energy / (p.base * p.fuelEnergy);
  }
  function cruiseSpeed(e, plan) {
    let nominal = {
        motorway: 120,
        trunk: 100,
        primary: 80,
        secondary: 80,
        tertiary: 70,
        unclassified: 65,
        residential: 30,
        service_other: 20,
      }[e.roadClass],
      legal = e.limit > 0 && e.limit < 255 ? e.limit : nominal,
      typical = Math.min(
        legal,
        e.urban ? (e.speed > 0 ? e.speed : legal * 0.92) : Math.max(e.speed || 0, nominal * 0.95),
      );
    if (plan.habitual) return Math.max(1, typical);
    let fluid = !e.urban && !e.unpaved && ['tertiary', 'unclassified'].includes(e.roadClass),
      express = ['motorway', 'trunk'].includes(e.roadClass),
      target = express ? 75 : Math.min(plan.cruise || 65, fluid ? 65 : Infinity);
    return Math.max(1, Math.min(legal, typical, target));
  }
  function heightAt(e, d) {
    let c = e._dist || (e._dist = e.samples.map((p) => p.distance)),
      i = indexAt(c, d),
      a = e.samples[i],
      b = e.samples[i + 1];
    return a.height + (b.height - a.height) * clamp((d - a.distance) / (b.distance - a.distance || 1), 0, 1);
  }
  function cellsFor(route) {
    if (route._cells) return route._cells;
    let total = route.cumulative.at(-1),
      spacing = Math.max(40, total / 9500),
      cuts = new Set([0, total]);
    for (let d = spacing; d < total; d += spacing) cuts.add(d);
    for (let e of route.roads.segments) {
      cuts.add(clamp(e.from, 0, total));
      cuts.add(clamp(e.to, 0, total));
    }
    let cut = [...cuts].sort((a, b) => a - b),
      cells = [],
      j = 0;
    for (let i = 1; i < cut.length; i++) {
      let from = cut[i - 1],
        to = cut[i];
      if (to - from < 0.1) continue;
      let mid = (from + to) / 2;
      while (j < route.roads.segments.length - 1 && route.roads.segments[j].to < mid) j++;
      let e = route.roads.segments[j],
        span = Math.min(45, Math.max(18, (to - from) / 2)),
        a = pointAt(route, mid - span),
        b = pointAt(route, mid),
        c = pointAt(route, mid + span),
        angle = (Math.abs(angleDelta(bearing(a, b), bearing(b, c))) * Math.PI) / 180,
        radius = angle > 0.045 ? (distance(a, b) + distance(b, c)) / Math.max(0.01, 2 * angle) : Infinity,
        curve = radius < 900 ? Math.sqrt(1.6 * radius) * 3.6 : Infinity;
      cells.push({
        from,
        to,
        d: to - from,
        e,
        curve: Math.max(10, curve),
        dh:
          route.elevation?.status === 'ready'
            ? heightAt(route.elevation, to) - heightAt(route.elevation, from)
            : 0,
      });
    }
    return (route._cells = cells);
  }
  function speedProfile(route, p) {
    let cells = cellsFor(route),
      plan = route.plan || { cruise: 75 },
      speed = cells.map((c) => Math.min(cruiseSpeed(c.e, plan), c.curve) / 3.6);
    for (let i = speed.length - 2; i >= 0; i--)
      speed[i] = Math.min(speed[i], Math.sqrt(speed[i + 1] ** 2 + 2 * 1.2 * cells[i].d));
    for (let i = 1; i < speed.length; i++)
      speed[i] = Math.min(speed[i], Math.sqrt(speed[i - 1] ** 2 + 2 * 0.45 * cells[i].d));
    return { cells, speed };
  }
  function simulate(route, p, stopMultiplier = 1) {
    let eta = calibratedEfficiency(p),
      denom = eta * p.fuelEnergy,
      plan = route.plan || { cruise: 75 },
      mass = p.mass,
      flat = 0,
      wheel = 0,
      aux = 0,
      accel = 0,
      seconds = 0,
      stopEnergy = 0,
      stopLiters = 0,
      stops = 0,
      curves = 0,
      urbanDelay = 0,
      maxPower = 0,
      steepKm = 0;
    let { cells, speed } = speedProfile(route, p),
      previous = speed[0] || 0; // Initial launch is counted once, not at every road edge.
    let initial = 0.5 * mass * previous ** 2;
    wheel += initial;
    flat += initial;
    accel += initial;
    for (let i = 0; i < cells.length; i++) {
      let c = cells[i],
        v = Math.max(0.5, speed[i]),
        dt = c.d / v,
        kinetic = 0.5 * mass * (v * v - previous * previous),
        rough = c.e.surface === 'paved_rough' ? 1.12 : c.e.unpaved ? 1.5 : 1,
        roll = mass * G * p.crr * rough * c.d,
        air = 0.5 * p.airDensity * p.cdA * v * v * c.d,
        flatWork = roll + air + kinetic,
        work = Math.max(0, flatWork + mass * G * c.dh),
        power = work / dt / p.driveEfficiency + p.auxPower;
      maxPower = Math.max(maxPower, power);
      if (c.dh / c.d > 0.04) steepKm += c.d;
      let lowLoss = 1 + (p.lowSpeedLoss * Math.max(0, 60 - v * 3.6)) / 60,
        loadLoss = 1 + p.highLoadLoss * clamp((power / p.enginePower - 0.55) / 0.45, 0, 1),
        flatPower = Math.max(0, flatWork) / dt / p.driveEfficiency + p.auxPower,
        flatLoss = 1 + p.highLoadLoss * clamp((flatPower / p.enginePower - 0.55) / 0.45, 0, 1);
      flat += (Math.max(0, flatWork) + p.auxPower * dt) * lowLoss * flatLoss;
      wheel += (work + p.auxPower * dt) * lowLoss * loadLoss;
      accel += Math.max(0, kinetic);
      aux += p.auxPower * dt;
      seconds += dt;
      if (c.curve < cruiseSpeed(c.e, plan) - 8) curves += c.d;
      previous = v;
    }
    let events = [],
      lastSignal = -Infinity,
      lastRoundabout = -Infinity;
    for (let e of route.roads.segments) {
      let signal = e.trafficSignal && e.to - lastSignal > 45;
      if (signal) lastSignal = e.to;
      let round = e.roundabout && e.from - lastRoundabout > 80;
      if (e.roundabout) lastRoundabout = e.to;
      let probability = signal
        ? 0.45
        : round
          ? 0.12
          : !['motorway', 'trunk'].includes(e.roadClass) && e.stopImpact >= 4
            ? Math.min(0.25, (e.stopImpact / 7) * 0.2)
            : 0;
      if (probability)
        events.push({ at: e.to, e, probability, wait: signal ? 16 : 5, target: round ? 20 : 0 });
    }
    let mappedByEdge = new Map(),
      cellIndex = 0;
    for (let event of events) {
      while (cellIndex < cells.length - 1 && cells[cellIndex].to < event.at) cellIndex++;
      let v = speed[cellIndex],
        target = Math.min(v, event.target / 3.6),
        n = event.probability * stopMultiplier,
        k = 0.5 * mass * Math.max(0, v * v - target * target) * n;
      stopEnergy += k;
      stopLiters += (p.idleRate * event.wait * n) / 3600;
      stops += n;
      seconds += (event.wait + (v - target) / 0.8) * n;
      urbanDelay += event.wait * n;
      mappedByEdge.set(event.e, (mappedByEdge.get(event.e) || 0) + event.probability);
    }
    let speedsByEdge = new Map();
    for (let i = 0; i < cells.length; i++) {
      let e = cells[i].e,
        old = speedsByEdge.get(e) || { v2: 0, d: 0 };
      old.v2 += speed[i] ** 2 * cells[i].d;
      old.d += cells[i].d;
      speedsByEdge.set(e, old);
    }
    for (let e of route.roads.segments) {
      if (!e.urban) continue;
      let n = Math.max(0, e.km * p.urbanStops - (mappedByEdge.get(e) || 0)) * stopMultiplier;
      if (!n) continue;
      let avg = speedsByEdge.get(e),
        v = avg ? Math.sqrt(avg.v2 / avg.d) : cruiseSpeed(e, plan) / 3.6;
      stopEnergy += 0.5 * mass * v * v * n;
      stopLiters += (p.idleRate * 16 * n) / 3600;
      stops += n;
      seconds += (16 + v / 0.8) * n;
      urbanDelay += 16 * n;
    }
    let liters = (wheel + stopEnergy) / denom + stopLiters,
      flatLiters = flat / denom;
    return {
      liters,
      flatLiters,
      reliefLiters: (wheel - flat) / denom,
      uphillLiters: (mass * G * (route.elevation?.ascent || 0)) / denom,
      urbanLiters: stopEnergy / denom + stopLiters,
      accelerationLiters: accel / denom,
      estimatedStops: stops,
      curvyKm: curves / 1000,
      steepKm: steepKm / 1000,
      maxPowerKw: maxPower / 1000,
      powerLimited: maxPower > p.enginePower,
      urbanDelay,
      seconds,
      efficiency: eta,
    };
  }
  function consumption(route, p0) {
    if (route.nativeFuel) {
      let p = { ...defaults, ...p0 },
        n = route.nativeFuel;
      if (
        n.version !== VERSION ||
        n.physicalKey !== JSON.stringify([Number(p.base), Number(p.mass), Number(p.calibrationMass)])
      )
        return { complete: false, liters: NaN, reason: 'Profil modifié : recalcule le trajet' };
      let trafficLiters = Number.isFinite(route.traffic?.extraLiters)
          ? Math.max(0, route.traffic.extraLiters)
          : 0,
        liters = n.liters + trafficLiters;
      return {
        liters,
        trafficLiters,
        cost: liters * p.price,
        per100: (liters / route.km) * 100,
        complete: true,
        elevationKnown: true,
        urbanKnown: true,
        native: true,
        seconds: route.seconds,
        estimatedStops: route.diagnostic.stops + route.diagnostic.signals,
        reliefLiters: NaN,
      };
    }
    let p = { ...defaults, ...p0 },
      complete =
        route.elevation?.status === 'ready' &&
        route.roads?.status === 'ready' &&
        route.elevation.version === VERSION &&
        route.roads.version === VERSION;
    if (!complete)
      return {
        liters: NaN,
        cost: NaN,
        per100: NaN,
        complete: false,
        elevationKnown: route.elevation?.status === 'ready',
        urbanKnown: route.roads?.status === 'ready',
        reason: 'Relief ou attributs routiers manquants',
      };
    let efficiency = calibratedEfficiency(p);
    if (!Number.isFinite(efficiency) || efficiency <= 0 || efficiency >= 0.55)
      return {
        liters: NaN,
        cost: NaN,
        per100: NaN,
        complete: false,
        reason: 'Calibration incohérente avec les paramètres physiques',
      };
    let key = JSON.stringify([
      VERSION,
      p.base,
      p.mass,
      p.calibrationMass,
      p.fuelEnergy,
      p.airDensity,
      p.crr,
      p.cdA,
      p.auxPower,
      p.idleRate,
      p.urbanStops,
      p.lowSpeedLoss,
      p.enginePower,
      p.driveEfficiency,
      p.highLoadLoss,
      route.plan,
    ]);
    if (route._fuelKey === key) return { ...route._fuel, cost: route._fuel.liters * p.price };
    let central = simulate(route, p),
      low = simulate(route, p, 0.55),
      high = simulate(route, p, 1.6),
      result = {
        ...central,
        cost: central.liters * p.price,
        per100: (central.liters / route.km) * 100,
        complete: true,
        elevationKnown: true,
        urbanKnown: true,
        range: [Math.min(low.liters, central.liters), Math.max(high.liters, central.liters)],
        modelVersion: VERSION,
      };
    route._fuelKey = key;
    route._fuel = result;
    return result;
  }
  function pieces(route, maxMeters = 50000, maxPoints = 1200) {
    let coords = [];
    for (let i = 0; i < route.coordinates.length; i++) {
      let a = route.coordinates[i - 1],
        b = route.coordinates[i];
      if (a) {
        let n = Math.ceil(distance(a, b) / (maxMeters / 2));
        for (let j = 1; j < n; j++)
          coords.push([a[0] + ((b[0] - a[0]) * j) / n, a[1] + ((b[1] - a[1]) * j) / n]);
      }
      coords.push(b);
    }
    let dist = cumulative(coords),
      out = [],
      start = 0;
    while (start < coords.length - 1) {
      let end = start + 1;
      while (
        end < coords.length - 1 &&
        end - start + 1 < maxPoints &&
        dist[end + 1] - dist[start] <= maxMeters
      )
        end++;
      let coordinates = coords.slice(start, end + 1),
        c = cumulative(coordinates);
      out.push({
        label: route.label,
        coordinates,
        cumulative: c,
        encodedPolyline: encode(coordinates),
        km: c.at(-1) / 1000,
        offset: dist[start],
        startIndex: start,
      });
      start = end;
    }
    return out;
  }
  function mergeRoutes(chunks, label) {
    if (!chunks.length) throw Error('Tracé vide');
    let coordinates = [],
      steps = [],
      segments = [],
      heights = [],
      originalSeconds = 0,
      km = 0,
      offset = 0;
    for (let [chunkNumber, r] of chunks.entries()) {
      if (coordinates.length && distance(coordinates.at(-1), r.coordinates[0]) > 3)
        throw Error('Jonction des tronçons non vérifiée');
      let at = coordinates.length ? coordinates.length - 1 : 0;
      coordinates.push(...r.coordinates.slice(coordinates.length ? 1 : 0));
      steps.push(
        ...(r.steps || [])
          .filter((s) => chunkNumber === chunks.length - 1 || ![4, 5, 6].includes(s.type))
          .map((s) => {
            let mapped = { ...s, begin: s.begin + at, end: s.end + at };
            if (chunkNumber > 0 && [1, 2, 3].includes(s.type)) {
              let prev = chunks[chunkNumber - 1],
                a = pointAt(prev, Math.max(0, prev.cumulative.at(-1) - 25)),
                b = r.coordinates[0],
                c = pointAt(r, Math.min(25, r.cumulative.at(-1))),
                turn = angleDelta(bearing(a, b), bearing(b, c));
              mapped.type = turn > 35 ? 10 : turn < -35 ? 15 : 8;
              mapped.instruction =
                (turn > 35 ? 'Tourne à droite' : turn < -35 ? 'Tourne à gauche' : 'Continue') +
                ' sur ' +
                (s.street_names?.[0] || 'le tracé') +
                '.';
              mapped.verbal_transition_alert_instruction = mapped.instruction;
            }
            return mapped;
          }),
      );
      segments.push(
        ...(r.roads?.segments || []).map((e) => ({ ...e, from: e.from + offset, to: e.to + offset })),
      );
      heights.push(
        ...(r.elevation?.samples || [])
          .filter((q) => !heights.length || q.distance > 0)
          .map((q) => ({ ...q, distance: q.distance + offset })),
      );
      km += r.km;
      originalSeconds += r.originalSeconds || r.seconds || 0;
      offset = cumulative(coordinates).at(-1);
    }
    let r = {
      label,
      coordinates,
      cumulative: cumulative(coordinates),
      encodedPolyline: encode(coordinates),
      km,
      originalSeconds,
      seconds: originalSeconds,
      steps,
      toll: chunks.some((q) => q.toll),
      highway: chunks.some((q) => q.highway),
      ferry: chunks.some((q) => q.ferry),
      modelVersion: VERSION,
    };
    if (segments.length && chunks.every((q) => q.roads?.status === 'ready'))
      r.roads = {
        status: 'ready',
        version: VERSION,
        segments,
        toll: chunks.some((q) => q.roads.toll),
        expressway: chunks.some((q) => q.roads.expressway),
        roughKm: chunks.reduce((n, q) => n + q.roads.roughKm, 0),
        urbanKm: chunks.reduce((n, q) => n + q.roads.urbanKm, 0),
        smallKm: chunks.reduce((n, q) => n + q.roads.smallKm, 0),
        km,
        urbanKnown: true,
      };
    if (heights.length && chunks.every((q) => q.elevation?.status === 'ready')) {
      let ascent = 0,
        descent = 0;
      for (let i = 1; i < heights.length; i++) {
        let dh = heights[i].height - heights[i - 1].height;
        ascent += Math.max(0, dh);
        descent += Math.max(0, -dh);
      }
      r.elevation = {
        status: 'ready',
        version: VERSION,
        samples: heights,
        ascent,
        descent,
        min: Math.min(...heights.map((q) => q.height)),
        max: Math.max(...heights.map((q) => q.height)),
        source: 'Terrain filtré par tronçon',
      };
    }
    return r;
  }
  function departmentalPolicy(route) {
    let total = route.cumulative.at(-1),
      risk = 0,
      run = 0,
      longest = 0,
      departmentalKm = 0,
      endpointKm = 0,
      majorKm = 0;
    for (let e of route.roads.segments) {
      if (e.departmental) departmentalKm += e.km;
      let eligible = Math.max(0, Math.min(e.to, total - 1000) - Math.max(e.from, 1000)),
        km = (e.km * eligible) / Math.max(1, e.to - e.from);
      endpointKm += e.km - km;
      let minor = ['tertiary', 'unclassified', 'residential', 'service_other'].includes(e.roadClass),
        bad = !e.urban && ((minor && !e.departmental) || e.narrow || e.private);
      if (!minor && !e.departmental && !e.urban) majorKm += km;
      if (bad && km > 0) {
        risk += km;
        run += km;
        longest = Math.max(longest, run);
      } else run = 0;
    }
    return {
      ok: longest <= 0.6 && risk <= Math.max(1, route.km * 0.025) && majorKm <= Math.max(3, route.km * 0.15),
      riskKm: risk,
      majorKm,
      departmentalKm,
      endpointKm,
      reason: 'Corridor insuffisamment départemental ou voies locales rurales trop présentes',
    };
  }
  function comparisonRoutes(candidates, reference, p) {
    if (candidates.length && candidates.every((r) => r.selectionVersion === VERSION)) {
      let selected = candidates
        .filter((r) => allowed(r, p) && consumption(r, p).complete)
        .map((r) => ({ ...r, energy: consumption(r, p) }));
      const order = { economy: 0, compromise: 1, variant: 2, fast: 3 };
      selected.sort((a, b) => order[a.selectionRole] - order[b.selectionRole]);
      selected.forEach((r) => {
        r.rank =
          r.selectionRole === 'economy'
            ? 'green'
            : r.selectionRole === 'fast'
              ? 'red'
              : r.selectionRole === 'variant'
                ? 'gray'
                : 'orange';
        r.color = { green: '#218267', orange: '#bf851c', red: '#b94b43', gray: '#8d95a4' }[r.rank];
      });
      return selected;
    }
    if (candidates.some((r) => r.nativeFuel) || reference?.route?.nativeFuel) {
      let pool = candidates
          .filter((r) => allowed(r, p) && consumption(r, p).complete)
          .map((r) => ({ ...r, isBaseline: r.mode === 'reference', energy: consumption(r, p) })),
        base = reference?.route;
      if (base && allowed(base, p) && consumption(base, p).complete)
        pool.push({ ...base, isBaseline: true, energy: consumption(base, p) });
      pool.sort((a, b) => a.energy.liters - b.energy.liters);
      let selected = [];
      for (let r of pool) {
        if (selected.every((q) => distinctCorridor(r, q))) selected.push(r);
        if (selected.length === 3) break;
      }
      if (base && !selected.some((r) => r.isBaseline) && selected.every((r) => distinctCorridor(r, base))) {
        selected = selected.slice(0, 2);
        selected.push({ ...base, isBaseline: true, energy: consumption(base, p) });
      }
      selected.sort((a, b) => a.energy.liters - b.energy.liters);
      selected.forEach((r, i) => {
        r.rank = i === 0 ? 'green' : r.isBaseline ? 'red' : 'orange';
        r.color = { green: '#218267', orange: '#bf851c', red: '#b94b43', gray: '#8d95a4' }[r.rank];
      });
      return selected;
    }
    let list = candidates
      .filter((r) => allowed(r, p) && consumption(r, p).complete)
      .map((r) => ({ ...r, isBaseline: false, energy: consumption(r, p) }));
    let base = reference?.route;
    if (base) {
      base = { ...base, isBaseline: true, energy: consumption(base, p) };
      base.seconds = base.originalSeconds || base.energy.seconds;
      list = list.filter((r) => distinctCorridor(r, base));
    }
    list.sort((a, b) => a.energy.liters - b.energy.liters);
    let selected = [];
    if (list.length) selected.push(list[0]);
    let middle = list.find((r) => selected.every((q) => distinctCorridor(r, q)));
    if (middle) selected.push(middle);
    if (base) selected.push(base);
    if (!base && selected.length < 3) {
      let third = list.find((r) => selected.every((q) => distinctCorridor(r, q)));
      if (third) selected.push(third);
    }
    selected.sort((a, b) => a.energy.liters - b.energy.liters);
    let cheapest = selected[0];
    for (let r of selected) {
      r.rank = r === cheapest ? 'green' : r.isBaseline ? 'red' : 'orange';
      r.color = { green: '#218267', orange: '#bf851c', red: '#b94b43', gray: '#8d95a4' }[r.rank];
    }
    return selected;
  }
  function referenceOptions(p) {
    let r = rules(p);
    return {
      extreme: false,
      noHighways: r.noHighways,
      noTolls: r.noTolls,
      key: r.key,
      options: {
        use_highways: r.noHighways ? 0 : 1,
        use_tolls: r.noTolls ? 0 : 1,
        exclude_highways: r.noHighways,
        exclude_tolls: r.noTolls,
        top_speed: 140,
        shortest: false,
        maneuver_penalty: 5,
      },
    };
  }
  function chooseReference(list, p) {
    let r = rules(p),
      eligible = list.filter((x) =>
        allowed(x, { ...p, extreme: false, noHighways: r.noHighways, noTolls: r.noTolls }),
      );
    if (!eligible.length) return null;
    let route = eligible.reduce((a, b) => (a.originalSeconds < b.originalSeconds ? a : b));
    route.plan = { habitual: true, extreme: false, noHighways: r.noHighways, noTolls: r.noTolls };
    route.isBaseline = true;
    return {
      route,
      planKey: r.key,
      kind: r.noHighways ? 'fastest-local' : 'fastest',
      label: r.noHighways ? 'Le plus rapide sans autoroute' : 'Le plus rapide autorisé',
      version: VERSION,
    };
  }
  function costBreakdown(route, p) {
    const provider = root.HCTolls || (typeof require === 'function' ? require('./toll-cost.js') : null);
    return provider
      ? provider.total(route, p)
      : { complete: false, totalEuros: null, fuelEuros: consumption(route, p).cost, tollEuros: null };
  }
  function savings(route, reference, p) {
    if (!reference?.route || reference.planKey !== rules(p).key)
      return { available: false, reason: 'Référence rapide indisponible' };
    const energy = consumption(route, p),
      baselineEnergy = consumption(reference.route, p);
    if (!energy.complete || !baselineEnergy.complete)
      return { available: false, reason: 'Estimation incomplète' };
    const current = costBreakdown(route, p),
      baseline = costBreakdown(reference.route, p),
      known = current.complete && baseline.complete;
    if (route.isBaseline)
      return {
        available: true,
        totalAvailable: known,
        euros: 0,
        liters: 0,
        baseline,
        current,
        basis: 'fuel+tolls',
        reason: known ? null : 'Péages à confirmer',
      };
    if (!known)
      return {
        available: false,
        totalAvailable: false,
        reason: 'Péages à confirmer',
        current,
        baseline,
        fuelEuros: baselineEnergy.cost - energy.cost,
        basis: 'fuel+tolls',
      };
    return {
      available: true,
      totalAvailable: true,
      euros: baseline.totalEuros - current.totalEuros,
      liters: baselineEnergy.liters - energy.liters,
      fuelEuros: baseline.fuelEuros - current.fuelEuros,
      tollEuros: baseline.tollEuros - current.tollEuros,
      baseline,
      current,
      basis: 'fuel+tolls',
    };
  }
  function rankColor(count, index) {
    return count <= 1
      ? '#218267'
      : count === 2
        ? index === 0
          ? '#218267'
          : '#b94b43'
        : ['#218267', '#bf851c', '#b94b43'][Math.min(index, 2)];
  }
  function rankName(count, index) {
    return count <= 1 || index === 0 ? 'green' : count === 2 || index === count - 1 ? 'red' : 'orange';
  }
  root.HC = {
    VERSION,
    defaults,
    decode,
    encode,
    distance,
    cumulative,
    normalize,
    project,
    match,
    bearing,
    angleDelta,
    pointAt,
    sampleRoute,
    signature,
    overlap,
    distinctCorridor,
    sameCorridor,
    corridorPreserved,
    unique,
    rules,
    routingProfiles,
    profileText,
    ecoSeed,
    roadMetrics,
    allowed,
    elevationProfile,
    calibratedEfficiency,
    cruiseSpeed,
    speedProfile,
    consumption,
    pieces,
    mergeRoutes,
    departmentalPolicy,
    comparisonRoutes,
    referenceOptions,
    chooseReference,
    costBreakdown,
    savings,
    rankColor,
    rankName,
  };
  if (typeof module !== 'undefined') module.exports = root.HC;
})(typeof window !== 'undefined' ? window : globalThis);
