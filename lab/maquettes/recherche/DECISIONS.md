# Recherche — maquette précise (labo, 2026-11-18)

Suite de l'accueil validé, mêmes jetons (`../accueil/accueil.css`). `npm run lab` →
http://localhost:8800/lab/maquettes/recherche/ · capture `design/captures/recherche-maquette-1.png`.

## Décisions

- **Page plein écran, curseur déjà dans « Où va-t-on ? »** : on vient de toucher la recherche, on tape.
  Départ « Ma position » (violet, icône de navigation) au-dessus, relié par un pointillé ; inversion à
  droite. Le clavier est dessiné pour juger la place réelle.
- **Raccourcis de couleur** (champ vide) : Maison corail, Travail ciel, Carte (choisir sur la carte),
  puis les récents avec leur couleur et ce qu'ils t'ont fait gagner.
- **Saisie** : lettres tapées en gras ; un lieu déjà visité remonte en tête avec sa couleur et son gain ;
  les autres résultats en gris avec la distance (à vol d'oiseau).
- **Prêt à comparer** : le clavier se range, A et la destination sur la carte (pointillé direct, pas un
  itinéraire). Options en pastilles : Éco (vert quand choisi), Sans péage, Gros axes — réglages existants.
  Le copilote rappelle le gain du dernier passage ; un seul gros bouton « Comparer les itinéraires ».
- **Nuit** : mêmes couleurs, fond violet très sombre.

## Limites

- Le rappel « la dernière fois, l'Éco t'a fait gagner… » vient des trajets terminés (donnée existante),
  seulement si la destination a déjà été faite ; sinon le copilote ne dit rien.
- Distances des résultats : à vol d'oiseau, avant tout calcul.

## Validation

Validée par Théo le 2026-11-18 (« parfait, j'adore »), telle quelle.
