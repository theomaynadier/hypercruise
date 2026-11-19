(function (root) {
  'use strict';
  const HC = root.HC;
  function distinct(a, b) {
    const x = a.active,
      y = b.active;
    if (
      x.coordinates?.length &&
      x.coordinates.length === y.coordinates?.length &&
      x.coordinates.every(
        (p, i) => Math.abs(p[0] - y.coordinates[i][0]) < 1e-7 && Math.abs(p[1] - y.coordinates[i][1]) < 1e-7,
      )
    )
      return false;
    if (HC.distinctCorridor(x, y)) return true;
    if (!x.coordinates?.length || !y.coordinates?.length) return false;
    const shared = Math.min(
        HC.overlap(x, y, Math.min(x.km, y.km) < 15 ? 25 : 60),
        HC.overlap(y, x, Math.min(x.km, y.km) < 15 ? 25 : 60),
      ),
      div = Math.min(x.km, y.km) * (1 - shared);
    return (
      shared < 0.98 &&
      div > Math.max(Math.min(x.km, y.km) < 15 ? 0.1 : 0.8, Math.min(3, Math.min(x.km, y.km) * 0.025))
    );
  }
  function axisPenalty() {
    return 0;
  }
  function localShare(r) {
    const total = r.active.cumulative.at(-1),
      access = Math.min(500, total * 0.15),
      length = Math.max(1, total - 2 * access);
    let local = 0;
    for (const s of r.active.roads?.segments || [])
      if (!/^(motorway|trunk|primary|secondary|tertiary)$/.test(s.roadClass) || s.narrow)
        local += Math.max(0, Math.min(s.to, total - access) - Math.max(s.from, access));
    return local / length;
  }
  function allowance(t, mode) {
    return mode === 'compromise'
      ? Math.min(1200, Math.max(60, t * 0.1))
      : Math.min(5400, Math.max(180, t * 0.4));
  }
  function select(candidates, p) {
    const fuel = (r) => HC.consumption(r, p).liters;
    candidates = candidates.filter((c) => !c.normal.traffic?.closedAhead && !c.active.traffic?.closedAhead);
    if (!candidates.length) return { cards: [], complete: false, reason: 'no complete legal route' };
    const comfortLimit = Math.max(0.1, Math.min(...candidates.map(localShare)) + 0.05),
      comfortable = candidates.filter((c) => localShare(c) <= comfortLimit),
      pool = comfortable.length ? comfortable : candidates;
    const reference = [...pool].sort((a, b) => a.normal.seconds - b.normal.seconds || a.D - b.D)[0],
      fastSeconds = reference.normal.seconds,
      refCost = HC.costBreakdown(reference.normal, p),
      ref = { ...reference, active: reference.normal };
    const active = (c) => ({
        ...c,
        L: fuel(c.active),
        T: c.active.seconds,
        cost: HC.costBreakdown(c.active, p),
      }),
      legal = (c) => ({
        ...c,
        active: c.balanced || c.normal,
        L: fuel(c.balanced || c.normal),
        T: (c.balanced || c.normal).seconds,
        cost: HC.costBreakdown(c.balanced || c.normal, p),
      });
    const budgetEco = fastSeconds + allowance(fastSeconds, 'eco');
    let eligible = pool.map(active).filter((c) => p.extreme || c.T <= budgetEco);
    if (!eligible.length)
      eligible = pool
        .map(active)
        .sort((a, b) => a.T - b.T)
        .slice(0, 1);
    let economy = null,
      compromise = null,
      timeTradeoff = null;
    if (p.extreme) {
      // Extremiling (règle de rendement, docs/MOTEUR-MODES.md §4.9) : le moins cher en comptant le
      // temps à 5 €/h, pas le minimum absolu de carburant (qui coûte des heures pour quelques centimes).
      const O = root.HCModeObjectives || (typeof require === 'function' ? require('./mode-objectives.js') : null),
        priced = eligible.filter((c) => c.cost.complete);
      economy =
        O && priced.length === eligible.length
          ? priced
              .slice()
              .sort(
                (a, b) =>
                  O.generalized(a.cost.totalEuros, a.T, O.extremiling.valueOfTime) -
                    O.generalized(b.cost.totalEuros, b.T, O.extremiling.valueOfTime) || a.L - b.L,
              )[0]
          : eligible.slice().sort((a, b) => a.L - b.L || a.T - b.T)[0];
    }
    else {
      const gainMin = Math.max(0.25, refCost.totalEuros * 0.05),
        options = pool
          .map(legal)
          .filter(
            (c) =>
              c.cost.complete &&
              refCost.complete &&
              c.T <= fastSeconds + allowance(fastSeconds, 'compromise') &&
              c.cost.totalEuros <= refCost.totalEuros - gainMin &&
              distinct(c, ref),
          )
          .sort((a, b) => a.cost.totalEuros - b.cost.totalEuros || a.T - b.T);
      const ecoBase = eligible
        .filter(
          (c) =>
            distinct(c, ref) &&
            c.cost.complete &&
            (!refCost.complete || c.cost.totalEuros < refCost.totalEuros - 0.1),
        )
        .sort((a, b) => a.cost.totalEuros - b.cost.totalEuros || a.T - b.T);
      // Select a pair jointly. Speed variants of the same geometry never fill cards.
      for (const c of options) {
        const e = ecoBase.find(
          (e) =>
            e.cost.totalEuros < c.cost.totalEuros - Math.max(0.1, c.cost.totalEuros * 0.005) &&
            distinct(e, c),
        );
        if (e) {
          compromise = c;
          economy = e;
          break;
        }
      }
      if (!economy)
        economy =
          ecoBase[0] ||
          eligible
            .filter((c) => distinct(c, ref) && (!c.cost.complete || !refCost.complete))
            .sort((a, b) => a.L - b.L || a.T - b.T)[0] ||
          null;
      if (!compromise && economy)
        compromise =
          options.find(
            (c) =>
              distinct(c, economy) &&
              economy.cost.complete &&
              economy.cost.totalEuros < c.cost.totalEuros - Math.max(0.1, c.cost.totalEuros * 0.005),
          ) || null;
      if (economy?.cost.complete) {
        const cheapest = economy,
          costBudget = Math.min(1, Math.max(0.3, cheapest.cost.totalEuros * 0.03)),
          fuelBudget = Math.min(0.5, Math.max(0.02, cheapest.L * 0.03));
        const faster = ecoBase
          .filter(
            (c) =>
              c.cost.totalEuros <= cheapest.cost.totalEuros + costBudget + 1e-9 &&
              c.L <= cheapest.L + fuelBudget + 1e-9 &&
              c.T <= cheapest.T - 120 &&
              (!compromise ||
                (distinct(c, compromise) &&
                  c.cost.totalEuros <
                    compromise.cost.totalEuros - Math.max(0.1, compromise.cost.totalEuros * 0.005))) &&
              (!p.noTolls || c.cost.tollEuros === 0),
          )
          .sort((a, b) => a.T - b.T || a.cost.totalEuros - b.cost.totalEuros)[0];
        if (faster) {
          economy = faster;
          timeTradeoff = {
            extraEuros: faster.cost.totalEuros - cheapest.cost.totalEuros,
            extraLiters: faster.L - cheapest.L,
            secondsSaved: cheapest.T - faster.T,
            budgetEuros: costBudget,
            baselineName: cheapest.name,
          };
        }
      }
    }
    const cards = [];
    if (economy)
      cards.push({
        ...economy,
        role: 'economy',
        timeTradeoff,
        reason: [
          p.extreme
            ? 'extremiling_separate'
            : timeTradeoff
              ? 'distinct_mix_small_cost_for_time'
              : 'distinct_mix_lower_total_cost',
        ],
      });
    if (compromise)
      cards.push({
        ...compromise,
        role: 'compromise',
        reason: ['distinct_mix_near_fastest_lower_total_cost'],
      });
    cards.push({ ...reference, role: 'fast', reason: ['lowest_elapsed_seconds_among_evaluated'] });
    for (const card of cards) {
      const fast = card.role === 'fast',
        L = fast ? fuel(card.normal) : card.L;
      card.displayLiters = L;
      card.displaySeconds = fast ? card.normal.seconds : card.T;
      card.estimateOnly = true;
      const refEco = fuel(reference.active);
      card.savings = {
        total: fuel(reference.normal) - L,
        driving: fast ? 0 : fuel(reference.normal) - refEco,
        routing: fast ? 0 : refEco - L,
      };
    }
    return {
      cards,
      reference,
      complete: p.extreme ? cards.length >= 2 : cards.length === 3,
      reason: cards.length < 3 ? 'insufficient distinct useful corridors' : null,
      comfortLimit,
      totalCostRanking: true,
      partialTollCoverage: eligible.some((c) => !c.cost.complete),
      timeTradeoff,
      distinctRequired: !p.extreme,
    };
  }
  root.HCSelector = { select, distinct, axisPenalty, localShare, allowance };
  if (typeof module !== 'undefined') module.exports = root.HCSelector;
})(typeof window !== 'undefined' ? window : globalThis);

(function (root) {
  'use strict';
  function pareto(routes) {
    return routes.filter(
      (b) =>
        !Number.isFinite(b.cost) ||
        !routes.some(
          (a) =>
            Number.isFinite(a.cost) &&
            a.family === b.family &&
            a.time <= b.time &&
            a.cost <= b.cost &&
            (a.time < b.time || a.cost < b.cost),
        ),
    );
  }
  function selectJoint(
    normal,
    eco,
    { minGain = 25, minEcoGain = 25, minPairGain = 25, distinct = (a, b) => a.family !== b.family } = {},
  ) {
    normal = pareto(normal);
    eco = pareto(eco);
    const cmp = (a, b) =>
      a.time - b.time ||
      (Number.isFinite(a.cost) ? a.cost : Infinity) - (Number.isFinite(b.cost) ? b.cost : Infinity) ||
      a.path.join('|').localeCompare(b.path.join('|'));
    const fast = [...normal].sort(cmp)[0];
    if (!fast) return { cards: [], score: null };
    if (!Number.isFinite(fast.cost))
      return {
        cards: [{ ...fast, role: 'fast' }],
        score: null,
        reason: 'fastest-reference-price-unknown-financial-gains-not-certifiable',
      };
    // No maximum duration or ratio to the fastest route. Reject only invalid,
    // identical or financially useless candidates, then compare time AND price.
    const finite = (r) => Number.isFinite(r.time) && r.time > 0 && Number.isFinite(r.cost);
    // Coûts en centimes flottants : un écart d'exactement 25 centimes ne doit pas être refusé
    // pour une erreur d'arrondi (956.0000000000001 − 931).
    const EPS = 1e-6;
    const choices = eco.filter(
      (r) => finite(r) && r.cost <= fast.cost - minEcoGain + EPS && distinct(r, fast),
    );
    // Éco (règle de rendement, docs/MOTEUR-MODES.md §4.9) : le moins cher en comptant le temps à
    // 10 €/h, sous le garde-fou de durée, et seulement s'il rapporte au moins 5 €/h face au Rapide.
    // Sans objectifs chargés : l'ancien Éco, le moins cher sans regarder le temps.
    const O = objectives();
    let E;
    if (O) {
      const cap = O.eco.durationCap(fast.time),
        g = (r) => O.generalized(r.cost / 100, r.time, O.eco.valueOfTime);
      const pick = choices.filter((r) => r.time <= cap).sort((a, b) => g(a) - g(b) || cmp(a, b))[0];
      const rend = pick ? O.rendement(fast.cost / 100, fast.time, pick.cost / 100, pick.time) : null;
      E = pick && (rend === null || rend >= O.eco.minRendement) ? pick : null;
      if (!E && choices.length)
        return { cards: [{ ...fast, role: 'fast' }], score: null, reason: 'no-eco-worth-the-time' };
    } else E = [...choices].sort((a, b) => a.cost - b.cost || cmp(a, b))[0];
    if (!E) return { cards: [{ ...fast, role: 'fast' }], score: null, reason: 'no-distinct-saving-route' };
    // A useful middle saves money over Fast and time over Eco, on another road.
    // The actual endpoints set the scales, never a fixed +25%, x2 or minutes cap.
    // Prix de l'heure gagnée en prenant le Rapide plutôt qu'Éco (€/h).
    const rapideRate =
      E.time > fast.time ? (fast.cost - E.cost) / 100 / ((E.time - fast.time) / 3600) : Infinity;
    const middle = normal.filter(
      (r) =>
        finite(r) &&
        r.cost <= fast.cost - minGain + EPS &&
        r.cost >= E.cost + minPairGain - EPS &&
        r.time < E.time &&
        // Chaque euro payé en plus d'Éco doit faire gagner assez de temps : au plus 20 € par heure
        // gagnée, ou du moins une meilleure affaire que le Rapide quand l'autoroute entière coûte plus
        // cher que ça à l'heure (péages très chers : A65 Pau → Bordeaux, 35 €/h).
        (!O ||
          (r.cost - E.cost) / 100 <=
            (Math.max(O.compromise.maxPricePerHourSaved, rapideRate) * (E.time - r.time)) / 3600 + EPS) &&
        distinct(r, fast) &&
        distinct(r, E),
    );
    const frontier = middle.filter(
      (b) =>
        !middle.some((a) => a.time <= b.time && a.cost <= b.cost && (a.time < b.time || a.cost < b.cost)),
    );
    const rank = (r) => {
      const t = Math.max(0, (r.time - fast.time) / Math.max(1, E.time - fast.time)),
        c = Math.max(0, (r.cost - E.cost) / Math.max(1, fast.cost - E.cost));
      return [Math.max(t, c), t + c, r.time, r.cost, r.path.join('|')];
    };
    const compareRank = (a, b) => {
      const x = rank(a),
        y = rank(b);
      for (let i = 0; i < x.length; i++) {
        if (x[i] < y[i]) return -1;
        if (x[i] > y[i]) return 1;
      }
      return 0;
    };
    const M = frontier.sort(compareRank)[0];
    return {
      cards: [{ ...E, role: 'eco' }, ...(M ? [{ ...M, role: 'compromise' }] : []), { ...fast, role: 'fast' }],
      score: M ? rank(M)[0] : null,
      reason: M ? null : 'no-distinct-useful-middle-route',
    };
  }

  function objectives() {
    return root.HCModeObjectives || (typeof require === 'function' ? require('./mode-objectives.js') : null);
  }
  function qualityModule() {
    return root.HCRouteQuality || (typeof require === 'function' ? require('./route-quality.js') : null);
  }
  function create(C, S, select = selectJoint) {
    return {
      ...S,
      allowance: () => Infinity,
      select(candidates, p) {
        if (p.extreme) {
          const quality = qualityModule();
          if (quality && candidates.length > 1) {
            const fastest = [...candidates].sort((a, b) => a.normal.seconds - b.normal.seconds)[0];
            candidates = candidates.filter((c) => c === fastest || quality.check(c.normal, fastest.normal).ok);
          }
          const result = S.select(candidates, p),
            fast = result.cards.find((c) => c.role === 'fast');
          result.cards = result.cards.filter(
            (c) => c === fast || S.distinct(c, { ...fast, active: fast.normal }),
          );
          result.complete = result.cards.length >= 2;
          result.distinctRequired = true;
          return result;
        }
        candidates = candidates.filter(
          (c) => !c.normal.traffic?.closedAhead && !c.active.traffic?.closedAhead,
        );
        if (p.forceMainAxes) {
          const axes = root.HCMainAxes || (typeof require === 'function' ? require('./main-axes.js') : null);
          candidates = axes.filter(candidates, p, (c) => c.active);
        }
        if (!candidates.length) return { cards: [], complete: false, reason: 'no-complete-route' };
        // Preserve the actual fastest anchor even if a comfort filter drops others.
        const priceRank = (c) => {
          const q = C.costBreakdown(c.normal, p);
          return q.complete ? q.totalEuros : Infinity;
        };
        const anchor = [...candidates].sort(
          (a, b) =>
            a.normal.seconds - b.normal.seconds ||
            priceRank(a) - priceRank(b) ||
            a.name.localeCompare(b.name),
        )[0];
        // Qualité du tracé (docs/MOTEUR-MODES.md §4.8) : un candidat avec demi-tour, boucle ou
        // contournement local face au plus rapide ne reçoit aucun rôle. Le plus rapide reste l'ancre.
        const quality = qualityModule();
        let qualityRejected = [];
        if (quality) {
          qualityRejected = candidates
            .filter((c) => c !== anchor)
            .map((c) => ({ name: c.name, ...quality.check(c.normal, anchor.normal) }))
            .filter((q) => !q.ok);
          const rejected = new Set(qualityRejected.map((q) => q.name));
          candidates = candidates.filter((c) => !rejected.has(c.name));
        }
        const comfortLimit = Math.max(0.1, Math.min(...candidates.map(S.localShare)) + 0.05);
        const pool = candidates.filter((c) => c === anchor || S.localShare(c) <= comfortLimit),
          byId = new Map(pool.map((c) => [c.name, c]));
        const rows = (eco) =>
          pool.map((c) => {
            const r = eco ? c.active : c.normal,
              price = C.costBreakdown(r, p);
            return {
              path: [c.name],
              family: c.name,
              time: r.seconds,
              cost: price.complete ? price.totalEuros * 100 : null,
            };
          });
        const anchorPrice = C.costBreakdown(anchor.normal, p);
        const result = select(rows(false), rows(true), {
          minGain: 25,
          minEcoGain: 25,
          minPairGain: 25,
          distinct: (a, b) => S.distinct(byId.get(a.family), byId.get(b.family)),
        });
        const cards = result.cards.map((r) => {
          const c = byId.get(r.family),
            role = r.role === 'eco' ? 'economy' : r.role,
            active =
              role === 'economy'
                ? c.active
                : role === 'compromise'
                  ? c.balanced || {
                      ...c.normal,
                      mode: 'compromise',
                      plan: { ...c.normal.plan, habitual: false, cruise: 130 },
                    }
                  : c.normal;
          const L = active.nativeFuel.liters,
            T = active.seconds,
            cost = C.costBreakdown(active, p);
          return {
            ...c,
            active,
            role,
            L,
            T,
            cost,
            displayLiters: L,
            displaySeconds: T,
            estimateOnly: true,
            timeTradeoff: null,
            reason: ['unbounded-time-cost-balance'],
            savings: {
              total: anchor.normal.nativeFuel.liters - L,
              driving:
                role === 'economy' ? anchor.normal.nativeFuel.liters - anchor.active.nativeFuel.liters : 0,
              routing:
                role === 'economy'
                  ? anchor.active.nativeFuel.liters - L
                  : anchor.normal.nativeFuel.liters - L,
            },
          };
        });
        // Fill empty slots with actual alternative roads. A detour is not an Eco
        // saving when the total price is unknown or when it costs more than Fast.
        const alternatives = [...candidates].sort((a, b) => {
          const comfortA = S.localShare(a) > comfortLimit,
            comfortB = S.localShare(b) > comfortLimit;
          return (
            Number(comfortA) - Number(comfortB) ||
            a.normal.seconds - b.normal.seconds ||
            priceRank(a) - priceRank(b) ||
            a.name.localeCompare(b.name)
          );
        });
        // Une variante plus lente ET pas moins chère que Rapide n'apporte rien : elle n'est pas montrée,
        // mais compte comme place pourvue pour que le planificateur ne relance pas de recherches.
        // Coût inconnu : on ne peut pas dire qu'elle est dominée, elle reste.
        let dominated = 0;
        for (const c of alternatives) {
          if (cards.length + dominated >= 3) break;
          if (!cards.every((q) => S.distinct({ ...c, active: c.normal }, { ...q, active: q.normal })))
            continue;
          const active = c.balanced || c.normal,
            L = active.nativeFuel.liters,
            T = active.seconds,
            cost = C.costBreakdown(active, p);
          if (
            cost.complete &&
            anchorPrice.complete &&
            T > anchor.normal.seconds &&
            cost.totalEuros >= anchorPrice.totalEuros
          ) {
            dominated++;
            continue;
          }
          cards.push({
            ...c,
            active,
            role: 'variant',
            L,
            T,
            cost,
            displayLiters: L,
            displaySeconds: T,
            estimateOnly: true,
            reason: [
              cost.complete && anchorPrice.complete
                ? 'distinct-alternative-no-certified-saving'
                : 'distinct-alternative-price-incomplete',
            ],
            savings: {
              total: anchor.normal.nativeFuel.liters - L,
              driving: 0,
              routing: anchor.normal.nativeFuel.liters - L,
            },
          });
        }
        const selection = {
          cards,
          reference: anchor,
          complete: cards.length + dominated >= 3,
          hiddenDominatedVariants: dominated,
          qualityRejected: qualityRejected.map((q) => ({ name: q.name, reasons: q.reasons })),
          reason: result.reason || null,
          comfortLimit,
          jointRegret: result.score,
          totalCostRanking: true,
          partialTollCoverage: candidates.some((c) => !C.costBreakdown(c.normal, p).complete),
        };
        const options =
          root.HCCompromise || (typeof require === 'function' ? require('./compromise-options.js') : null);
        return options ? options.apply(selection, pool, p, S) : selection;
      },
    };
  }
  root.HCSelector = create(root.HC, root.HCSelector);
  if (typeof module !== 'undefined') module.exports = root.HCSelector;
})(typeof window !== 'undefined' ? window : globalThis);
