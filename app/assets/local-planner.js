(function (root) {
  'use strict';
  const guidance = root.HCNavPolicy || (typeof require === 'function' ? require('./nav-policy.js') : null);
  const C = root.HC,
    limits = root.HCSpeedLimit || (typeof require === 'function' ? require('./speed-limit.js') : null);
  function physicalKey(p) {
    return JSON.stringify([Number(p.base), Number(p.mass), Number(p.calibrationMass)]);
  }
  function route(data, label, p, mode, seconds) {
    const feature = data.features?.find((f) => f.geometry?.type === 'LineString'),
      prop = feature?.properties,
      raw = feature?.geometry.coordinates;
    if (!raw || raw.length < 2 || raw.some((q) => !Number.isFinite(q[0]) || !Number.isFinite(q[1])))
      throw Error('Géométrie ou altitude locale incomplète');
    const missing = raw.filter((q) => !Number.isFinite(q[2])).length;
    if (missing > Math.min(50, Math.max(2, Math.floor(raw.length * 0.02))) || missing === raw.length)
      throw Error('Géométrie ou altitude locale incomplète');
    // A few vertices at tunnels/bridges can lack DEM. Bound each filled gap to 100m;
    // retain native fuel accounting and disclose interpolated elevation samples.
    const heights = raw.map((q) => q[2]);
    for (let i = 0; i < raw.length; ) {
      if (Number.isFinite(heights[i])) {
        i++;
        continue;
      }
      let j = i;
      while (j < raw.length && !Number.isFinite(heights[j])) j++;
      let a = Math.max(0, i - 1),
        b = Math.min(raw.length - 1, j),
        gap = 0;
      for (let k = a + 1; k <= b; k++)
        gap += C.distance([raw[k - 1][1], raw[k - 1][0]], [raw[k][1], raw[k][0]]);
      if (gap > 100) throw Error('Géométrie ou altitude locale incomplète');
      const left = i > 0 ? heights[i - 1] : heights[j],
        right = j < raw.length ? heights[j] : left;
      let d = 0;
      for (let k = i; k < j; k++) {
        if (k > a) d += C.distance([raw[k - 1][1], raw[k - 1][0]], [raw[k][1], raw[k][0]]);
        heights[k] = left + (right - left) * (gap ? d / gap : 0);
      }
      i = j;
    }

    const coordinates = raw.map((q) => [q[1], q[0]]),
      cumulative = C.cumulative(coordinates),
      km = Number(prop['track-length']) / 1000,
      liters = Number(prop['total-energy']) / 36e6;
    if (!(km > 0) || !(liters >= 0)) throw Error('Estimation locale invalide');
    let distance = 0,
      urbanKm = 0,
      smallKm = 0,
      roughKm = 0,
      toll = false,
      expressway = false,
      signals = 0,
      stops = 0,
      segments = [],
      classes = {},
      tollEvents = [],
      previousTime = 0,
      previousEnergy = 0;
    const header = prop.messages?.[0] || [];
    for (const values of (prop.messages || []).slice(1)) {
      const row = Object.fromEntries(header.map((h, i) => [h, values[i]])),
        tags = row.WayTags || '',
        node = row.NodeTags || '',
        highway = /(?:^| )highway=([^ ]+)/.exec(tags)?.[1] || 'unknown',
        length = Number(row.Distance) / 1000;
      if (!Number.isFinite(length) || length < 0) throw Error('Attributs locaux incomplets');
      const fast = /^(motorway|trunk)(?:_link)?$/.test(highway) || /(?:^| )motorroad=yes(?: |$)/.test(tags),
        urban = /^(residential|living_street)$/.test(highway),
        rough = /^(track|path|footway|cycleway|steps|bridleway)$/.test(highway),
        paid = /(?:^| )toll=yes(?: |$)/.test(tags) || /barrier=toll_booth|highway=toll_gantry/.test(node);
      classes[highway] = (classes[highway] || 0) + length;
      urbanKm += urban ? length : 0;
      smallKm += highway === 'unclassified' || highway === 'service' ? length : 0;
      roughKm += rough ? length : 0;
      expressway ||= fast;
      toll ||= paid;
      if (/barrier=toll_booth|highway=toll_gantry/.test(node)) {
        const point = [Number(row.Latitude) / 1e6, Number(row.Longitude) / 1e6];
        let best = Infinity,
          idx = 0;
        for (let j = 0; j < coordinates.length; j++) {
          const d = C.distance(point, coordinates[j]);
          if (d < best) {
            best = d;
            idx = j;
          }
        }
        tollEvents.push({ distance: cumulative[idx], point });
      }
      signals += /highway=traffic_signals|crossing=traffic_signals/.test(node) ? 1 : 0;
      stops += node.includes('highway=stop') ? 1 : 0;
      const t = Number(row.Time),
        energy = Number(row.Energy);
      segments.push({
        baseSeconds: Number.isFinite(t) ? Math.max(0, t - previousTime) : 0,
        baseLiters: Number.isFinite(energy) ? Math.max(0, energy - previousEnergy) / 36e6 : 0,
        from: distance,
        to: distance + length * 1000,
        km: length,
        roadClass: highway.replace(/_link$/, ''),
        roadRef: /(?:^| )ref=([^ ]+)/.exec(tags)?.[1] || '',
        through: /(?:^| )lanes=(?:2|3|4|5|6)(?: |$)/.test(tags),
        tollTag: /(?:^| )toll=([^ ]+)/.exec(tags)?.[1] || null,
        urban,
        toll: paid,
        expressway: fast,
        rough,
        narrow:
          /(?:^| )lanes=(?:1|1\.5)(?: |$)/.test(tags) &&
          !/(?:^| )oneway=(?:yes|true|1|-1|reversible)(?: |$)/.test(tags) &&
          !/^motorway/.test(highway),
        limit: Number(/(?:^| )maxspeed=(\d+)/.exec(tags)?.[1]) || 0,
      });
      distance += length * 1000;
      if (Number.isFinite(t)) previousTime = t;
      if (Number.isFinite(energy)) previousEnergy = energy;
    }
    if (Math.abs(distance / 1000 - km) > Math.max(0.3, km * 0.03))
      throw Error('Tracé local non vérifié sur toute sa longueur');
    const samples = raw.map((q, i) => ({ distance: cumulative[i], height: heights[i] }));
    let descent = 0;
    for (let i = 1; i < raw.length; i++) descent += Math.max(0, heights[i - 1] - heights[i]);
    const words = {
      1: 'Continue tout droit',
      2: 'Tourne à gauche',
      3: 'Tourne légèrement à gauche',
      4: 'Tourne franchement à gauche',
      5: 'Tourne à droite',
      6: 'Tourne légèrement à droite',
      7: 'Tourne franchement à droite',
      8: 'Garde la gauche',
      9: 'Garde la droite',
      10: 'Fais demi-tour',
      11: 'Fais demi-tour',
      13: 'Prends le rond-point',
      14: 'Prends le rond-point',
      17: 'Prends la sortie à gauche',
      18: 'Prends la sortie à droite',
    };
    const types = {
      1: 8,
      2: 15,
      3: 14,
      4: 16,
      5: 10,
      6: 9,
      7: 11,
      8: 24,
      9: 23,
      10: 12,
      11: 13,
      13: 26,
      14: 27,
      17: 21,
      18: 20,
    };
    let steps = [{ begin: 0, end: 0, type: 8, instruction: 'Suis le tracé.' }];
    for (const h of prop.voicehints || []) {
      if (h[0] >= 0 && h[0] < coordinates.length) {
        let instruction = words[h[1]] || 'Continue sur le tracé';
        if ([13, 14].includes(h[1]) && h[2]) instruction += ', sortie ' + Math.abs(h[2]);
        steps.push({
          begin: h[0],
          end: h[0],
          type: types[h[1]] || 8,
          instruction: instruction + '.',
          length: h[3] / 1000,
          turnAngle: Number.isFinite(h[4]) ? h[4] : null,
          exit: [13, 14].includes(h[1]) && Number.isInteger(h[2]) ? Math.abs(h[2]) : null,
        });
      }
    }
    steps.push({
      begin: coordinates.length - 1,
      end: coordinates.length - 1,
      type: 4,
      instruction: 'Tu es à destination.',
    });
    steps.sort((a, b) => a.begin - b.begin);
    const r = {
      tollEvents,
      speedLimits: limits ? limits.segments(raw, cumulative, prop.messages) : [],
      label,
      mode,
      provider: 'Moteur local · BRouter thermique',
      coordinates,
      cumulative,
      km,
      seconds: seconds || Number(prop['total-time']),
      originalSeconds: seconds || Number(prop['total-time']),
      steps,
      toll,
      highway: expressway,
      ferry: false,
      modelVersion: C.VERSION,
      plan: {
        ...C.rules(p),
        extreme: mode === 'extreme',
        habitual: mode === 'reference',
        cruise: mode === 'compromise' || mode === 'reference' ? 130 : p.extreme ? 70 : 110,
      },
      roads: {
        status: 'ready',
        version: C.VERSION,
        segments,
        km,
        urbanKm,
        smallKm,
        roughKm,
        toll,
        expressway,
        urbanKnown: true,
      },
      elevation: {
        status: 'ready',
        interpolatedSamples: missing,
        version: C.VERSION,
        samples,
        ascent: Number(prop['filtered ascend']),
        descent,
        min: heights.reduce((a, b) => Math.min(a, b), Infinity),
        max: heights.reduce((a, b) => Math.max(a, b), -Infinity),
        source: 'Altitudes RD5 · D+ affiché BRouter',
      },
      nativeFuel: { liters, physicalKey: physicalKey(p), version: C.VERSION },
      diagnostic: {
        classes,
        signals,
        stops,
        modeledAscent: Number(prop['modeled-ascent']),
        displayedAscent: Number(prop['filtered ascend']),
        urbanMethod: 'Classes residential/living_street, sans comptage complet des agglomérations',
        estimate: true,
      },
    };
    if (
      mode === 'extreme' &&
      ((p.noHighways && segments.some((s) => s.roadClass === 'motorway')) || (p.noTolls && toll))
    )
      throw Error('Extremiling rejeté : voie rapide ou péage interdit');
    const tollProvider = root.HCTolls || (typeof require === 'function' ? require('./toll-cost.js') : null);
    r.tollQuote = tollProvider?.quote(r, { vehicleClass: Number(p.tollClass || 1) });
    if (guidance) guidance.apply(r);
    // Outil de radiographie (tools/xray) : reçoit les tags bruts du moteur. Absent dans l'application.
    if (typeof root.HCRouteHook === 'function') root.HCRouteHook(r, prop);
    return r;
  }
  const clamp = (lo, hi, x) => Math.max(lo, Math.min(hi, x));
  function policy(km, { noTolls = false, noHighways = false, budgetMs = 15000 } = {}) {
    if (!Number.isFinite(km) || km < 0 || !Number.isFinite(budgetMs) || budgetMs < 2000)
      throw Error('Invalid adaptive budget or distance');
    const t = clamp(0, 1, (km - 35) / 100),
      long = clamp(0, 1, (km - 300) / 200);
    const ecoTime = 3 + 10 * long;
    // Native model 13 divides L + seconds*timeLph/3600 by its idle-fuel floor.
    // Preserve guidance strength when the objective changes units. Not an optimality proof.
    const ecoH = ((4 + 11 * t + 20 * long) * (0.7 + ecoTime)) / (0.7 + 3);
    return {
      budgetMs,
      km,
      accessRadius: clamp(1200, 4000, 1200 + km * 6),
      spatialBias: 2500 * t,
      fastH: 1 + 0.5 * t + (noTolls || noHighways ? 0.15 : 0),
      balanceH: 4 + 36 * t + 15 * long,
      balanceTime: 8,
      ecoH,
      ecoTime,
      maxExtra: km < 35 ? 6 : km < 150 ? 3 : 1,
      maxCandidates: km < 35 ? 8 : km < 150 ? 6 : 4,
      // Budget de la recherche Rapide, croissant avec la distance à vol d'oiseau (km) : à 6,5 s fixes,
      // Pau → Montpellier (345 km) était coupé sur PC ; un téléphone, ≈ 4 fois plus lent, est coupé
      // bien plus tôt. La relance unique (18 s) reconnaît maintenant aussi l'arrêt par le chien de garde.
      fastCap: clamp(6500, 20000, (noTolls || noHighways ? 9500 : 6500) + km * 25),
      // Relance unique du Rapide après un arrêt faute de temps : sur l'émulateur Android (≈ 4 fois plus
      // lent que le PC), la recherche Pau → Montpellier prend ≈ 30 s ; 18 s fixes la faisaient échouer.
      fastRetry: clamp(18000, 60000, 18000 + km * 100),
      pairReserve: (roadKm) => clamp(650, 2200, roadKm * 3),
      extraEstimate: (firstMs, roadKm) => Math.max(900, firstMs * 0.85) + clamp(650, 2200, roadKm * 3) + 400,
    };
  }
  // Geometry-based hypotheses, never closures or certified toll savings.
  function windows(route, C, { noTolls = false, noHighways = false, attempted = [] } = {}) {
    const total = route.cumulative.at(-1);
    if (total < 20000) return [];
    const access = Math.min(1500, total * 0.08),
      runs = [];
    for (const s of route.roads.segments) {
      if (!s.toll || s.roadClass !== 'motorway' || noTolls || noHighways) continue;
      const r = runs.at(-1);
      if (r && s.from - r.to < 1000) r.to = s.to;
      else runs.push({ from: s.from, to: s.to });
    }
    const useful = runs.filter((r) => r.to - r.from >= 5000),
      out = [];
    // Cover separate paid runs before retrying another point on the same run.
    for (const q of [0.15, 0.35, 0.65])
      for (const [runIndex, r] of useful.entries()) {
        const progress = r.from + (r.to - r.from) * q,
          span = Math.min(80000, Math.max(18000, (r.to - r.from) * 0.7));
        let begin = Math.max(access, r.from - 6000);
        if (progress > begin + span - 4000) begin = progress - span * 0.55;
        let end = Math.min(total - access, begin + span);
        begin = Math.max(access, Math.min(begin, end - 18000));
        if (end - begin < 12000 || progress - begin < 2000 || end - progress < 2000) continue;
        const point = C.pointAt(route, progress);
        if (attempted.some((a) => C.distance(a, point) < 5000)) continue;
        out.push({
          kind: 'paid-run',
          runIndex,
          q,
          progress,
          point,
          cutFromMeters: begin,
          cutToMeters: end,
          nogo: [point[1], point[0], 150].join(','),
        });
      }
    return out;
  }
  function chooseParent(candidates, selection, C, S, profile) {
    const ref = selection.reference,
      refCost = C.costBreakdown(ref.normal, profile);
    const comfort = Math.max(0.1, Math.min(...candidates.map(S.localShare)) + 0.05);
    const intermediates = candidates
      .filter((c) => {
        const price = C.costBreakdown(c.normal, profile);
        return (
          c.normal.roads.segments.some((s) => s.toll) &&
          price.complete &&
          refCost.complete &&
          price.totalEuros <= refCost.totalEuros - 0.25 &&
          S.localShare(c) <= comfort &&
          S.distinct(c, ref)
        );
      })
      .sort(
        (a, b) =>
          C.costBreakdown(a.normal, profile).totalEuros - C.costBreakdown(b.normal, profile).totalEuros,
      );
    // Keep expanding useful intermediate routes even before a full triplet exists.
    return intermediates[0] || selection.cards.find((c) => c.role === 'compromise') || ref;
  }
  // Un seul moteur natif : un seul plan en cours à la fois. Le garder ici permet de l'annuler
  // (nouveau calcul, départ en guidage sur la carte Rapide, changement de lieux).
  let activePlan = null;
  // Candidats du dernier plan normal (tracés évalués, stratégies), pour qu'Extremiling ne refasse
  // pas toute la découverte. Le moteur garde les tracés bruts correspondants (localEnd « keep »).
  let lastNormal = null;
  const REUSE_MS = 10 * 60 * 1000;
  function reuseKey(from, to, p) {
    return JSON.stringify([from.lat, from.lon, to.lat, to.lon, C.rules(p).key, physicalKey(p)]);
  }
  function create(nativeRequest, traffic = null) {
    return {
      /** Arrête le plan en cours : ses recherches facultatives s'arrêtent et le moteur rend la main. */
      cancel() {
        const control = activePlan;
        if (!control || control.killed) return;
        control.killed = true;
        if (!control.session) return;
        try {
          Promise.resolve(nativeRequest('localCancel', { session: control.session })).catch(() => {});
        } catch (_) {}
      },
      async reroute(from, to, profile, habitual, heading, drivingMode, strategy, context = null) {
        if (profile.extreme) {
          const result = await create(nativeRequest, traffic).plan(
              from,
              to,
              { ...profile, _startHeading: heading },
              () => {},
            ),
            out = result.routes[0];
          if (!out) throw Error('Recalcul Extremiling indisponible.');
          return {
            ...out,
            routingStrategy: out.routingStrategy || strategy || null,
            isBaseline: false,
            estimateOnly: true,
            rerouted: true,
          };
        }
        const RP =
            root.HCReroutePolicy || (typeof require === 'function' ? require('./reroute-policy.js') : null),
          compromise = !habitual && drivingMode === 'compromise',
          // Les exclusions (nogo) n'ont servi qu'à découvrir le trajet initial : rejouées depuis une autre
          // position elles imposent des détours ou des demi-tours. Aucun mode ne les garde au recalcul.
          navigationStrategy = compromise
            ? RP.strategy(strategy)
            : strategy
              ? { ...strategy, nogo: '' }
              : strategy;
        const p = { ...C.defaults, ...profile, ...C.rules(profile) },
          speed = habitual ? 130 : p.extreme ? 70 : drivingMode === 'compromise' ? 130 : 110,
          points = from.lon + ',' + from.lat + '|' + to.lon + ',' + to.lat;
        let session;
        try {
          session = (await nativeRequest('localBegin', { from, to, profile: p })).session;
          const common = {
            session,
            points,
            speed,
            avoid: !!p.noHighways,
            toll: !!p.noTolls,
            penalty: 1,
            last: '',
            nogo: navigationStrategy?.kind === 'traffic_mix' ? '' : navigationStrategy?.nogo || '',
            timeWeight: navigationStrategy?.timeWeight ?? (drivingMode === 'compromise' ? 8 : 0),
            tollDisutility: navigationStrategy?.tollDisutility || 0,
          };
          const continuity = compromise ? RP.corridor(context, from, to) : null;
          let continuityError = null;
          async function candidate(nogo, tag, preserve = null) {
            const q = await nativeRequest('localJob', {
              ...common,
              nogo,
              ...(preserve ? { points: preserve.points } : {}),
              op: preserve ? 'corridor' : 'single',
              tag,
              mode: habitual ? 'fast' : drivingMode === 'compromise' ? 'compromise' : 'thermal',
              maxMs: preserve ? 24000 : traffic && traffic.enabled?.() !== false ? 14000 : 18000,
              heading: Number.isFinite(heading) ? heading : null,
            });
            const raw = q.routes?.[0];
            if (!raw) throw Error(q.error || 'Recalcul non terminé dans le délai.');
            const replay = preserve
              ? { routes: q.routes }
              : await nativeRequest('localJob', {
                  ...common,
                  op: 'fixed',
                  tag: tag + '-replay',
                  mode: habitual ? 'fast' : drivingMode === 'compromise' ? 'compromise' : 'thermal',
                  maxMs: 4000,
                  last: raw.name,
                });
            if (preserve && q.evaluation !== 'native-complete-legs')
              throw Error('Évaluation du parcours Compromis indisponible.');
            const checked = replay.routes?.[0];
            if (
              !checked ||
              JSON.stringify(raw.data.features[0].geometry.coordinates) !==
                JSON.stringify(checked.data.features[0].geometry.coordinates)
            )
              throw Error('Évaluation du nouveau trajet indisponible.');
            const out = route(
              checked.data,
              habitual
                ? 'Le plus rapide'
                : p.extreme
                  ? 'Extremiling'
                  : drivingMode === 'compromise'
                    ? 'Compromis'
                    : 'Éco',
              p,
              habitual
                ? 'reference'
                : p.extreme
                  ? 'extreme'
                  : drivingMode === 'compromise'
                    ? 'compromise'
                    : 'eco',
            );
            if (!C.allowed(out, p)) throw Error('Nouveau trajet incompatible avec les options.');
            out.routingStrategy = navigationStrategy || null;
            out.rerouteContinuity = { preserved: !!preserve, anchorCount: preserve?.anchors.length || 0 };
            return out;
          }
          let out;
          if (continuity)
            try {
              out = await candidate('', 'nav-corridor', continuity);
            } catch (e) {
              continuityError = e.message;
            }
          if (!out) out = await candidate(common.nogo, 'nav-route');
          if (traffic) {
            await traffic.refresh([out], 0, 6);
            traffic.apply(out, p);
            const avoids = traffic.avoid(out);
            if (avoids.length)
              try {
                const alternative = await candidate(avoids[0], 'nav-traffic');
                traffic.apply(alternative, p);
                const baseCost = C.costBreakdown(out, p),
                  altCost = C.costBreakdown(alternative, p);
                if (
                  !alternative.traffic?.closedAhead &&
                  (out.traffic?.closedAhead ||
                    (habitual
                      ? alternative.seconds < out.seconds - 30
                      : compromise
                        ? RP.betterTraffic(alternative, out, p)
                        : baseCost.complete &&
                          altCost.complete &&
                          altCost.totalEuros < baseCost.totalEuros - 0.05))
                )
                  out = alternative;
              } catch (_) {}
            if (out.traffic?.closedAhead)
              throw Error(
                'Fermeture signalée sur le trajet. Aucune déviation vérifiée disponible pour le moment.',
              );
          }
          out.routingStrategy = navigationStrategy || null;
          if (compromise) {
            out.selectionRole = 'compromise';
            if (context?.route?.compromiseChoice)
              out.compromiseChoice = {
                ...context.route.compromiseChoice,
                referenceTollEuros: null,
                actualTollRatio: null,
              };
            out.rank = 'orange';
            out.color = '#bf851c';
            out.rerouteContinuity = {
              ...out.rerouteContinuity,
              fallbackReason: continuityError,
              timeWeight: common.timeWeight,
            };
          }
          out.isBaseline = !!habitual;
          out.estimateOnly = true;
          out.rerouted = true;
          return out;
        } finally {
          if (session)
            try {
              await nativeRequest('localEnd', { session });
            } catch (_) {}
        }
      },
      /**
       * @param onPartial facultatif : appelé une fois, dès que la référence Rapide est rejouée,
       *   avec ({ routes: [rapide], reference }) — pour l'afficher sans attendre les recherches Éco.
       */
      async plan(from, to, profile, progress, onPartial = null) {
        const extremeRequested = !!profile.extreme,
          searchProfile = extremeRequested ? { ...profile, extreme: false } : profile;
        const S = root.HCSelector,
          p = { ...C.defaults, ...searchProfile, ...C.rules(searchProfile) },
          id = 'hc',
          BUDGET = extremeRequested ? 150000 : 110000,
          start = performance.now();
        let originalPoints = from.lon + ',' + from.lat + '|' + to.lon + ',' + to.lat,
          points = originalPoints,
          snapping = null,
          result;
        const control = { killed: false, session: null };
        if (activePlan) activePlan.killed = true;
        activePlan = control;
        const key = reuseKey(from, to, p),
          reuse =
            extremeRequested &&
            !Number.isFinite(profile._startHeading) &&
            lastNormal?.key === key &&
            Date.now() - lastNormal.at < REUSE_MS
              ? lastNormal
              : null;
        let kept = null;
        const cfg = policy(C.distance([from.lat, from.lon], [to.lat, to.lon]) / 1000, {
          ...p,
          budgetMs: 90000,
        });
        let discoveryDeadline = start + cfg.budgetMs;
        const routeCache = new Map(),
          data = new Map(),
          names = [],
          jobs = [],
          errors = [],
          seenGeometry = new Map(),
          strategies = new Map();
        let session;
        // Un plan annulé n'a plus de budget : chaque recherche facultative s'arrête d'elle-même.
        const remaining = () => (control.killed ? -1 : BUDGET - (performance.now() - start) - 500);
        function load() {
          const trafficAt = Date.now();
          let pool = [];
          for (const name of [...new Set(names)]) {
            const stem = id + '-' + name,
              raw = data.get(stem),
              a = data.get(stem + '-v' + (p.extreme ? 70 : 110)),
              b = data.get(stem + '-v130');
            if (!raw || !a || !b) continue;
            if (
              [a, b]
                .filter(Boolean)
                .some(
                  (d) =>
                    JSON.stringify(raw.features[0].geometry.coordinates) !==
                    JSON.stringify(d.features[0].geometry.coordinates),
                )
            )
              continue;
            try {
              let cached = routeCache.get(stem);
              if (!cached) {
                const active = route(a, name, p, p.extreme ? 'extreme' : 'eco'),
                  normal = route(b, name, p, 'reference'),
                  balanced = p.extreme
                    ? null
                    : {
                        ...normal,
                        mode: 'compromise',
                        plan: { ...normal.plan, habitual: false, cruise: 130 },
                      };
                cached = { active, normal, balanced };
                routeCache.set(stem, cached);
              }
              const { active, normal, balanced } = cached;
              if (traffic) {
                traffic.apply(active, p, trafficAt);
                traffic.apply(normal, p, trafficAt);
                if (balanced) traffic.apply(balanced, p, trafficAt);
              }
              if (!C.allowed(active, p) || !C.allowed(normal, p)) continue;
              pool.push({
                name,
                active,
                normal,
                balanced,
                L: active.nativeFuel.liters,
                T: active.seconds,
                D: active.km,
                H: active.elevation.ascent,
                U: active.roads.urbanKm,
                S: active.diagnostic.signals + active.diagnostic.stops,
                F: active.roads.segments.reduce((n, s) => n + (s.expressway ? s.km : 0), 0),
              });
            } catch (e) {
              errors.push(e.message);
            }
          }
          return pool;
        }
        async function request(
          op,
          tag,
          mode,
          speed,
          avoid,
          toll,
          penalty,
          maxMs,
          last,
          nogo,
          tollDisutility = 0,
          timeWeight = null,
          extra = {},
        ) {
          timeWeight = timeWeight ?? (mode === 'compromise' ? 8 : 0);
          const ms = Math.floor(Math.min(maxMs, remaining()));
          if (ms < 150) return { status: 'budget', names: [] };
          progress(
            op === 'fixed'
              ? 'Évaluation du carburant et des virages…'
              : mode === 'fast'
                ? 'Recherche de la référence rapide…'
                : 'Recherche de corridors économes…',
          );
          let r;
          try {
            r = await nativeRequest('localJob', {
              session,
              op,
              tag: id + '-' + tag,
              points,
              mode,
              speed,
              avoid: !!avoid,
              toll: !!toll,
              penalty,
              tollDisutility,
              timeWeight,
              maxMs: ms,
              last: last || '',
              nogo: nogo || '',
              ...(Number.isFinite(profile._startHeading) && op !== 'fixed' && op !== 'splice'
                ? { heading: profile._startHeading }
                : {}),
              ...extra,
            });
          } catch (e) {
            // Une recherche facultative qui échoue (délai, mémoire) ne doit pas faire perdre les
            // trajets déjà trouvés. Sans aucun trajet, l'erreur remonte : il n'y a rien à montrer.
            if (!data.size) throw e;
            errors.push(e.message || 'Calcul incomplet');
            jobs.push({ tag, op, status: 'failed', ms: 0 });
            return { status: 'error', error: e.message, routes: [], names: [] };
          }
          if (r.status === 'cancelled') control.killed = true;
          const fullnames = [];
          for (const value of r.routes || []) {
            data.set(value.name, value.data);
            fullnames.push(value.name);
          }
          if (op !== 'fixed')
            for (const n of fullnames)
              strategies.set(n.slice(id.length + 1), {
                nogo: nogo || '',
                timeWeight: mode === 'fast' ? 0 : timeWeight,
                tollDisutility,
                kind: tag.startsWith('traffic')
                  ? 'traffic_mix'
                  : op === 'splice'
                    ? 'local_mix'
                    : nogo
                      ? 'segment_mix'
                      : tollDisutility
                        ? 'price_mix'
                        : 'normal',
              });
          jobs.push({ tag, op, status: r.status, ms: r.ms });
          if (r.status === 'error') errors.push(r.error || 'Calcul incomplet');
          return { ...r, names: fullnames };
        }
        async function evaluate(candidates) {
          for (const fullname of candidates) {
            const name = fullname.slice(id.length + 1),
              geometry = JSON.stringify(data.get(fullname)?.features[0].geometry.coordinates);
            if (seenGeometry.has(geometry)) {
              jobs.at(-1).duplicateOf = seenGeometry.get(geometry);
              continue;
            }
            seenGeometry.set(geometry, name);
            for (const speed of [p.extreme ? 70 : 110, 130]) {
              if (remaining() < 150) break;
              await request(
                'fixed',
                name + '-v' + speed,
                speed === 130 ? 'fast' : 'thermal',
                speed,
                p.noHighways || name === 'extreme',
                p.noTolls || name === 'extreme',
                1,
                Math.min(3000, remaining()),
                fullname,
              );
            }
            if (data.has(fullname + '-v' + (p.extreme ? 70 : 110)) && data.has(fullname + '-v130'))
              names.push(name);
          }
          return S.select(load(), p);
        }
        try {
          const opened = await nativeRequest('localBegin', {
            from,
            to,
            profile: p,
            ...(reuse ? { reuse: reuse.session } : {}),
          });
          session = control.session = opened.session;
          if (control.killed) throw cancelledError();
          // Le moteur n'a pas pu reprendre les tracés (autre calcul entre-temps) : découverte complète.
          const reused = reuse && opened.reused === reuse.names.length ? reuse : null;
          if (reused) {
            progress('Reprise des itinéraires déjà trouvés…');
            for (const [k, v] of reused.data) data.set(k, v);
            for (const [k, v] of reused.strategies) strategies.set(k, v);
            names.push(...reused.names);
            points = reused.points;
            snapping = reused.snapping;
            result = S.select(load(), p);
          } else {
            let q = await request(
              'single',
              'fast',
              'fast',
              130,
              p.noHighways,
              p.noTolls,
              1,
              p.extreme ? Math.min(18000, BUDGET * 0.2) : cfg.fastCap,
              '',
              '',
              0,
              0,
              p.extreme ? {} : { scout: true, heuristic: cfg.fastH },
            );
            // One bounded retry of a failed reference search, never a journey-duration cap.
            if (!q.names.length && /timeout|terminated|killed|watchdog/i.test(q.error || '') && remaining() > 25000)
              q = await request(
                'single',
                'fast',
                'fast',
                130,
                p.noHighways,
                p.noTolls,
                1,
                Math.min(cfg.fastRetry, remaining() - 10000),
                '',
                '',
                0,
                0,
                p.extreme ? {} : { scout: true, heuristic: cfg.fastH },
              );
            result = await evaluate(q.names);
            if (onPartial && result.reference && !extremeRequested)
              try {
                const fast = { ...result.reference.normal, isBaseline: true };
                onPartial({
                  routes: [
                    {
                      ...fast,
                      label: 'Le plus rapide',
                      selectionVersion: C.VERSION,
                      selectionRole: 'fast',
                      selectionName: result.reference.name,
                      estimateOnly: true,
                      partial: true,
                    },
                  ],
                  reference: { route: fast, planKey: C.rules(profile).key, version: C.VERSION },
                });
              } catch (_) {
                // L'affichage partiel est un confort : il ne doit jamais interrompre le calcul.
              }
            if (traffic && load().length) {
              progress('Mesures de trafic sur les corridors…');
              await traffic.refresh(
                load().map((c) => c.normal),
                0,
                6,
              );
              result = S.select(load(), p);
            }
            if (!q.names.length && q.error?.includes('island') && remaining() > 6000) {
              const original = originalPoints.split('|').map((s) => s.split(',').map(Number)),
                [lon, lat] = original[1];
              const scales = [111320 * Math.cos((lat * Math.PI) / 180), 111320];
              let attempts = 0,
                bestTargetProbe = null;
              // Destination dans une zone piétonne (centre de Montpellier) : chercher un accès voiture
              // en anneaux de plus en plus larges, jusqu'à 500 m. Un essai qui n'est pas un îlot reçoit
              // le budget normal du Rapide : à 4 s fixes, un long trajet était coupé avant d'aboutir.
              const rings = [];
              for (const r of [80, 160, 320, 500])
                for (const [e, n] of [
                  [1, 0],
                  [-1, 0],
                  [0, 1],
                  [0, -1],
                  [0.7, 0.7],
                  [-0.7, -0.7],
                  [0.7, -0.7],
                  [-0.7, 0.7],
                ])
                  if (r <= 160 || Math.abs(e) !== 0.7) rings.push([e * r, n * r]);
              const probeMs = () => Math.min(Math.max(4000, cfg.fastCap), remaining() * 0.3);
              for (const [east, north] of rings) {
                if (remaining() < 4000 || control.killed) break;
                attempts++;
                points =
                  original[0].join(',') + '|' + (lon + east / scales[0]) + ',' + (lat + north / scales[1]);
                const t = await request(
                  'single',
                  'fastSnap' + attempts,
                  'fast',
                  130,
                  p.noHighways,
                  p.noTolls,
                  1,
                  probeMs(),
                  '',
                );
                if (t.error?.includes('no track found') && !bestTargetProbe) bestTargetProbe = points;
                // Pas un îlot, seulement coupé faute de temps : ce point est accessible, on le relance une
                // fois avec le budget long plutôt que d'essayer d'autres points voisins.
                if (!t.names.length && /timeout|terminated|killed|watchdog/i.test(t.error || '') && remaining() > 15000) {
                  attempts++;
                  const longer = await request(
                    'single',
                    'fastSnap' + attempts,
                    'fast',
                    130,
                    p.noHighways,
                    p.noTolls,
                    1,
                    Math.min(cfg.fastRetry, remaining() - 10000),
                    '',
                  );
                  t.names = longer.names;
                  t.error = longer.error;
                }
                if (t.names.length) {
                  const f = data.get(t.names[0]).features[0],
                    end = f.geometry.coordinates.at(-1),
                    metres = C.distance([lat, lon], [end[1], end[0]]);
                  if (metres <= 600) {
                    snapping = {
                      requested: [lat, lon],
                      roadArrival: [end[1], end[0]],
                      metres,
                      attempts,
                      explicitNearbyCarArrival: true,
                    };
                    result = await evaluate(t.names);
                    break;
                  }
                }
              }
              if (!snapping && bestTargetProbe) {
                const target = bestTargetProbe.split('|')[1];
                const scalesA = [111320 * Math.cos((original[0][1] * Math.PI) / 180), 111320];
                for (const [east, north] of [
                  [80, 0],
                  [-80, 0],
                  [0, 80],
                  [0, -80],
                  [120, 80],
                  [-120, -80],
                ]) {
                  if (remaining() < 4000 || control.killed) break;
                  attempts++;
                  points =
                    original[0][0] +
                    east / scalesA[0] +
                    ',' +
                    (original[0][1] + north / scalesA[1]) +
                    '|' +
                    target;
                  const t = await request(
                    'single',
                    'fastSnap' + attempts,
                    'fast',
                    130,
                    p.noHighways,
                    p.noTolls,
                    1,
                    probeMs(),
                    '',
                  );
                  if (t.names.length) {
                    const f = data.get(t.names[0]).features[0],
                      start = f.geometry.coordinates[0],
                      end = f.geometry.coordinates.at(-1),
                      a = C.distance([original[0][1], original[0][0]], [start[1], start[0]]),
                      b = C.distance([lat, lon], [end[1], end[0]]);
                    if (a <= 600 && b <= 600) {
                      snapping = {
                        origin: {
                          requested: [original[0][1], original[0][0]],
                          roadArrival: [start[1], start[0]],
                          metres: a,
                        },
                        destination: { requested: [lat, lon], roadArrival: [end[1], end[0]], metres: b },
                        attempts,
                        explicitNearbyCarArrival: true,
                      };
                      result = await evaluate(t.names);
                      break;
                    }
                  }
                }
              }
              if (!snapping) points = originalPoints;
            }
            const mixed =
                root.HCMixSeeds || (typeof require === 'function' ? require('./mix-seeds.js') : null),
              seedRoute = result.reference?.normal || load()[0]?.normal,
              mixSeeds =
                !p.extreme && !p.noTolls && !p.noHighways && seedRoute ? mixed.seeds(seedRoute, 5) : [];
            if (traffic && seedRoute && remaining() > 14000) {
              const bypass = traffic.avoid(seedRoute)[0];
              if (bypass) {
                q = await request(
                  'single',
                  'trafficFirst',
                  'fast',
                  130,
                  p.noHighways,
                  p.noTolls,
                  1,
                  Math.min(10000, remaining() - 4000),
                  '',
                  bypass,
                );
                result = await evaluate(q.names);
              }
            }
            if (!p.extreme && result.reference) {
              // Give candidate discovery a bounded phone budget; traffic keeps its own reserve.
              const left = () => Math.min(remaining(), discoveryDeadline - performance.now());
              const referenceKm = result.reference.normal.km,
                referenceMs = jobs[0]?.ms || 1000;
              async function discover(tag, mode, extra = {}) {
                const reserve = cfg.pairReserve(referenceKm) + 400;
                if (left() < reserve + 200) return;
                const {
                  op = 'single',
                  last = '',
                  nogo = '',
                  timeWeight = 0,
                  tollDisutility = 0,
                  toll = p.noTolls,
                  maxMs = 6500,
                  ...search
                } = extra;
                const q = await request(
                  op,
                  tag,
                  mode,
                  130,
                  p.noHighways,
                  toll,
                  1,
                  Math.min(maxMs, left() - reserve),
                  last,
                  nogo,
                  tollDisutility,
                  timeWeight,
                  {
                    scout: true,
                    heuristic: mode === 'fast' ? cfg.fastH : mode === 'thermal' ? cfg.ecoH : cfg.balanceH,
                    spatialBias: mode === 'fast' ? 0 : cfg.spatialBias,
                    accessRadius: cfg.accessRadius,
                    ...search,
                  },
                );
                result = await evaluate(q.names);
              }
              await discover('economy', 'thermal', {
                heuristic: cfg.ecoH,
                timeWeight: cfg.ecoTime,
                maxMs: 8500,
              });
              const enough = () => left() > cfg.extraEstimate(referenceMs, referenceKm);
              if (enough())
                await discover('balance', 'compromise', {
                  timeWeight: cfg.balanceTime,
                  tollDisutility: p.noTolls ? 0 : 0.03,
                  maxMs: 18000,
                });
              const eco = result.cards.find((c) => c.role === 'economy');
              if (
                !p.noTolls &&
                (!eco || eco.active.roads.segments.some((s) => s.toll)) &&
                result.reference.normal.roads.segments.some((s) => s.toll) &&
                enough()
              )
                await discover('freeFast', 'fast', { toll: true, maxMs: 18000 });
              if (mixSeeds.length && enough())
                await discover('sectionMix0', 'fast', { nogo: mixSeeds[0].nogo, heuristic: 1, maxMs: 18000 });
              if (enough())
                await discover('lowerCostBalance', 'compromise', {
                  timeWeight: 4,
                  tollDisutility: p.noTolls ? 0 : 0.03,
                  maxMs: 18000,
                });
              // Try separate paid sections, not only the single most expensive bypass.
              for (let i = 1; i < Math.min(3, mixSeeds.length) && enough(); i++)
                if (!result.cards.some((c) => c.role === 'compromise'))
                  await discover('sectionMix' + i, 'fast', {
                    nogo: mixSeeds[i].nogo,
                    heuristic: 1,
                    maxMs: 12000,
                  });
              if (!p.noTolls && !result.cards.some((c) => c.role === 'compromise') && enough())
                await discover('priceFrontier', 'compromise', {
                  timeWeight: 8,
                  tollDisutility: 0.08,
                  maxMs: 12000,
                });
              const attempted = [];
              for (let i = 0; result.reference; i++) {
                const pool = load(),
                  parent = chooseParent(pool, result, C, S, p),
                  w = windows(parent.normal, C, { ...p, attempted })[0];
                if (!w || left() < cfg.pairReserve(referenceKm) + 1300) break;
                attempted.push(w.point);
                await discover('local' + i, 'compromise', {
                  op: 'splice',
                  last: id + '-' + parent.name,
                  cutFromMeters: w.cutFromMeters,
                  cutToMeters: w.cutToMeters,
                  nogo: w.nogo,
                  maxMs: 12000,
                });
              }

              // In towns the motorway bypass search has no windows. Ask the native engine
              // for genuine alternate paths, then avoid one interior segment if needed.
              if (result.cards.length < 3 && enough())
                await discover('diversePool', 'fast', { op: 'pool', last: '2', maxMs: 16000 });
              for (const [i, fraction] of [0.35, 0.6, 0.8].entries()) {
                if (result.cards.length >= 3 || !enough()) break;
                const route = result.reference.normal,
                  total = route.cumulative.at(-1),
                  d = total * fraction;
                if (d < 250 || total - d < 250) continue;
                const point = C.pointAt(route, d),
                  radius = referenceKm < 15 ? 35 : 100;
                await discover('alternative' + i, 'fast', {
                  nogo: [point[1], point[0], radius].join(','),
                  heuristic: 1,
                  maxMs: 10000,
                });
              }
            } else if (p.extreme) {
              if (!p.extreme && !p.noTolls && remaining() > 15000) {
                q = await request(
                  'single',
                  'freeFast',
                  'fast',
                  130,
                  p.noHighways,
                  true,
                  1,
                  Math.min(16000, remaining() * 0.2),
                  '',
                );
                result = await evaluate(q.names);
              }
              if (!p.extreme && seedRoute?.km < 35 && remaining() > 8000) {
                q = await request(
                  'single',
                  'urbanBalance',
                  'compromise',
                  130,
                  p.noHighways,
                  p.noTolls,
                  1,
                  Math.min(8000, remaining() * 0.2),
                  '',
                  '',
                  0,
                  2,
                );
                result = await evaluate(q.names);
              }
              // Force a bypass of selected paid sections between real interchanges. These
              // are candidate-generation constraints, never claimed road closures.
              for (let i = 0; i < Math.min(3, mixSeeds.length) && remaining() > 20000; i++) {
                const seed = mixSeeds[i];
                q = await request(
                  'single',
                  'sectionMix' + i,
                  'fast',
                  130,
                  false,
                  false,
                  1,
                  Math.min(14000, remaining() * 0.2),
                  '',
                  seed.nogo,
                );
                result = await evaluate(q.names);
              }
              if (!p.extreme && remaining() > 18000) {
                q = await request(
                  'single',
                  'economyMix',
                  'compromise',
                  130,
                  p.noHighways,
                  p.noTolls,
                  1,
                  Math.min(14000, remaining() * 0.22),
                  '',
                  '',
                  p.noTolls ? 0 : 0.08,
                  4,
                );
                result = await evaluate(q.names);
              }
              if (!p.extreme && remaining() > 18000) {
                q = await request(
                  'single',
                  'nearMix',
                  'compromise',
                  130,
                  p.noHighways,
                  p.noTolls,
                  1,
                  Math.min(12000, remaining() * 0.22),
                  '',
                  '',
                  p.noTolls ? 0 : 0.03,
                  8,
                );
                result = await evaluate(q.names);
              }
              if (mixSeeds.length > 3 && remaining() > 24000) {
                q = await request(
                  'single',
                  'combinedMix',
                  'fast',
                  130,
                  false,
                  false,
                  1,
                  Math.min(14000, remaining() * 0.25),
                  '',
                  mixSeeds[0].nogo + ';' + mixSeeds[3].nogo,
                );
                result = await evaluate(q.names);
              }
              if (remaining() > 9000) {
                q = await request(
                  'pool',
                  'pool1',
                  'thermal',
                  p.extreme ? 70 : 110,
                  p.noHighways,
                  p.noTolls,
                  p.noHighways ? 1 : 2,
                  Math.min(25000, remaining() - 4500),
                  '2',
                );
                result = await evaluate(q.names);
              }
              // Explore extra sections only if there are not yet three distinct useful paths.
              if (!result.complete)
                for (let i = 3; i < mixSeeds.length && remaining() > 12000; i++) {
                  q = await request(
                    'single',
                    'sectionMix' + i,
                    'fast',
                    130,
                    false,
                    false,
                    1,
                    Math.min(11000, remaining() - 4000),
                    '',
                    mixSeeds[i].nogo,
                  );
                  result = await evaluate(q.names);
                }
              if (!result.complete && !p.extreme && remaining() > 10000) {
                q = await request(
                  'single',
                  'priceFrontier',
                  'compromise',
                  130,
                  p.noHighways,
                  p.noTolls,
                  1,
                  Math.min(12000, remaining() - 3000),
                  '',
                  '',
                  p.noTolls ? 0 : 0.16,
                  8,
                );
                result = await evaluate(q.names);
              }
            }

            if (traffic && load().length) {
              progress('Actualisation du trafic des variantes…');
              await traffic.refresh(
                load()
                  .slice(0, 4)
                  .map((c) => c.normal),
                0,
                6,
              );
              result = S.select(load(), p);
              const congested = load()
                .map((c) => c.normal)
                .sort((a, b) => (b.traffic?.delaySeconds || 0) - (a.traffic?.delaySeconds || 0))[0];
              const avoids = congested ? traffic.avoid(congested) : [];
              for (let i = 0; i < Math.min(2, avoids.length) && remaining() > 9000; i++) {
                q = await request(
                  'single',
                  'trafficMix' + i,
                  i ? 'compromise' : 'fast',
                  130,
                  p.noHighways,
                  p.noTolls,
                  1,
                  Math.min(13000, remaining() - 4000),
                  '',
                  avoids[i],
                  0,
                  i ? 4 : 0,
                );
                result = await evaluate(q.names);
              }
            }
          }
          result = S.select(load(), p);
          if (!result.cards.length)
            throw Error('Aucun trajet complet compatible avec les options. ' + (errors.at(-1) || ''));
          let routes = result.cards.map((c) => {
            const r = { ...(c.role === 'fast' ? c.normal : c.active) };
            r.label =
              c.role === 'fast'
                ? 'Le plus rapide'
                : c.role === 'economy'
                  ? p.extreme
                    ? 'Extremiling'
                    : 'Éco'
                  : c.role === 'variant'
                    ? 'Variante'
                    : 'Compromis';
            r.isBaseline = c.role === 'fast';
            r.selectionVersion = C.VERSION;
            r.selectionRole = c.role;
            r.selectionName = c.name;
            r.selectionReasons = c.reason;
            r.savingsComponents = c.savings;
            r.timeTradeoff = c.timeTradeoff || null;
            r.routingStrategy =
              r.routingStrategy?.kind === 'compromise_choice'
                ? r.routingStrategy
                : strategies.get(c.name) || null;
            r.routingMix = {
              motorwayKm: r.roads.segments.reduce((n, s) => n + (s.roadClass === 'motorway' ? s.km : 0), 0),
              freeFastKm: r.roads.segments.reduce(
                (n, s) => n + (!s.toll && /^(motorway|trunk)$/.test(s.roadClass) ? s.km : 0),
                0,
              ),
              mainRoadKm: r.roads.segments.reduce(
                (n, s) => n + (/^(primary|secondary|tertiary)$/.test(s.roadClass) ? s.km : 0),
                0,
              ),
            };
            r.estimateOnly = true;
            r.sharedGeometry = !!c.sharedGeometry;
            return r;
          });
          const reference = result.reference
            ? {
                route: { ...result.reference.normal, isBaseline: true },
                planKey: C.rules(profile).key,
                version: C.VERSION,
                label: p.noHighways ? 'Le plus rapide sans autoroute' : 'Le plus rapide · options respectées',
              }
            : null;
          let extremeDiagnostic = null;
          if (extremeRequested) {
            const X =
                root.HCExtreme || (typeof require === 'function' ? require('./extreme-optimizer.js') : null),
              pool = load();
            const eco =
              result.cards.find((c) => c.role === 'economy')?.active ||
              X.cheapest(
                pool.map((c) => c.active),
                p,
              );
            if (!eco) throw Error('Aucune base Éco complète pour Extremiling.');
            // Every already evaluated Eco corridor remains eligible; adaptive replay
            // timing must never hide a cheaper known solution.
            // Le chemin de Rapide roulé plus lentement n'est pas un itinéraire Extremiling : ce serait
            // un doublon de la carte Rapide. Le tracé de la base Éco, lui, reste toujours éligible
            // (y compris quand il n'existe qu'une seule route).
            const fastRoute = result.reference?.normal,
              same = (a, b) => !S.distinct({ active: a }, { active: b }),
              offFast = (r) => !fastRoute || !same(r, fastRoute) || same(r, eco);
            const options = [eco, ...pool.map((c) => c.active).filter(offFast)],
              evaluated = [],
              replayed = new Set();
            async function replayExtreme(fullname, name) {
              if (!data.has(fullname) || remaining() < 250) return;
              const geometry = JSON.stringify(data.get(fullname).features[0].geometry.coordinates);
              if (replayed.has(geometry)) return;
              replayed.add(geometry);
              const tag = name + '-extreme';
              await request(
                'fixed',
                tag,
                'thermal',
                70,
                p.noHighways,
                p.noTolls,
                1,
                Math.min(4500, remaining()),
                fullname,
                '',
                0,
                0,
                { drivingPolicy: 2 },
              );
              const raw = data.get(id + '-' + tag);
              if (!raw) return;
              if (
                JSON.stringify(data.get(fullname).features[0].geometry.coordinates) !==
                JSON.stringify(raw.features[0].geometry.coordinates)
              )
                return;
              try {
                const r = route(raw, 'Extremiling', p, 'extreme');
                if (!C.allowed(r, p) || !offFast(r)) return;
                if (traffic) traffic.apply(r, p);
                r.routingStrategy = { ...(strategies.get(name) || {}), drivingPolicy: 2 };
                options.push(r);
                evaluated.push({
                  name,
                  seconds: r.seconds,
                  km: r.km,
                  liters: r.nativeFuel.liters,
                  cost: C.costBreakdown(r, p),
                });
              } catch (e) {
                errors.push(e.message);
              }
            }
            const seeds = X.seeds(
              pool.map((c) => c.active),
              eco,
              p,
            ).map((r) => pool.find((c) => c.active === r));
            for (const c of seeds.slice(0, 3)) await replayExtreme(id + '-' + c.name, c.name);
            if (remaining() > 5500) {
              const q = await request(
                'single',
                'extremeSearch',
                'thermal',
                70,
                p.noHighways,
                p.noTolls,
                1,
                Math.min(16000, remaining() - 4500),
                '',
                '',
                0,
                0,
                {
                  drivingPolicy: 2,
                  scout: true,
                  heuristic: Math.max(1, (cfg.ecoH * 0.7) / (0.7 + cfg.ecoTime)),
                  spatialBias: cfg.spatialBias,
                  accessRadius: cfg.accessRadius,
                },
              );
              for (const fullname of q.names) await replayExtreme(fullname, fullname.slice(id.length + 1));
            }
            if (!p.noTolls && remaining() > 5500) {
              const q = await request(
                'single',
                'extremeFree',
                'thermal',
                70,
                p.noHighways,
                true,
                1,
                Math.min(16000, remaining() - 4500),
                '',
                '',
                0,
                0,
                {
                  drivingPolicy: 2,
                  scout: true,
                  heuristic: Math.max(1, (cfg.ecoH * 0.7) / (0.7 + cfg.ecoTime)),
                  spatialBias: cfg.spatialBias,
                  accessRadius: cfg.accessRadius,
                },
              );
              for (const fullname of q.names) await replayExtreme(fullname, fullname.slice(id.length + 1));
            }
            // Between the unrestricted and toll-free extremes, explore partial paid
            // corridors. These are discovery weights, never displayed toll estimates.
            if (!p.noTolls) {
              for (const [i, tollDisutility] of [0.04, 0.12].entries()) {
                if (remaining() < 6500) break;
                const q = await request(
                  'single',
                  'extremeHybrid' + i,
                  'thermal',
                  70,
                  p.noHighways,
                  false,
                  1,
                  Math.min(12000, remaining() - 4500),
                  '',
                  '',
                  tollDisutility,
                  0,
                  {
                    drivingPolicy: 2,
                    scout: true,
                    heuristic: Math.max(1, (cfg.ecoH * 0.7) / (0.7 + cfg.ecoTime)),
                    spatialBias: cfg.spatialBias,
                    accessRadius: cfg.accessRadius,
                  },
                );
                for (const fullname of q.names) await replayExtreme(fullname, fullname.slice(id.length + 1));
              }
            }
            for (const c of seeds.slice(3)) {
              if (remaining() < 1000) break;
              await replayExtreme(id + '-' + c.name, c.name);
            }
            const selected = X.choose(options, eco, p);
            const r = {
              ...selected.route,
              label: 'Extremiling',
              selectionVersion: C.VERSION,
              selectionRole: 'economy',
              isBaseline: false,
              selectionName: 'extremiling',
              selectionReasons: [
                selected.fallback ? 'eco-retained-no-verified-improvement' : 'verified-lower-total-cost',
              ],
              extremiling: selected.diagnostic,
              estimateOnly: true,
            };
            r.routingMix = {
              motorwayKm: r.roads.segments.reduce((n, s) => n + (s.roadClass === 'motorway' ? s.km : 0), 0),
              freeFastKm: r.roads.segments.reduce(
                (n, s) => n + (!s.toll && /^(motorway|trunk)$/.test(s.roadClass) ? s.km : 0),
                0,
              ),
              mainRoadKm: r.roads.segments.reduce(
                (n, s) => n + (/^(primary|secondary|tertiary)$/.test(s.roadClass) ? s.km : 0),
                0,
              ),
            };
            routes = [r];
            extremeDiagnostic = {
              ...selected.diagnostic,
              evaluated,
              knownCorridors: pool.length,
              distinctReplaySeeds: seeds.length,
              adaptiveReplays: replayed.size,
            };
          }
          if (control.killed) throw cancelledError();
          if (!extremeRequested && !Number.isFinite(profile._startHeading)) {
            const keepNames = load().map((c) => c.name),
              stems = keepNames.map((n) => id + '-' + n);
            kept = {
              key,
              at: Date.now(),
              session,
              names: keepNames,
              points,
              snapping,
              strategies: [...strategies].filter(([n]) => keepNames.includes(n)),
              data: [...data].filter(([k]) => stems.some((stem) => k === stem || k.startsWith(stem + '-v'))),
            };
          }
          routes = C.comparisonRoutes(routes, reference, p);
          return {
            routes,
            reference,
            compromiseOptions: extremeRequested ? [] : result.compromiseOptions || [],
            errors: result.complete ? [] : errors,
            diagnostics: {
              extremiling: extremeDiagnostic,
              candidateSummary: load().map((c) => ({
                name: c.name,
                km: c.normal.km,
                normalSeconds: c.normal.seconds,
                ecoSeconds: c.active.seconds,
                normalCost: C.costBreakdown(c.normal, p),
                ecoCost: C.costBreakdown(c.active, p),
                localShare: S.localShare(c),
                motorwayKm: c.normal.roads.segments
                  .filter((s) => s.roadClass === 'motorway')
                  .reduce((sum, s) => sum + s.km, 0),
              })),
              adaptiveCorridors: !p.extreme,
              discoveryBudgetMs: p.extreme ? null : cfg.budgetMs,
              approximateCandidateSearch: true,
              jobs,
              errors,
              snapping,
              traffic: traffic ? { status: traffic.getStatus(), sampled: true, forecast: false } : null,
              complete: result.complete,
              closeEconomyCandidates: result.closeEconomyCandidates,
            },
            elapsedMs: performance.now() - start,
            modelVersion: C.VERSION,
          };
        } catch (e) {
          // Un plan annulé échoue souvent faute de trajet : ce n'est pas une erreur à montrer.
          throw control.killed ? cancelledError() : e;
        } finally {
          if (session)
            try {
              const end = await nativeRequest('localEnd', {
                session,
                ...(kept ? { keep: kept.names.map((n) => id + '-' + n) } : {}),
              });
              if (kept && end?.kept === kept.names.length) lastNormal = kept;
            } catch (_) {}
          if (activePlan === control) activePlan = null;
          data.clear();
          routeCache.clear();
        }
      },
    };
  }
  function cancelledError() {
    const e = Error('Calcul annulé');
    e.cancelled = true;
    return e;
  }
  root.HCLocalPlanner = { create, route, physicalKey, windows };
  if (typeof module !== 'undefined') module.exports = root.HCLocalPlanner;
})(typeof window !== 'undefined' ? window : globalThis);
