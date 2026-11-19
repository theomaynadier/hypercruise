/*
 * Qualité d'un tracé, indépendamment du mode (docs/MOTEUR-MODES.md §4.8) :
 *  - demi-tour au milieu du trajet (cap inversé sur quelques dizaines de mètres) ;
 *  - boucle (le tracé repasse au même endroit, dans le même sens ou en aller-retour) ;
 *  - contournement local : le tracé quitte la référence puis la rejoint peu après, plus long, sans
 *    éviter de péage. C'est la trace des recherches de découverte (cercles interdits) : un habitant ne
 *    ferait jamais ce détour.
 * Un tracé qui échoue n'est pas supprimé du calcul : il ne reçoit simplement pas de rôle.
 */
(function (root) {
  'use strict';

  const M_LAT = 111195;
  const rad = (x) => (x * Math.PI) / 180;
  function meters(a, b) {
    const k = Math.cos(rad((a[0] + b[0]) / 2));
    return Math.hypot((b[0] - a[0]) * M_LAT, (b[1] - a[1]) * M_LAT * k);
  }
  function bearing(a, b) {
    const k = Math.cos(rad((a[0] + b[0]) / 2));
    return (Math.atan2((b[1] - a[1]) * k, b[0] - a[0]) * 180) / Math.PI;
  }
  const turn = (x, y) => Math.abs(((y - x + 540) % 360) - 180);

  function cumulative(route) {
    if (route.cumulative?.length === route.coordinates.length) return route.cumulative;
    const c = [0];
    for (let i = 1; i < route.coordinates.length; i++)
      c.push(c[i - 1] + meters(route.coordinates[i - 1], route.coordinates[i]));
    return c;
  }

  function pointAt(coords, cum, s) {
    if (s <= 0) return coords[0];
    if (s >= cum.at(-1)) return coords.at(-1);
    let lo = 0,
      hi = cum.length - 1;
    while (hi - lo > 1) {
      const mid = (lo + hi) >> 1;
      if (cum[mid] <= s) lo = mid;
      else hi = mid;
    }
    const f = (s - cum[lo]) / Math.max(1e-9, cum[hi] - cum[lo]);
    return [coords[lo][0] + f * (coords[hi][0] - coords[lo][0]), coords[lo][1] + f * (coords[hi][1] - coords[lo][1])];
  }

  /** Échantillons réguliers d'un tracé (mémorisés sur l'objet, non sérialisés). */
  function samples(route, step) {
    const cacheKey = '_qualitySamples' + step;
    if (route[cacheKey]) return route[cacheKey];
    const coords = route.coordinates,
      cum = cumulative(route),
      L = cum.at(-1),
      out = [];
    for (let s = 0; s <= L; s += step) out.push({ s, p: pointAt(coords, cum, s) });
    if (out.at(-1).s < L) out.push({ s: L, p: coords.at(-1) });
    // Cap local de chaque échantillon : sert à ne pas confondre un croisement (pont) avec un passage commun.
    for (const q of out) q.h = bearing(pointAt(coords, cum, q.s - 10), pointAt(coords, cum, q.s + 10));
    Object.defineProperty(route, cacheKey, { value: out, enumerable: false });
    return out;
  }

  const CELL_LAT = 0.0005,
    CELL_LON = 0.0007;
  const cellOf = (p) => [Math.floor(p[0] / CELL_LAT), Math.floor(p[1] / CELL_LON)];
  function grid(points) {
    const g = new Map();
    for (const q of points) {
      const [i, j] = cellOf(q.p),
        k = i + ':' + j;
      if (!g.has(k)) g.set(k, []);
      g.get(k).push(q);
    }
    return g;
  }
  function near(g, p) {
    const [i, j] = cellOf(p),
      out = [];
    for (let di = -1; di <= 1; di++) for (let dj = -1; dj <= 1; dj++) out.push(...(g.get(i + di + ':' + (j + dj)) || []));
    return out;
  }

  /** Demi-tours et boucles hors des extrémités (300 m). */
  function defects(route) {
    if (route._qualityDefects) return route._qualityDefects;
    const coords = route.coordinates,
      cum = cumulative(route),
      L = cum.at(-1),
      found = { uTurns: [], loops: [] };
    const heading = (s) => bearing(pointAt(coords, cum, s - 15), pointAt(coords, cum, s + 15));
    for (let i = 1; i < coords.length - 1; i++) {
      const s = cum[i];
      if (s < 300 || s > L - 300) continue;
      const a = pointAt(coords, cum, s - 30),
        b = pointAt(coords, cum, s + 30);
      if (meters(a, coords[i]) < 10 || meters(coords[i], b) < 10) continue;
      // Cap inversé ET retour sur ses pas (à 80 et 150 m de part et d'autre, moins de 30 m d'écart) :
      // un lacet de montagne inverse aussi le cap, mais ses deux branches s'écartent.
      if (
        turn(bearing(a, coords[i]), bearing(coords[i], b)) > 150 &&
        [80, 150].every((d) => meters(pointAt(coords, cum, s - d), pointAt(coords, cum, s + d)) < 30)
      ) {
        if (!found.uTurns.length || s - found.uTurns.at(-1) > 100) found.uTurns.push(s);
      }
    }
    const pts = samples(route, 20),
      g = new Map();
    for (const q of pts) {
      if (q.s > 300 && q.s < L - 300)
        for (const o of near(g, q.p))
          if (q.s - o.s >= 500 && meters(q.p, o.p) < 20) {
            const h = turn(heading(q.s), heading(o.s));
            if ((h < 45 || h > 135) && (!found.loops.length || q.s - found.loops.at(-1) > 300)) found.loops.push(q.s);
          }
      const [i, j] = cellOf(q.p),
        k = i + ':' + j;
      if (!g.has(k)) g.set(k, []);
      g.get(k).push(q);
    }
    Object.defineProperty(route, '_qualityDefects', { value: found, enumerable: false });
    return found;
  }

  /** Somme d'un attribut des segments natifs (baseSeconds, baseLiters) entre deux positions. */
  function sectionSum(route, from, to, key) {
    const segs = route.roads?.segments;
    if (!segs?.length || !segs.every((x) => Number.isFinite(x[key]))) return null;
    let total = 0;
    for (const x of segs) {
      const len = x.to - x.from;
      if (len <= 0 || x.to <= from || x.from >= to) continue;
      total += (x[key] * (Math.min(to, x.to) - Math.max(from, x.from))) / len;
    }
    return total;
  }

  /**
   * Contournements locaux face à une référence : morceaux où le tracé quitte la référence (> 25 m)
   * et la rejoint après une portion de référence courte (< max(2 km, 5 % du trajet)), sans péage sur
   * la portion évitée, et qui sont **dominés** : plus lents (≥ 20 s et ≥ 15 %) sans consommer moins,
   * ou qui reviennent en arrière sur la référence. Un contournement de village plus long mais plus
   * rapide ou plus sobre n'est donc pas visé.
   */
  // Résultats mémorisés par couple (tracé, référence) : le sélecteur est appelé après chaque recherche.
  const detourCache = new WeakMap();
  function localDetours(route, reference) {
    if (!reference || route === reference) return [];
    let byRef = detourCache.get(route);
    if (!byRef) detourCache.set(route, (byRef = new WeakMap()));
    if (!byRef.has(reference)) byRef.set(reference, computeDetours(route, reference));
    return byRef.get(reference);
  }
  function computeDetours(route, reference) {
    const step = 25,
      mine = samples(route, step),
      ref = samples(reference, 15),
      refGrid = grid(ref),
      L = cumulative(reference).at(-1),
      shortSpan = Math.max(2000, 0.05 * L),
      tolls = (reference.roads?.segments || []).filter((s) => s.toll);
    // Sur la référence = à moins de 25 m d'un de ses points, dans le même sens (± 45°).
    const match = mine.map((q) => {
      let best = null,
        d = Infinity;
      for (const o of near(refGrid, q.p)) {
        const x = meters(q.p, o.p);
        if (x < d && turn(q.h, o.h) < 45) {
          d = x;
          best = o;
        }
      }
      return d <= 25 ? best.s : null;
    });
    // Un passage commun de moins de 100 m (croisement en biais, voie parallèle) ne compte pas comme
    // un retour sur la référence.
    for (let i = 0; i < match.length; ) {
      if (match[i] === null) {
        i++;
        continue;
      }
      let j = i;
      while (j < match.length && match[j] !== null) j++;
      if ((j - i) * step < 100 && i > 0 && j < match.length) for (let k = i; k < j; k++) match[k] = null;
      i = j;
    }
    const out = [];
    let i = 0;
    while (i < mine.length) {
      if (match[i] !== null) {
        i++;
        continue;
      }
      let j = i;
      while (j < mine.length && match[j] === null) j++;
      // Portion hors référence : de mine[i-1] (encore dessus) à mine[j] (de nouveau dessus).
      if (i > 0 && j < mine.length && (j - i) * step >= 60) {
        const sA = match[i - 1],
          sB = match[j],
          offLength = (j - i + 1) * step,
          refSpan = sB - sA,
          paid = tolls.some((t) => t.to > Math.min(sA, sB) && t.from < Math.max(sA, sB));
        if (!paid && (refSpan < 0 ? -refSpan < shortSpan || offLength < shortSpan : refSpan < shortSpan)) {
          const cA = mine[i - 1].s,
            cB = mine[j].s,
            t1 = sectionSum(route, cA, cB, 'baseSeconds'),
            t0 = sectionSum(reference, sA, sB, 'baseSeconds'),
            l1 = sectionSum(route, cA, cB, 'baseLiters'),
            l0 = sectionSum(reference, sA, sB, 'baseLiters');
          // Un écart de quelques secondes (rue parallèle) n'est pas un détour : au moins 20 s et 15 %.
          const dominated =
            refSpan < 0 ||
            (t1 !== null &&
              t0 !== null &&
              l1 !== null &&
              l0 !== null &&
              t1 >= t0 + Math.max(20, 0.15 * t0) &&
              l1 >= l0 - 0.005);
          if (dominated)
            out.push({
              at: Math.round(mine[i].s),
              refFrom: Math.round(sA),
              refTo: Math.round(sB),
              length: Math.round(offLength),
              extraSeconds: t1 !== null && t0 !== null ? Math.round(t1 - t0) : null,
            });
        }
      }
      i = j;
    }
    return out;
  }

  /** Verdict pour un candidat : `ok` faux s'il ne doit recevoir aucun rôle. */
  function check(route, reference) {
    const d = defects(route),
      detours = reference && route !== reference ? localDetours(route, reference) : [];
    const reasons = [];
    if (d.uTurns.length) reasons.push('demi-tour');
    if (d.loops.length) reasons.push('boucle');
    if (detours.length) reasons.push('contournement local');
    return { ok: !reasons.length, reasons, uTurns: d.uTurns, loops: d.loops, detours };
  }

  root.HCRouteQuality = { check, defects, localDetours };
  if (typeof module !== 'undefined') module.exports = root.HCRouteQuality;
})(typeof window !== 'undefined' ? window : globalThis);
