/*
 * Corpus de la radiographie : trajets réels du Sud-Ouest, dans la couverture des cartes du banc
 * (W5_N40 et E0_N40 : latitude 40–45, longitude −5 à 5). Coordonnées de centres-villes ou d'adresses
 * déjà utilisées par les bancs historiques. Chaque trajet est passé dans les deux sens sauf mention.
 */
'use strict';

const P = {
  pau: { lat: 43.318236, lon: -0.356401, label: 'Pau, rue Ronsard' },
  pauCentre: { lat: 43.294503, lon: -0.37087, label: 'Pau, centre' },
  biarritz: { lat: 43.483364, lon: -1.558755, label: 'Biarritz' },
  valdurenque: { lat: 43.569791, lon: 2.308997, label: 'Valdurenque' },
  orthezEst: { lat: 43.463016, lon: -0.700294, label: 'Orthez (est)' },
  orthezOuest: { lat: 43.506944, lon: -0.859081, label: 'Orthez (ouest)' },
  bordeaux: { lat: 44.8378, lon: -0.5792, label: 'Bordeaux' },
  toulouse: { lat: 43.6045, lon: 1.444, label: 'Toulouse, Capitole' },
  toulouseRangueil: { lat: 43.565, lon: 1.46, label: 'Toulouse, Rangueil' },
  toulouseMinimes: { lat: 43.6205, lon: 1.4365, label: 'Toulouse, Minimes' },
  tarbes: { lat: 43.2328, lon: 0.0781, label: 'Tarbes' },
  lourdes: { lat: 43.0947, lon: -0.0458, label: 'Lourdes' },
  bayonne: { lat: 43.4929, lon: -1.4748, label: 'Bayonne' },
  anglet: { lat: 43.485, lon: -1.515, label: 'Anglet' },
  nay: { lat: 43.1798, lon: -0.2522, label: 'Nay' },
  oloron: { lat: 43.1942, lon: -0.6067, label: 'Oloron-Sainte-Marie' },
  auch: { lat: 43.6465, lon: 0.5855, label: 'Auch' },
  condom: { lat: 43.958, lon: 0.3722, label: 'Condom' },
  gourette: { lat: 42.9603, lon: -0.3369, label: 'Gourette' },
  luchon: { lat: 42.7904, lon: 0.5935, label: 'Bagnères-de-Luchon' },
  montpellier: { lat: 43.6108, lon: 3.8767, label: 'Montpellier' },
  montDeMarsan: { lat: 43.8902, lon: -0.499, label: 'Mont-de-Marsan' },
  agen: { lat: 44.2033, lon: 0.6163, label: 'Agen' },
  dax: { lat: 43.7102, lon: -1.0536, label: 'Dax' },
  carcassonne: { lat: 43.213, lon: 2.3491, label: 'Carcassonne' },
};

// [nom, départ, arrivée, famille, options]
const base = [
  ['pau-biarritz', 'pau', 'biarritz', 'autoroute moyenne'],
  ['pau-valdurenque', 'pau', 'valdurenque', 'long'],
  ['orthez', 'orthezEst', 'orthezOuest', 'périurbain'],
  ['pau-urbain', 'pau', 'pauCentre', 'urbain'],
  ['pau-bordeaux', 'pau', 'bordeaux', 'péage cher'],
  ['pau-toulouse', 'pau', 'toulouse', 'autoroute moyenne'],
  ['tarbes-toulouse', 'tarbes', 'toulouse', 'autoroute moyenne'],
  ['bayonne-bordeaux', 'bayonne', 'bordeaux', 'péage cher'],
  ['pau-nay', 'pau', 'nay', 'périurbain'],
  ['pau-oloron', 'pau', 'oloron', 'périurbain'],
  ['tarbes-lourdes', 'tarbes', 'lourdes', 'périurbain'],
  ['auch-condom', 'auch', 'condom', 'rural'],
  ['pau-gourette', 'pau', 'gourette', 'montagne'],
  ['tarbes-luchon', 'tarbes', 'luchon', 'montagne'],
  ['toulouse-urbain', 'toulouseMinimes', 'toulouseRangueil', 'urbain'],
  ['bayonne-anglet', 'bayonne', 'anglet', 'urbain'],
  ['pau-montpellier', 'pau', 'montpellier', 'long'],
  ['montdemarsan-pau', 'montDeMarsan', 'pau', 'péage cher'],
  ['agen-toulouse', 'agen', 'toulouse', 'autoroute moyenne'],
  ['dax-pau', 'dax', 'pau', 'rural'],
  ['carcassonne-toulouse', 'carcassonne', 'toulouse', 'autoroute moyenne'],
];

function trips() {
  const out = [];
  for (const [name, a, b, family] of base) {
    out.push({ name, from: P[a], to: P[b], family, options: {} });
    const [x, y] = name.split('-');
    const back = y ? `${y}-${x}` : `${name}-retour`;
    out.push({ name: back, from: P[b], to: P[a], family, options: {} });
  }
  // Variantes d'options sur quelques trajets représentatifs.
  out.push({ name: 'pau-biarritz-sans-peage', from: P.pau, to: P.biarritz, family: 'sans péage', options: { noTolls: true } });
  out.push({ name: 'pau-bordeaux-sans-peage', from: P.pau, to: P.bordeaux, family: 'sans péage', options: { noTolls: true } });
  out.push({ name: 'pau-valdurenque-sans-peage', from: P.pau, to: P.valdurenque, family: 'sans péage', options: { noTolls: true } });
  out.push({ name: 'pau-valdurenque-gros-axes', from: P.pau, to: P.valdurenque, family: 'gros axes', options: { forceMainAxes: true } });
  out.push({ name: 'orthez-gros-axes', from: P.orthezEst, to: P.orthezOuest, family: 'gros axes', options: { forceMainAxes: true } });
  return out;
}

module.exports = { places: P, trips };
