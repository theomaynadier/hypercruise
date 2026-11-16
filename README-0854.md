# Hypercruise 0.8.54 — flèches blanches de navigation

APK Android fr.hypercruise.app, versionCode 63. Même certificat de signature que les versions précédentes.

Les prochains virages portent maintenant une flèche blanche avec un contour bleu foncé fin. Le corps de la flèche suit la géométrie réelle du tracé projeté à l’écran, y compris en perspective 3D et lors des rotations de carte.

La pointe conserve une taille de 12 pixels CSS au dézoom. Lorsque le virage devient trop petit pour afficher un corps lisible, la pointe seule conserve l’indication de sens. Il n’y a pas de seuil de zoom masquant arbitrairement les flèches. Les repères proches sont espacés automatiquement, avec au plus trois flèches simultanées. Les portions droites gardent une indication de direction lorsqu’aucune manœuvre n’est visible.

Les repères suivent l’avancement et le nouveau trajet après recalcul ; ils disparaissent à l’arrivée et à l’arrêt de la navigation. Le calque laisse passer les gestes de carte. Les marqueurs restent au-dessus des flèches.

Il s’agit d’une modification de présentation. Le moteur de calcul, les profils routiers, les estimations, les tarifs et les seuils de trafic sont ceux de la version 0.8.53. Les trajets précédemment sauvegardés restent compatibles.

## Vérifications

- Tests de géométrie, sens de sortie de virage, pointe de taille constante à quatre échelles, suppression des chevauchements, limites d’écran, arrivée, trajet vide et portion droite.
- Rendu réel MapLibre/SVG aux zooms 6, 8, 12, 14, 16 et 17, inclinaison à 55°, rotation, pixels blancs présents et taille minimale ; rechargement du style, arrivée, arrêt et nouveau tracé.
- Tests sur les fichiers extraits de l’APK signé : flèches effectivement créées par l’application en navigation ; caméra libre, déplacement, zoom, rotation et inclinaison tactiles, mises à jour GPS et recentrage explicite. Les réponses natives Android sont simulées pour ces tests d’interface.
- Vérifications de non-régression : position/caméra, trafic sous le bleu, seuils visuels du trafic, absence des anciens plafonds et des doublons de géométrie selon la vitesse.
- APK signé ; 23 fichiers JavaScript de premier niveau et 192 ressources protégées par les contrôles d’intégrité.

Installation sur téléphone et essai en voiture non réalisés ici. Les captures de tests restent internes et ne font pas partie de la sauvegarde.

La sauvegarde contient les sources et les tests, sans cartes, SDK, dépendances installées, sorties de compilation ou secrets de signature. La clé de signature privée existante est nécessaire pour reconstruire une mise à jour compatible.
