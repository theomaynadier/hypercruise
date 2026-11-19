/*
 * Source unique des objectifs de chaque mode (docs/MOTEUR-MODES.md §4.9 et §5.6).
 * Règle de Théo (2026-11-19) : toute minute perdue doit être rentable. Le rendement d'un choix plus
 * lent, c'est l'argent qu'il fait gagner par heure perdue (€/h). Chaque mode a son seuil.
 */
(function (root) {
  'use strict';
  const O = {
    eco: {
      // Choix du tracé Éco : minimum de « argent + 10 €/h × temps ». Une heure perdue doit
      // rapporter au moins 10 €, à peu près un SMIC horaire net.
      valueOfTime: 10,
      // Carte Éco montrée seulement si elle rapporte au moins 5 €/h face au Rapide : en dessous,
      // même un conducteur qui compte chaque euro y perd (ex. 0,30 € pour 30 min).
      minRendement: 5,
      // Garde-fou seulement (le rendement fait le vrai tri) : jamais plus de 2 × Rapide + 15 min.
      // 1,5 × Rapide + 10 min écartait la route gratuite Pau → Biarritz (151 min contre 75,5),
      // rentable à 11,9 €/h : les durées simulées sur petites routes sont encore pessimistes.
      durationCap: (fastSeconds) => 2 * fastSeconds + 900,
    },
    compromise: {
      // Le Compromis paie en plus d'Éco au plus 20 € par heure gagnée (≥ 3 min par euro), ou au plus
      // le prix de l'heure du Rapide quand celui-ci est plus élevé (il reste alors une meilleure affaire).
      maxPricePerHourSaved: 20,
    },
    extremiling: {
      // À partir d'Éco, chaque pas vers moins cher doit rapporter au moins 5 €/h.
      valueOfTime: 5,
    },
  };
  /** Euros gagnés par heure perdue face à une référence (null si pas plus lent). */
  O.rendement = (refEuros, refSeconds, euros, seconds) => {
    const hours = (seconds - refSeconds) / 3600;
    if (!(hours > 1 / 60) || !Number.isFinite(refEuros) || !Number.isFinite(euros)) return null;
    return (refEuros - euros) / hours;
  };
  /** Coût généralisé en euros : argent + valeur du temps × heures. */
  O.generalized = (euros, seconds, valueOfTime) => euros + (valueOfTime * seconds) / 3600;
  root.HCModeObjectives = O;
  if (typeof module !== 'undefined') module.exports = O;
})(typeof window !== 'undefined' ? window : globalThis);
