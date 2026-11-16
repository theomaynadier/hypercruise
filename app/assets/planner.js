/* Hypercruise 0.7: energy routing through departmental anchors, with bounded service requests. */
(function (root) {
  'use strict';
  const C = typeof module !== 'undefined' ? require('./core.js') : root.HC;
  const ROAD_ATTRIBUTES = [
    'shape',
    'edge.names',
    'edge.way_id',
    'edge.length',
    'edge.speed',
    'edge.road_class',
    'edge.density',
    'edge.speed_limit',
    'edge.toll',
    'edge.use',
    'edge.begin_shape_index',
    'edge.end_shape_index',
    'edge.surface',
    'edge.unpaved',
    'edge.bridge',
    'edge.tunnel',
    'edge.roundabout',
    'edge.lane_count',
    'edge.traffic_signal',
    'node.traffic_signal',
    'node.stop_impact',
  ];
  async function workers(list, fn, count = 2) {
    let next = 0,
      results = [];
    async function work() {
      while (next < list.length) {
        let i = next++;
        try {
          results[i] = { ok: true, value: await fn(list[i], i) };
        } catch (error) {
          results[i] = { ok: false, error };
        }
      }
    }
    await Promise.all(Array.from({ length: Math.min(count, list.length) }, work));
    return results;
  }
  function invalidate(r) {
    delete r._cells;
    delete r._fuelKey;
    delete r._fuel;
    return r;
  }
  function create(request, loadTemplate, storage) {
    let lastReferenceError = null,
      templates,
      pool = [],
      cache = [],
      tags = new Map(),
      anchors = new Map();
    try {
      cache = JSON.parse(storage?.getItem('hc.ecoProfiles') || '[]');
    } catch (_) {}
    async function template() {
      return templates || (templates = await loadTemplate());
    }
    async function profileId(text) {
      let entry = cache.find((e) => e.text === text && Date.now() - e.at < 7 * 86400000);
      if (entry) return entry.id;
      let r = await request('ecoProfile', { text });
      if (r.error || !/^custom_\d{10,20}$/.test(r.profileid || ''))
        throw Error('Profil automobile refusé : ' + (r.error || 'réponse invalide'));
      cache = cache.filter((e) => e.text !== text).slice(-10);
      cache.push({ text, id: r.profileid, at: Date.now() });
      try {
        storage?.setItem('hc.ecoProfiles', JSON.stringify(cache));
      } catch (_) {}
      return r.profileid;
    }
    async function enrich(route) {
      let ids = [
        ...new Set(
          route.roads.segments
            .filter(
              (e) =>
                !e.departmental &&
                !e.urban &&
                ['primary', 'secondary', 'tertiary', 'unclassified', 'residential', 'service_other'].includes(
                  e.roadClass,
                ) &&
                !(e.names || []).some((n) =>
                  /^[NMA]\s*\d/i.test(typeof n === 'string' ? n : n.value || ''),
                ) &&
                e.wayId &&
                !tags.has(e.wayId),
            )
            .map((e) => e.wayId),
        ),
      ];
      for (let at = 0; at < ids.length; at += 120) {
        try {
          let r = await request('roadTags', { ids: ids.slice(at, at + 120) });
          if (r.remark) throw Error(r.remark);
          for (let e of r.elements || []) if (e.type === 'way') tags.set(e.id, e.tags || {});
        } catch (_) {
          route.roads.refsIncomplete = true;
          break;
        }
      }
      for (let e of route.roads.segments) {
        let t = tags.get(e.wayId);
        if (!t) continue;
        e.ref = t.ref || '';
        e.departmental = /(?:^|;)\s*D\s*\d+[A-Z]?\b/i.test(e.ref);
        e.width = parseFloat(t.width) || 0;
        e.private = ['private', 'no'].includes(t.motorcar || t.motor_vehicle || t.vehicle || t.access);
        e.narrow = e.width > 0 && e.width < 2.8;
      }
      route.roads.policy = C.departmentalPolicy(route);
      return route;
    }
    async function roads(route, eco = false) {
      let parts = C.pieces(route),
        segments = [],
        totals = { roughKm: 0, urbanKm: 0, smallKm: 0, km: 0, toll: false, expressway: false };
      for (let part of parts) {
        let data = await request('roads', {
            encoded_polyline: part.encodedPolyline,
            shape_match: 'edge_walk',
            costing: 'auto',
            units: 'kilometers',
            filters: { action: 'include', attributes: ROAD_ATTRIBUTES },
          }),
          m = C.roadMetrics(part, data);
        if (m.status !== 'ready') throw Error(m.reason);
        segments.push(
          ...m.segments.map((e) => ({ ...e, from: e.from + part.offset, to: e.to + part.offset })),
        );
        for (let k of ['roughKm', 'urbanKm', 'smallKm', 'km']) totals[k] += m[k];
        totals.toll ||= m.toll;
        totals.expressway ||= m.expressway;
      }
      route.roads = {
        ...totals,
        segments,
        status: 'ready',
        version: C.VERSION,
        urbanKnown: true,
        source: 'Valhalla par tronçons · références OSM',
      };
      invalidate(route);
      if (eco) await enrich(route);
      return route;
    }
    async function heights(route) {
      let parts = C.pieces(route),
        samples = [],
        values = [];
      for (let part of parts) {
        let pts = C.sampleRoute(part, 700, 80),
          data = await request('height', {
            shape: pts.map((q) => ({ lat: q.lat, lon: q.lon })),
            range: false,
            height_precision: 1,
          }),
          h = data.height || data.range_height?.map((q) => q[1]);
        if (!h || h.length !== pts.length || h.some((x) => !Number.isFinite(x)))
          throw Error('Altitude manquante sur un tronçon');
        for (let i = samples.length ? 1 : 0; i < pts.length; i++) {
          samples.push({ ...pts[i], distance: pts[i].distance + part.offset });
          values.push(h[i]);
        }
      }
      route.elevation = C.elevationProfile(samples, { height: values }, route.roads);
      if (route.elevation.status !== 'ready') throw Error(route.elevation.reason);
      invalidate(route);
      return route;
    }
    async function validate(seed, p) {
      let plan = C.rules(p),
        checked = [],
        prevalidated = seed.roads?.status === 'ready' && seed.elevation?.status === 'ready';
      if (!prevalidated)
        for (let part of C.pieces(seed)) {
          let data = await request('match', {
            encoded_polyline: part.encodedPolyline,
            shape_match: 'walk_or_snap',
            costing: 'auto',
            language: 'fr-FR',
            units: 'kilometers',
            costing_options: { auto: { exclude_highways: plan.noHighways, exclude_tolls: plan.noTolls } },
            trace_options: { gps_accuracy: 10, search_radius: 60 },
          });
          if (data.alternates?.length) throw Error('Tronçon discontinu : corridor écarté');
          let r = C.normalize(data.trip, seed.label);
          if (!C.corridorPreserved(part, r)) throw Error('Le corridor a changé lors de la vérification');
          checked.push(r);
        }
      let route = prevalidated ? invalidate({ ...seed }) : C.mergeRoutes(checked, seed.label);
      route.plan = plan;
      route.provider = seed.provider || 'BRouter + Valhalla + OSM';
      if (prevalidated) await enrich(route);
      else await roads(route, true);
      if (!C.allowed(route, p)) throw Error('Route incompatible avec les exclusions');
      if (!route.roads.policy.ok) throw Error(route.roads.policy.reason);
      if (!prevalidated) await heights(route);
      route.energy = C.consumption(route, p);
      if (!route.energy.complete) throw Error(route.energy.reason);
      route.seconds = route.energy.seconds;
      return route;
    }
    async function reference(from, to, p) {
      lastReferenceError = null;
      try {
        let opts = C.referenceOptions(p),
          avoids = [];
        if (p.corridorTarget) opts.options.top_speed = p.corridorTarget;
        for (let attempt = 0; attempt < 3; attempt++) {
          let payload = {
            locations: [from, to].map((q) => ({ lat: q.lat, lon: q.lon })),
            costing: 'auto',
            alternates: 1,
            language: 'fr-FR',
            units: 'kilometers',
            costing_options: { auto: opts.options },
          };
          if (avoids.length) payload.exclude_locations = avoids;
          let data = await request('route', payload),
            list = C.unique(
              [data.trip, ...(data.alternates || []).map((q) => q.trip)]
                .filter(Boolean)
                .map((t) => C.normalize(t, 'Le plus rapide')),
            ),
            checked = await workers(list, (r) => roads(r)),
            valid = checked.filter((q) => q.ok).map((q) => q.value),
            ref = C.chooseReference(valid, p);
          if (ref) {
            await heights(ref.route);
            ref.route.energy = C.consumption(ref.route, p);
            ref.route.seconds = ref.route.originalSeconds || ref.route.energy.seconds;
            return ref;
          }
          for (let r of valid)
            for (let e of r.roads.segments) {
              let forbidden =
                (opts.noHighways && (['motorway', 'trunk'].includes(e.roadClass) || e.limit > 90)) ||
                (opts.noTolls && e.toll);
              if (!forbidden) continue;
              let q = C.pointAt(r, (e.from + e.to) / 2);
              if (avoids.every((v) => C.distance([v.lat, v.lon], q) > 500))
                avoids.push({ lat: q[0], lon: q[1], radius: 5, search_cutoff: 30 });
              if (avoids.length >= 40) break;
            }
          avoids = avoids.slice(0, 40);
          if (!avoids.length)
            throw Error(
              checked.find((q) => !q.ok)?.error.message ||
                'Aucun trajet rapide compatible avec les exclusions',
            );
        }
        throw Error('Le service conserve une voie rapide malgré les exclusions : référence écartée');
      } catch (e) {
        lastReferenceError = e.message;
        return null;
      }
    }
    async function anchor(point) {
      let key = point[0].toFixed(4) + ',' + point[1].toFixed(4);
      if (anchors.has(key)) return anchors.get(key);
      let response = await request('anchors', { lat: point[0], lon: point[1], radius: 6000 });
      if (response.remark) throw Error('Recherche des départementales indisponible');
      let best = null;
      for (let way of response.elements || []) {
        let t = way.tags || {};
        tags.set(way.id, t);
        if (
          !/^D\s*\d+/i.test(t.ref || '') ||
          !['primary', 'secondary', 'tertiary', 'unclassified'].includes(t.highway) ||
          ['private', 'no'].includes(t.motorcar || t.motor_vehicle || t.vehicle || t.access) ||
          t.motorroad === 'yes' ||
          /gravel|ground|dirt|sand|mud/.test(t.surface || '') ||
          (parseFloat(t.width) > 0 && parseFloat(t.width) < 2.8)
        )
          continue;
        for (let q of way.geometry || []) {
          let d = C.distance(point, [q.lat, q.lon]);
          if (d < 6500 && (!best || d < best.distance))
            best = { lat: q.lat, lon: q.lon, distance: d, ref: t.ref, wayId: way.id };
        }
      }
      if (!best) throw Error('Aucune départementale vérifiable près du corridor');
      anchors.set(key, best);
      return best;
    }
    async function corridors(from, to, spine, errors, onProgress) {
      let length = spine.cumulative.at(-1),
        n = Math.max(length > 20000 ? 1 : 0, Math.ceil(length / 80000) - 1),
        out = [{ label: 'Départementales fluides', points: [from, to], side: 0 }];
      if (!n) return out;
      out = [];
      for (let side of [0, 1, -1]) {
        let points = [from],
          ok = true;
        onProgress(
          'Recherche de départementales · ' +
            (side === 0 ? 'corridor central' : side > 0 ? 'corridor gauche' : 'corridor droit'),
        );
        for (let i = 1; i <= n; i++) {
          let fraction = i / (n + 1),
            d = length * fraction,
            p = C.pointAt(spine, d),
            before = C.pointAt(spine, Math.max(0, d - 1000)),
            after = C.pointAt(spine, Math.min(length, d + 1000)),
            heading = ((C.bearing(before, after) + 90) * Math.PI) / 180,
            offset = side * Math.min(20000, Math.max(1800, length * 0.1)) * Math.sin(Math.PI * fraction),
            target = [
              p[0] + (offset * Math.cos(heading)) / 111320,
              p[1] + (offset * Math.sin(heading)) / (111320 * Math.cos((p[0] * Math.PI) / 180)),
            ];
          try {
            let a = await anchor(target);
            points.push({ lat: a.lat, lon: a.lon });
          } catch (e) {
            errors.push(e.message);
            ok = false;
            break;
          }
        }
        points.push(to);
        if (ok)
          out.push({
            label:
              side === 0
                ? 'Départementales fluides'
                : side > 0
                  ? 'Corridor par les vallées'
                  : 'Corridor hors agglomérations',
            points,
            side,
          });
      }
      // A failed macro search never manufactures a straight-line route; energy routing still builds the road trace.
      if (!out.length)
        out.push({ label: 'Recherche directe · départementales', points: [from, to], side: 0 });
      return out;
    }
    async function searchLeg(a, b, id, alternative = 0, depth = 0) {
      try {
        return C.ecoSeed(
          await request('ecoRoute', {
            locations: [a, b].map((q) => ({ lat: q.lat, lon: q.lon })),
            profile: id,
            alternative,
          }),
          'Tronçon économe',
        );
      } catch (e) {
        if (
          /\b50[0234]\b/.test(e.message) ||
          depth >= 2 ||
          C.distance([a.lat, a.lon], [b.lat, b.lon]) < 45000
        )
          throw e;
        let mid = await anchor([(a.lat + b.lat) / 2, (a.lon + b.lon) / 2]),
          left = await searchLeg(a, mid, id, 0, depth + 1),
          right = await searchLeg(mid, b, id, 0, depth + 1);
        return C.mergeRoutes([left, right], 'Tronçon subdivisé');
      }
    }
    async function fallbackLeg(a, b, p) {
      let ref = await reference(a, b, { ...p, corridorTarget: C.rules(p).cruise });
      if (!ref) throw Error('Secours départemental indisponible : ' + lastReferenceError);
      let route = ref.route;
      route.provider = 'Corridors D de secours · Valhalla';
      route.isBaseline = false;
      route.plan = C.rules(p);
      return route;
    }
    async function plan(from, to, p, onProgress = () => {}) {
      let conf = { ...C.defaults, ...p },
        base = await template(),
        errors = [],
        attempted = 0,
        repairs = new Map();
      onProgress('Calcul du trajet rapide de référence…');
      let ref = await reference(from, to, conf);
      if (!ref && lastReferenceError) errors.push('Référence : ' + lastReferenceError);
      let coordinates = ref?.route.coordinates || [
          [from.lat, from.lon],
          [to.lat, to.lon],
        ],
        spine = { coordinates, cumulative: C.cumulative(coordinates) },
        chains = await corridors(from, to, spine, errors, onProgress),
        families = C.routingProfiles(conf),
        seeds = [];
      await workers(chains, async (chain, i) => {
        let pref = families[i % families.length],
          id = null;
        try {
          id = await profileId(C.profileText(base, conf, pref));
        } catch (e) {
          errors.push('Service éco : ' + e.message);
        }
        for (let alternative = 0; alternative < (chain.side === 0 ? 2 : 1); alternative++) {
          try {
            let legs = [];
            for (let j = 1; j < chain.points.length; j++) {
              onProgress(
                'Éco-routage · ' + chain.label + ' · tronçon ' + j + '/' + (chain.points.length - 1),
              );
              attempted++;
              let leg;
              if (id) {
                try {
                  leg = await searchLeg(chain.points[j - 1], chain.points[j], id, alternative);
                } catch (e) {
                  errors.push('BRouter : ' + e.message);
                  id = null;
                }
              }
              if (!leg) {
                onProgress('Secours par départementales · ' + chain.label + ' · tronçon ' + j);
                leg = await fallbackLeg(chain.points[j - 1], chain.points[j], conf);
              }
              legs.push(leg);
            }
            let seed = C.mergeRoutes(legs, chain.label);
            seed.viaPoints = chain.points.map((q) => ({ lat: q.lat, lon: q.lon }));
            seed.provider = legs.some((r) => r.provider?.includes('secours'))
              ? 'Corridors D de secours · Valhalla'
              : 'BRouter + Valhalla + OSM';
            seeds.push(seed);
          } catch (e) {
            errors.push(e.message);
          }
        }
      }).then((results) => results.filter((q) => !q.ok).forEach((q) => errors.push(q.error.message)));
      let signatures = new Set(),
        distinct = seeds.filter((s) => {
          let key = C.encode(s.coordinates);
          if (signatures.has(key)) return false;
          signatures.add(key);
          return true;
        }),
        verified = [],
        done = 0;
      async function recover(seed) {
        let points = seed.viaPoints;
        if (seed.provider?.includes('secours') || !points || points.length < 2)
          throw Error('Le corridor de secours reste non vérifiable');
        let key = JSON.stringify(points);
        if (!repairs.has(key))
          repairs.set(
            key,
            (async () => {
              onProgress('Reconstruction du corridor départemental · ' + seed.label);
              let legs = [];
              for (let j = 1; j < points.length; j++)
                legs.push(await fallbackLeg(points[j - 1], points[j], conf));
              let repaired = C.mergeRoutes(legs, seed.label);
              repaired.provider = 'Corridors D de secours · Valhalla';
              repaired.viaPoints = points;
              return validate(repaired, conf);
            })(),
          );
        return repairs.get(key);
      }
      await workers(distinct, async (seed) => {
        try {
          verified.push(await validate(seed, conf));
        } catch (e) {
          errors.push(e.message);
          try {
            verified.push(await recover(seed));
          } catch (repairError) {
            errors.push(repairError.message);
          }
        }
        onProgress('Contrôle des corridors · ' + ++done + '/' + distinct.length);
      });
      let endpointKey = JSON.stringify([from.lat, from.lon, to.lat, to.lon]),
        compatible = pool
          .filter(
            (q) => q.key === endpointKey && C.allowed(q.route, conf) && C.departmentalPolicy(q.route).ok,
          )
          .map((q) => {
            let r = invalidate({ ...q.route, plan: C.rules(conf) });
            r.energy = C.consumption(r, conf);
            r.seconds = r.energy.seconds;
            return r;
          });
      verified.push(...compatible);
      pool = pool.filter((q) => q.key !== endpointKey);
      pool.push(...C.unique(verified).map((route) => ({ key: endpointKey, route })));
      pool = pool.slice(-20);
      if (!verified.length)
        throw Error(
          'Aucun corridor départemental complet vérifiable. ' +
            (errors.at(-1) || 'Les services sont indisponibles.'),
        );
      let routes = C.comparisonRoutes(C.unique(verified), ref, conf);
      if (!routes.length) throw Error('Comparaison complète indisponible');
      return {
        routes,
        reference: ref,
        errors,
        attempted,
        distinct: distinct.length,
        verified: verified.length,
        reused: compatible.length,
        modelVersion: C.VERSION,
        macroCorridors: chains.length,
        fallback: routes.some((r) => r.provider?.includes('secours')),
      };
    }
    return {
      plan,
      reference,
      roads,
      heights,
      validate,
      anchor,
      corridors,
      searchLeg,
      fallbackLeg,
      lastReferenceError: () => lastReferenceError,
    };
  }
  root.HCPlanner = { create, ROAD_ATTRIBUTES, workers };
  if (typeof module !== 'undefined') module.exports = root.HCPlanner;
})(typeof window !== 'undefined' ? window : globalThis);
