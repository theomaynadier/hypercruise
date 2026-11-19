/*
 * Règles de rendement de Théo (docs/MOTEUR-MODES.md §4.9) appliquées à un ensemble de tracés déjà
 * trouvés. Sert à mesurer, avant de coder, combien de rôles elles remplissent et lesquels elles refusent.
 */
'use strict';

const SEUIL = { eco: 10, compromis: 20, extremiling: 5 };
const priced = (r) => r && Number.isFinite(r.totalEuros) && Number.isFinite(r.minutes);
const generalized = (r, v) => r.totalEuros + (v * r.minutes) / 60;

/** Euros économisés par heure perdue face à `ref` (null si pas plus lent). */
function rendement(ref, r) {
  if (!priced(ref) || !priced(r) || r === ref) return null;
  const hours = (r.minutes - ref.minutes) / 60;
  if (hours <= 1 / 60) return null;
  return Math.round(((ref.totalEuros - r.totalEuros) / hours) * 10) / 10;
}

const brief = (r) => (r ? { id: r.id, euros: r.totalEuros, minutes: r.minutes, toll: r.tollEuros } : null);

function compare(routes) {
  const all = routes.filter(priced);
  const notes = [];
  const today = new Set(
    routes.filter((r) => r.origin.includes('carte') || r.origin.includes('extremiling')).map((r) => r.id),
  ).size;
  if (!all.length) return { today, filled: 0, notes: ['aucun coût complet'] };
  const fast = all.reduce((a, r) => (r.minutes < a.minutes ? r : a));
  const capE = 1.5 * fast.minutes + 10,
    capX = 1.8 * fast.minutes + 15;

  // Éco : minimum de argent + 10 €/h × temps, sous le garde-fou de durée.
  const ecoPool = all.filter((r) => r.minutes <= capE);
  let eco = ecoPool.reduce((a, r) => (generalized(r, SEUIL.eco) < generalized(a, SEUIL.eco) ? r : a));
  const ecoToday = routes.find((r) => r.role === 'economy');
  if (ecoToday && priced(ecoToday) && ecoToday.id !== eco.id) {
    const rd = rendement(fast, ecoToday);
    if (ecoToday.minutes > capE) notes.push(`Éco actuel hors garde-fou (${ecoToday.minutes} > ${Math.round(capE)} min)`);
    else if (rd !== null && rd < SEUIL.eco) notes.push(`Éco actuel refusé : ${rd} €/h < ${SEUIL.eco}`);
    else notes.push('Éco change de tracé');
  }
  if (eco.id === fast.id) {
    notes.push('Éco = Rapide');
    eco = null;
  }

  // Compromis : le plus rapide des tracés intermédiaires dont chaque euro payé en plus d'Éco fait
  // gagner au moins 3 min (≤ 20 €/h gagnée), à plus de 3 min de Rapide et d'Éco.
  let compromise = null;
  if (eco) {
    const middle = all.filter(
      (r) =>
        r.minutes > fast.minutes + 3 &&
        r.minutes < eco.minutes - 3 &&
        r.totalEuros < fast.totalEuros &&
        r.totalEuros > eco.totalEuros &&
        (r.totalEuros - eco.totalEuros) / ((eco.minutes - r.minutes) / 60) <= SEUIL.compromis,
    );
    compromise = middle.length ? middle.reduce((a, r) => (r.minutes < a.minutes ? r : a)) : null;
    const today = routes.find((r) => r.role === 'compromise');
    if (today && priced(today) && (!compromise || today.id !== compromise.id)) {
      const p = eco ? (today.totalEuros - eco.totalEuros) / ((eco.minutes - today.minutes) / 60) : null;
      notes.push(
        Number.isFinite(p) && p > 0
          ? `Compromis actuel : ${Math.round(p * 10) / 10} €/h gagnée vs Éco${p > SEUIL.compromis ? ' (refusé)' : ''}`
          : 'Compromis actuel hors intervalle',
      );
    }
  }

  // Extremiling : à partir d'Éco, avancer vers moins cher tant que ça rapporte ≥ 5 €/h.
  let extremiling = null;
  const base = eco || fast;
  const cheaper = all.filter((r) => r.totalEuros < base.totalEuros && r.minutes <= capX && r.id !== base.id);
  if (cheaper.length) {
    const best = [base, ...cheaper].reduce((a, r) =>
      generalized(r, SEUIL.extremiling) < generalized(a, SEUIL.extremiling) ? r : a,
    );
    if (best.id !== base.id) extremiling = best;
  }
  const xToday = routes.find((r) => r.role === 'extremiling');
  if (xToday && priced(xToday) && (!extremiling || xToday.id !== extremiling.id)) {
    const rd = rendement(base, xToday);
    notes.push(
      rd !== null
        ? `Extremiling actuel ${rd < SEUIL.extremiling ? 'refusé' : 'gardé'} : ${rd} €/h au-delà d’Éco`
        : 'Extremiling actuel = tracé Éco ou plus rapide',
    );
  }
  const filled = new Set([fast, eco, compromise, extremiling].filter(Boolean).map((r) => r.id)).size;
  return {
    today,
    filled,
    rapide: brief(fast),
    eco: brief(eco),
    compromise: brief(compromise),
    extremiling: brief(extremiling),
    notes,
  };
}

module.exports = { SEUIL, rendement, compare };
