# Menu, bilan, réglages — maquette précise (labo, 2026-11-18)

`npm run lab` → http://localhost:8800/lab/maquettes/compte/ · capture `design/captures/compte-maquette-1.png`.

## Décisions

- **Menu** : feuille du bas ouverte depuis le copilote (avatar de l'accueil). En tête, le copilote et ton
  véhicule ; le mois en bloc violet (ouvre le bilan) ; deux groupes de lignes (usage, technique).
  « Mon véhicule » devient une entrée directe.
- **Bilan** : page plein écran ; le mois en héros violet avec la barre d'objectif et le copilote ;
  deux chiffres (carburant en moins, km en Éco) ; les semaines en barres vertes ; les derniers trajets
  avec leur couleur et leur gain.
- **Réglages** : la voiture d'abord, en carte violette (conso, prix, masse) ; puis préférences de trajet,
  affichage et guidage (thème Auto / Jour / Nuit, voix, radars), cartes installées. Interrupteurs violets
  (action), jamais verts (le vert est réservé à l'Éco et à l'argent).
- Les longs textes explicatifs des réglages actuels passent dans « Le moteur et les estimations » ou en
  sous-titre d'une ligne.

## Limites

- « Carburant en moins » et « km en Éco » : à calculer à partir des trajets terminés ; les litres ne sont
  pas encore enregistrés par trajet (donnée nouvelle).
