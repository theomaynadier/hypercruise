# Hypercruise 0.8.28 — observations de trafic

Couche visuelle indépendante, activée par défaut, bouton voiture sur la carte. Points orange/rouges à la position officielle du début des tronçons mesurés ; aucune longueur de file inventée. Détails au toucher, source et heure, activation/désactivation mémorisée. Rafraîchissement 60 s, cache réseau 60 s, péremption 15 min, arrêt des requêtes en arrière-plan. Aucun calcul de route, coût, classement, ETA ou recalcul influencé. Voix 0.8.27 conservée.

## Couverture et données

Données Bison Futé / DIR sous Licence Ouverte Etalab, DATEX II, HTTPS sans identifiants. Géoréférencement QTV refDir.csv du 19/10/2026 ; 806 références de stations (certains identifiants sont partagés entre flux), 9 flux. Position Lambert-93 EPSG:2154 convertie en WGS84. Le CSV a 20 colonnes en en-tête mais 19 par ligne : l'axe est colonne 3 et x/y de début 14/15. Coordonnées vérifiées dans les bornes françaises et sur l'A620 (1.421673, 43.644032).

Couverture partielle Toulouse, Caen, Rouen, Marseille, Lyon, Grenoble, Saint-Étienne, Centre-Ouest/Massif central. Aucun point présenté comme flux national complet : Pau et l'ensemble de l'A64 ne sont pas couverts. Les états inconnus, les références non localisables, les mesures sans fuseau ou avec zéro valeur d'entrée sont écartés. Certains flux peuvent donc n'avoir aucune observation exploitable même si des stations sont référencées. Une absence de signalement ne signifie jamais absence de bouchon.

Les observations sont des points, pas des lignes de trafic couvrant le réseau comme chez un fournisseur commercial. Une couverture plus large nécessitera un autre fournisseur et ses droits d'accès.

## Validation

Tests JVM sur le parseur exact de production et flux officiels capturés ; appel HTTPS réel Toulouse avec le même code de production. Tests JS de fraîcheur, absence de données, retour d'arrière-plan, activation, couche séparée. Tests Chromium sur interface réelle avec réponse de trafic capturée ; transport du bridge simulé. Régressions routage, caméra, mouvement, vitesse et voix exécutées sur les ressources APK transformées. Signature de mise à jour conservée, versionCode 37. Pas de test sur téléphone ou sur route revendiqué.

Rejouer : `python3 tests/traffic-native/run.py` ; ajouter `--live` pour le réseau. `node tests/traffic-0828.cjs` et `python3 security/run-suites.py apk output/Hypercruise-0.8.28-HARDENED.apk`.
