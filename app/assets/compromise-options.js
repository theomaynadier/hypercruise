(function (root) {
  'use strict';
  const C = root.HC;
  const targets = [
    { id: 'economy', label: 'Moins de péages', ratio: 0.25, timeWeight: 4, tollDisutility: 0.12 },
    { id: 'balanced', label: 'Équilibré', ratio: 0.5, timeWeight: 8, tollDisutility: 0.06 },
    { id: 'fast', label: 'Moins de détour', ratio: 0.75, timeWeight: 12, tollDisutility: 0.03 },
  ];
  function hierarchy(routes, p) {
    const axes = root.HCMainAxes || (typeof require === 'function' ? require('./main-axes.js') : null);
    return axes.filter(routes, p);
  }
  function price(r, p) {
    const q = C.costBreakdown(r, p);
    return { complete: q.complete, total: q.totalEuros, toll: q.tollEuros };
  }
  function choices(routes, fast, eco, p, tools) {
    if (!fast || !eco) return [];
    const F = price(fast, p),
      E = price(eco, p);
    if (!F.complete || !E.complete) return [];
    const distinct = tools.distinct,
      local = tools.localShare,
      allowed = (r) => C.allowed(r, p) && !r.traffic?.closedAhead;
    // Compare all paths under the same road preference, including both anchors.
    const major = hierarchy([fast, eco, ...routes.filter(allowed)], p);
    const comfort = Math.max(0.1, Math.min(...major.map(local)) + 0.05);
    let pool = routes
      .filter((r) => major.includes(r) && allowed(r) && local(r) <= comfort)
      .map((r) => ({ route: r, cost: price(r, p) }))
      .filter(
        (q) =>
          q.cost.complete &&
          q.cost.total <= F.total - 0.25 + 1e-9 &&
          q.cost.total >= E.total + 0.25 - 1e-9 &&
          q.route.seconds >= fast.seconds - 1 &&
          q.route.seconds < eco.seconds &&
          distinct(q.route, fast) &&
          distinct(q.route, eco),
      );
    pool.sort((a, b) => a.route.seconds - b.route.seconds || a.cost.total - b.cost.total);
    // A more expensive AND slower alternative is not another useful Compromis.
    pool = pool.filter(
      (b) =>
        !pool.some(
          (a) =>
            a !== b &&
            a.route.seconds <= b.route.seconds &&
            a.cost.total <= b.cost.total &&
            (a.route.seconds < b.route.seconds || a.cost.total < b.cost.total),
        ),
    );
    const unique = [];
    for (const q of pool) if (unique.every((a) => distinct(a.route, q.route))) unique.push(q);
    const normalized = (q) => ({
      t: Math.max(0, (q.route.seconds - fast.seconds) / Math.max(1, eco.seconds - fast.seconds)),
      c: Math.max(0, (q.cost.total - E.total) / Math.max(0.01, F.total - E.total)),
    });
    const score = (q, target) => {
      const n = normalized(q);
      // Half the tolls is a guide, not a reason to abandon the time/cost middle.
      if (target.id === 'balanced')
        return (
          Math.max(n.t, n.c) +
          0.1 * (n.t + n.c) +
          (F.toll > 0 ? 0.55 * Math.abs(q.cost.toll / F.toll - 0.5) : 0)
        );
      return F.toll > 0
        ? Math.abs(q.cost.toll / F.toll - target.ratio) + 0.3 * n.t + 0.12 * n.c
        : Math.abs(n.c - target.ratio) + 0.35 * Math.abs(n.t - (1 - target.ratio));
    };
    const used = new Set(),
      selected = [];
    // Give the recommended half-toll balance first choice, then seek both sides.
    for (const target of [targets[1], targets[0], targets[2]]) {
      const recommended = selected.find((x) => x.target.id === 'balanced')?.q;
      const available = unique.filter((q) => {
        if (used.has(q)) return false;
        if (target.id === 'balanced') {
          const n = normalized(q);
          return (
            n.t < 0.75 &&
            n.c < 0.75 &&
            (F.toll > 0
              ? q.cost.toll / F.toll > 0.25 && q.cost.toll / F.toll < 0.75
              : n.c > 0.25 && n.c < 0.75)
          );
        }
        if (!recommended) {
          const n = normalized(q);
          return target.id === 'economy'
            ? n.t >= 0.75 || (F.toll > 0 ? q.cost.toll / F.toll <= 0.25 : n.c <= 0.25)
            : n.t < 0.75 && (F.toll > 0 ? q.cost.toll / F.toll >= 0.75 : n.c >= 0.75);
        }
        if (target.id === 'economy')
          return F.toll > 0
            ? q.cost.toll < recommended.cost.toll - 0.01
            : q.cost.total < recommended.cost.total - 0.05;
        return target.id !== 'fast' || q.route.seconds < recommended.route.seconds - 1;
      });
      if (!available.length) continue;
      const q = available.sort(
        (a, b) =>
          score(a, target) - score(b, target) ||
          a.route.seconds - b.route.seconds ||
          a.cost.total - b.cost.total,
      )[0];
      used.add(q);
      selected.push({ q, target });
    }
    for (const q of unique.filter((q) => !used.has(q))) selected.push({ q, target: null });
    // Display the three initial choices in increasing cost, not invented quotas.
    const centralFound = selected.some((x) => x.target?.id === 'balanced');
    const displayed = [
      ...selected
        .filter((x) => x.target)
        .sort((a, b) => a.q.cost.total - b.q.cost.total || a.q.route.seconds - b.q.route.seconds),
      ...selected.filter((x) => !x.target),
    ];
    return displayed.slice(0, 8).map(({ q, target }, i) => {
      const inferred = !centralFound
        ? normalized(q).t >= 0.75 || (F.toll > 0 ? q.cost.toll / F.toll <= 0.25 : normalized(q).c <= 0.25)
          ? targets[0]
          : targets[2]
        : null;
      const nearest =
          target ||
          inferred ||
          targets
            .slice()
            .sort(
              (a, b) =>
                Math.abs((F.toll > 0 ? q.cost.toll / F.toll : normalized(q).c) - a.ratio) -
                Math.abs((F.toll > 0 ? q.cost.toll / F.toll : normalized(q).c) - b.ratio),
            )[0],
        ratio = F.toll > 0 ? q.cost.toll / F.toll : null;
      const label = !centralFound
        ? target
          ? nearest.id === 'fast'
            ? 'Proche du Rapide'
            : 'Proche d’Éco'
          : 'Autre variante'
        : target
          ? F.toll > 0
            ? target.label
            : target.id === 'economy'
              ? 'Plus économe'
              : target.id === 'fast'
                ? 'Plus rapide'
                : 'Équilibré'
          : 'Autre compromis';
      const route = {
        ...q.route,
        label: 'Compromis',
        mode: 'compromise',
        isBaseline: false,
        selectionRole: 'compromise',
        selectionVersion: C.VERSION,
        rank: 'orange',
        color: '#bf851c',
        plan: { ...q.route.plan, habitual: false, extreme: false },
        estimateOnly: true,
        compromiseChoice: {
          id: target?.id || 'alternative-' + i,
          label,
          recommended: target?.id === 'balanced',
          targetTollRatio: F.toll > 0 ? nearest.ratio : null,
          actualTollRatio: ratio,
          referenceTollEuros: F.toll,
        },
        routingStrategy: {
          ...(q.route.routingStrategy || {}),
          kind: 'compromise_choice',
          timeWeight: nearest.timeWeight,
          tollDisutility: p.noTolls ? 0 : nearest.tollDisutility,
          nogo: '',
          targetTollRatio: F.toll > 0 ? nearest.ratio : null,
        },
      };
      route.routingMix = {
        motorwayKm: route.roads.segments.reduce((n, s) => n + (s.roadClass === 'motorway' ? s.km : 0), 0),
        freeFastKm: route.roads.segments.reduce(
          (n, s) => n + (!s.toll && /^(motorway|trunk)$/.test(s.roadClass) ? s.km : 0),
          0,
        ),
        mainRoadKm: route.roads.segments.reduce(
          (n, s) => n + (/^(primary|secondary|tertiary)$/.test(s.roadClass) ? s.km : 0),
          0,
        ),
      };
      return route;
    });
  }
  function tools(S) {
    return {
      distinct: (a, b) => S.distinct({ active: a, normal: a }, { active: b, normal: b }),
      localShare: (r) => S.localShare({ active: r }),
    };
  }
  function apply(selection, candidates, p, S) {
    if (p.extreme) return selection;
    const eco = selection.cards.find((c) => c.role === 'economy')?.active,
      fast = selection.reference?.normal;
    const routes = candidates.map((c) => ({
      ...(c.balanced || c.normal),
      selectionName: c.name,
      routingStrategy: c.routingStrategy || null,
    }));
    const options = choices(routes, fast, eco, p, tools(S)),
      recommended = options.find((r) => r.compromiseChoice.recommended);
    if (!recommended) {
      selection.reason = 'no-verified-central-compromise';
      selection.cards = selection.cards.map((c) =>
        c.role === 'compromise' ? { ...c, role: 'variant', reason: ['near-anchor-not-balanced'] } : c,
      );
    }
    if (recommended) {
      selection.reason = null;
      const c = candidates.find((c) => c.name === recommended.selectionName),
        L = recommended.nativeFuel.liters,
        T = recommended.seconds,
        cost = C.costBreakdown(recommended, p),
        card = {
          ...c,
          active: recommended,
          balanced: recommended,
          role: 'compromise',
          L,
          T,
          cost,
          displayLiters: L,
          displaySeconds: T,
          estimateOnly: true,
          timeTradeoff: null,
          reason: ['soft-half-toll-target'],
          savings: { total: fast.nativeFuel.liters - L, driving: 0, routing: fast.nativeFuel.liters - L },
        };
      const i = selection.cards.findIndex((c) => c.role === 'compromise');
      if (i >= 0) selection.cards[i] = card;
      else {
        const variant = selection.cards.findIndex((c) => c.role === 'variant');
        if (variant >= 0) selection.cards.splice(variant, 1);
        selection.cards.splice(selection.cards.length - 1, 0, card);
      }
    }
    // Les variantes dominées masquées par le sélecteur comptent comme places pourvues.
    return {
      ...selection,
      compromiseOptions: options,
      complete: selection.cards.length + (selection.hiddenDominatedVariants || 0) >= 3,
    };
  }
  async function search(
    nativeRequest,
    traffic,
    from,
    to,
    profile,
    context,
    progress = () => {},
    cancelled = () => false,
  ) {
    const p = { ...C.defaults, ...profile, extreme: false },
      S = root.HCSelector,
      P = root.HCLocalPlanner || require('./local-planner.js');
    const fast = context.reference?.route,
      eco = context.eco;
    if (!fast || !eco) return { options: [], errors: [] };
    const all = [...(context.options || [])],
      errors = [],
      jobs = [],
      guides = [],
      seen = new Set(all.map((r) => JSON.stringify(r.coordinates))),
      points = from.lon + ',' + from.lat + '|' + to.lon + ',' + to.lat;
    const round = Math.max(0, Math.floor(Number(context.round) || 0)),
      deadline = performance.now() + 90000;
    let session,
      sequence = 0;
    const remaining = () => deadline - performance.now(),
      base = {
        points,
        speed: 130,
        avoid: !!p.noHighways,
        toll: !!p.noTolls,
        penalty: 1,
        scout: true,
        heuristic: 1.5,
      };
    async function run(op, tag, mode, extra = {}, cap = 8000) {
      if (cancelled() || remaining() < 400) return { routes: [] };
      const payload = {
        ...base,
        session,
        op,
        tag: 'cmp-' + round + '-' + tag,
        mode,
        timeWeight: mode === 'fast' ? 0 : 8,
        tollDisutility: p.noTolls ? 0 : 0.03,
        maxMs: Math.floor(Math.min(cap, remaining() - 200)),
        ...extra,
      };
      const response = await nativeRequest('localJob', payload);
      jobs.push({ op, tag, status: response.status, error: response.error || null });
      if (response.status === 'error') errors.push(response.error || 'Variante indisponible');
      return response;
    }
    async function evaluate(response, payload = {}) {
      for (const item of response.routes || []) {
        if (cancelled() || remaining() < 500) break;
        const coordinates = item.data?.features?.[0]?.geometry?.coordinates,
          geometry = JSON.stringify(coordinates),
          key = JSON.stringify(coordinates?.map((q) => [q[1], q[0]]));
        if (guides.some((g) => g.key === key)) continue;
        // The raw guide remains useful for a partial bypass even if its geometry
        // was already evaluated in the initial plan or by a previous attempt.
        const fixed = await run(
          'fixed',
          'replay-' + sequence++,
          'compromise',
          { last: item.name, drivingPolicy: 0, ...payload },
          3500,
        );
        const verified = fixed.routes?.[0]?.data;
        if (!verified || JSON.stringify(verified.features?.[0]?.geometry?.coordinates) !== geometry) continue;
        try {
          const r = P.route(verified, 'Compromis', p, 'compromise');
          if (!C.allowed(r, p)) continue;
          if (traffic) traffic.apply(r, p);
          r.selectionName = item.name;
          r.routingStrategy = {
            kind: 'compromise_choice',
            timeWeight: payload.timeWeight || 8,
            tollDisutility: p.noTolls ? 0 : (payload.tollDisutility ?? 0.03),
            nogo: '',
          };
          guides.push({ name: item.name, route: r, key, attempted: [] });
          if (!seen.has(key)) {
            all.push(r);
            seen.add(key);
          }
        } catch (e) {
          errors.push(e.message);
        }
      }
    }
    try {
      if (cancelled()) return { options: [], errors };
      session = (await nativeRequest('localBegin', { from, to, profile: p })).session;
      if (!p.noTolls && !p.noHighways) {
        progress('Recherche d’un mélange autoroute et grands axes…');
        await evaluate(await run('single', 'reference', 'fast', {}, 10000));
        const reference = guides[0];
        const mix = root.HCMixSeeds || (typeof require === 'function' ? require('./mix-seeds.js') : null);
        const bans = [],
          seedPoints = [];
        async function paidSection(i) {
          if (!reference || remaining() < 4000 || cancelled()) return;
          const parent =
            guides
              .filter((g) => g.route.roads.segments.some((s) => s.toll))
              .sort(
                (a, b) =>
                  Math.abs(price(a.route, p).toll / Math.max(0.01, price(fast, p).toll) - 0.5) -
                  Math.abs(price(b.route, p).toll / Math.max(0.01, price(fast, p).toll) - 0.5),
              )[0] || reference;
          const seeds = mix?.seeds(parent.route, 6) || [],
            seed = seeds.find((s) => seedPoints.every((d) => Math.abs(s.progress - d) > 5000));
          if (!seed) return;
          seedPoints.push(seed.progress);
          bans.push(seed.nogo);
          progress('Recherche d’un mix entre échangeurs…');
          await evaluate(await run('single', 'paid-' + i, 'fast', { nogo: bans.join(';') }, 10000));
        }
        await paidSection(0);
        await paidSection(1);
        if (reference && P.windows) {
          for (let i = 0; i < 6 && !cancelled() && remaining() > 4500; i++) {
            const refToll = price(fast, p).toll;
            const candidate = guides
              .filter(
                (g) =>
                  (g === reference || g.name.includes('-section-')) &&
                  g.route.roads.segments.some((s) => s.toll && s.roadClass === 'motorway'),
              )
              .sort(
                (a, b) =>
                  Math.abs(price(a.route, p).toll / Math.max(0.01, refToll) - 0.5) -
                  Math.abs(price(b.route, p).toll / Math.max(0.01, refToll) - 0.5),
              )[0];
            let parent = i % 2 === 0 ? reference : candidate || reference;
            const windows = (g) =>
              P.windows(g.route, C, { ...p, attempted: g.attempted }).sort(
                (a, b) => Math.abs(a.q - 0.35) - Math.abs(b.q - 0.35),
              );
            let alternatives = windows(parent);
            if (!alternatives.length && parent !== reference) {
              parent = reference;
              alternatives = windows(parent);
            }
            if (!alternatives.length) break;
            const w = alternatives[(round + i) % alternatives.length];
            parent.attempted.push(w.point);
            progress('Évaluation de portions autoroutières alternatives…');
            await evaluate(
              await run(
                'splice',
                'section-' + i,
                'compromise',
                {
                  last: parent.name,
                  cutFromMeters: w.cutFromMeters,
                  cutToMeters: w.cutToMeters,
                  nogo: w.nogo,
                },
                10000,
              ),
            );
          }
        }
        await paidSection(2);
        await paidSection(3);
      }
      // Whole-route searches supplement local mixtures; they no longer consume
      // the entire budget before any partial motorway bypass can be attempted.
      const plans =
        p.noTolls || p.noHighways
          ? [
              [4, 0],
              [8, 0],
              [12, 0],
              [2, 0],
            ]
          : [
              [8, 0.03],
              [12, 0.03],
              [8, 0.06],
              [4, 0.12],
            ];
      for (let i = 0; i < plans.length && !cancelled() && remaining() > 1800; i++) {
        const [timeWeight, tollDisutility] = plans[(i + round) % plans.length];
        progress('Comparaison des autres compromis…');
        await evaluate(await run('single', 'mix-' + i, 'compromise', { timeWeight, tollDisutility }, 8000), {
          timeWeight,
          tollDisutility,
        });
      }
    } finally {
      if (session)
        try {
          await nativeRequest('localEnd', { session });
        } catch (_) {}
    }
    if (cancelled()) return { options: [], errors, cancelled: true };
    const options = choices(all, fast, eco, p, tools(S));
    return {
      options,
      errors,
      diagnostics: {
        jobs,
        candidates: all.length,
        centralFound: options.some((r) => r.compromiseChoice.recommended),
      },
    };
  }
  root.HCCompromise = { targets, choices, apply, search, tools };
  if (typeof module !== 'undefined') module.exports = root.HCCompromise;
})(typeof window === 'undefined' ? globalThis : window);
