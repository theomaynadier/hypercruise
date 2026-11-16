# Hypercruise 0.8.29 — trafic sur les routes

Affichage orange pour l’état ralenti et rouge pour l’état bouchon sur 278 tronçons mesurés dont la géométrie routière a été appariée. Les lignes suivent les courbes et la chaussée dirigée OpenStreetMap ; les limites proviennent du référentiel Bison Futé / DIR. Le moteur, les candidats d’itinéraires, les coûts, les ETA, la caméra et la voix sont conservés. VersionCode 38, signature de mise à jour et protections R8 / JavaScript conservées.

## Précision et couverture

Une ligne représente le tronçon mesuré, pas la longueur exacte de la file. Les coordonnées des extrémités sont rapprochées d’un graphe OpenStreetMap dirigé portant la même référence de route. Les trajets incohérents, trop longs ou trop éloignés sont rejetés : aucune liaison droite artificielle ni rallongement selon une longueur supposée. 7 080 segments géométriques ont été vérifiés contre les arêtes originales et les sens du graphe. L’épaisseur suit le zoom, le trafic reste au-dessus des lignes de trajet et sous les libellés/repères du véhicule. Les points sont conservés pour les mesures sans limites ou géométrie exploitables. Les mesures inconnues, anciennes ou sans entrée restent exclues.

Couverture du trafic inchangée et partielle. Pau et toute l’A64 ne sont pas couverts. Le référentiel géométrique est embarqué : aucun appel Overpass n’est effectué par l’application. Les données de trafic continuent de venir en HTTPS de Bison Futé / DIR. Source trafic : Licence Ouverte Etalab. Géométrie : © OpenStreetMap contributors / ODbL, attribution dans l’application. Les jeux sources et la géométrie dérivée sont inclus dans cette sauvegarde.

## Validation

Parseur natif de production : 30 contrôles, 417 observations de flux officiels capturés. Test HTTPS réel Toulouse du 20/10 : 124 mesures, 34 ralentissements / bouchons dont des lignes et des points. Interface réelle Chromium testée sur un fond de géométrie OSM isolé pour contrôler le rendu, les couleurs, l’ordre sur le tracé bleu, le zoom et les petites tailles ; transport Native simulé avec la réponse officielle capturée. Pas de test sur téléphone ni sur route revendiqué.

Rejouer la géométrie : installer pyproj puis python3 tools/traffic-geometry/generate.py et python3 tools/traffic-geometry/audit.py. Vérifier le trafic : python3 tests/traffic-native/run.py [--live]. Tests JavaScript : python3 security/run-suites.py source ou apk <APK>.
