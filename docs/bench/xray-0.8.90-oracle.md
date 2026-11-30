# Radiographie des itinéraires — Hypercruise 0.8.90 (oracle)

2026-11-29 14:12 · moteur JVM réel, cartes E0_N40.rd5, W5_N40.rd5, sans trafic · 46 trajets.
Défauts mesurés sur les tags OSM renvoyés par le moteur pour chaque tracé (`tools/xray/analyze.cjs`).
Cartes interactives : `build/test-output/xray/…/index.html` (non versionnées, à régénérer).

## Synthèse

| Mesure (cartes affichées et Extremiling, 119 tracés) | Valeur |
|---|---|
| Tracés avec contre-sens explicite | 0 (0 m au total) |
| Tracés avec accès interdit | 0 |
| Tracés avec demi-tour (hors 300 m des extrémités) | 0 |
| Tracés avec boucle | 1 |
| Tracés avec détour suspect | 27 |
| Tracés avec > 300 m de petites routes hors extrémités | 53 |
| Petites routes hors extrémités, total | 50.2 km |
| Temps de calcul (normal) médian / max | 8.1 s / 70.8 s |
| Temps de calcul Extremiling médian / max | 4.9 s / 62.4 s |

## Par trajet

| Trajet | Carte | € (péage) | min | Rendement vs Rapide | Contre-sens | Demi-tours | Boucles | Détours | Petites routes | Villages | Feux/stops | Manœuvres /10 km | Passages autoroute |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pau-biarritz | Rapide | 24.49 (10.9) | 75.6 | — | 0 | 0 | 0 | 1 | 66 m | 2 | 9 | 1.6 | 1 |
| pau-biarritz | Éco | 11.03 (0) | 147.7 | 11.2 €/h | 0 | 0 | 0 | 0 | 230 m | 10 | 30 | 3.9 | 1 |
| pau-biarritz | Compromis | 18.17 (5.2) | 120 | 8.5 €/h | 0 | 0 | 0 | 1 | 119 m | 9 | 12 | 4 | 3 |
| pau-biarritz | Extremiling | 9.35 (0) | 158.8 | 10.9 €/h | 0 | 0 | 0 | 0 | 629 m | 11 | 45 | 4.4 | 0 |
| biarritz-pau | Rapide | 24.99 (10.9) | 75.3 | — | 0 | 0 | 0 | 1 | 70 m | 2 | 10 | 1.1 | 1 |
| biarritz-pau | Éco | 11.67 (0) | 147 | 11.1 €/h | 0 | 0 | 0 | 0 | 144 m | 9 | 28 | 3.8 | 1 |
| biarritz-pau | Compromis | 19.49 (6.2) | 112.3 | 8.9 €/h | 0 | 0 | 0 | 0 | 496 m | 8 | 11 | 3.6 | 3 |
| pau-valdurenque | Rapide | ? (?) | 158 | — | 0 | 0 | 0 | 1 | 84 m | 1 | 5 | 0.5 | 1 |
| pau-valdurenque | Variante | ? (?) | 158.1 | — | 0 | 0 | 0 | 2 | 84 m | 1 | 5 | 0.5 | 1 |
| pau-valdurenque | Variante | ? (?) | 164.4 | — | 0 | 0 | 0 | 1 | 163 m | 2 | 5 | 0.8 | 2 |
| pau-valdurenque | Extremiling | 21.87 (0) | 278.4 | — | 0 | 0 | 0 | 1 | 526 m | 17 | 21 | 2.7 | 1 |
| valdurenque-pau | Rapide | ? (?) | 158.6 | — | 0 | 0 | 0 | 0 | 79 m | 1 | 6 | 0.5 | 1 |
| valdurenque-pau | Variante | ? (?) | 165.8 | — | 0 | 0 | 0 | 0 | 100 m | 2 | 6 | 0.8 | 2 |
| valdurenque-pau | Variante | ? (?) | 166.4 | — | 0 | 0 | 0 | 0 | 79 m | 2 | 7 | 0.9 | 1 |
| valdurenque-pau | Extremiling | 22.21 (0) | 277.7 | — | 0 | 0 | 0 | 1 | 386 m | 16 | 21 | 3 | 1 |
| orthez | Rapide | 1.27 (0) | 17.6 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 2 | 3.3 | 0 |
| orthez-retour | Rapide | 1.49 (0) | 17.4 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 2 | 2.6 | 0 |
| pau-urbain | Rapide | 0.54 (0) | 15.1 | — | 0 | 0 | 0 | 0 | 2076 m | 0 | 13 | 37.2 | 0 |
| urbain-pau | Rapide | 0.51 (0) | 14 | — | 0 | 0 | 0 | 0 | 1229 m | 0 | 14 | 34.1 | 0 |
| pau-bordeaux | Rapide | 58.25 (34) | 129.6 | — | 0 | 0 | 0 | 0 | 1110 m | 1 | 33 | 1.4 | 1 |
| pau-bordeaux | Éco | 17.55 (0) | 199.8 | 34.8 €/h | 0 | 0 | 0 | 0 | 212 m | 12 | 35 | 2.5 | 1 |
| pau-bordeaux | Compromis | 37.98 (16.9) | 156.1 | 45.9 €/h | 0 | 0 | 0 | 0 | 1088 m | 7 | 45 | 1.8 | 2 |
| pau-bordeaux | Extremiling | 14.92 (0) | 225.6 | 27.1 €/h | 0 | 0 | 0 | 0 | 36 m | 6 | 70 | 2.4 | 1 |
| bordeaux-pau | Rapide | 59.15 (34) | 127.6 | — | 0 | 0 | 0 | 0 | 70 m | 1 | 35 | 0.7 | 1 |
| bordeaux-pau | Éco | 18.18 (0) | 199.1 | 34.4 €/h | 0 | 0 | 0 | 0 | 84 m | 12 | 33 | 2.4 | 1 |
| bordeaux-pau | Variante | 50.87 (26) | 143.2 | 31.8 €/h | 0 | 0 | 0 | 0 | 70 m | 4 | 35 | 1.1 | 2 |
| pau-toulouse | Rapide | 35.53 (13.8) | 116.9 | — | 0 | 0 | 0 | 1 | 488 m | 1 | 26 | 0.8 | 1 |
| pau-toulouse | Éco | 15.85 (0) | 188.7 | 16.4 €/h | 0 | 0 | 0 | 0 | 369 m | 9 | 44 | 2.5 | 1 |
| pau-toulouse | Variante | 33.18 (11.6) | 135.4 | 7.6 €/h | 0 | 0 | 0 | 0 | 613 m | 2 | 26 | 1.5 | 2 |
| toulouse-pau | Rapide | 35.53 (13.8) | 112.3 | — | 0 | 0 | 0 | 0 | 324 m | 1 | 19 | 0.8 | 1 |
| toulouse-pau | Éco | 16.87 (0) | 189.3 | 14.5 €/h | 0 | 0 | 0 | 0 | 588 m | 9 | 29 | 2.9 | 1 |
| toulouse-pau | Variante | 32.96 (11.2) | 127.5 | 10.1 €/h | 0 | 0 | 0 | 0 | 324 m | 1 | 19 | 1.3 | 2 |
| tarbes-toulouse | Rapide | 26.85 (9.9) | 102.4 | — | 0 | 0 | 0 | 1 | 499 m | 1 | 29 | 1.1 | 1 |
| tarbes-toulouse | Éco | 11.86 (0) | 154.6 | 17.2 €/h | 0 | 0 | 0 | 0 | 178 m | 16 | 44 | 1.5 | 1 |
| tarbes-toulouse | Compromis | 21.44 (4.6) | 139.7 | 8.7 €/h | 0 | 0 | 0 | 0 | 580 m | 5 | 34 | 2.4 | 2 |
| toulouse-tarbes | Rapide | 27.46 (9.9) | 99.8 | — | 0 | 0 | 0 | 0 | 344 m | 1 | 19 | 1.6 | 1 |
| toulouse-tarbes | Éco | 14.2 (0) | 154.6 | 14.5 €/h | 0 | 0 | 0 | 0 | 424 m | 7 | 27 | 2.3 | 1 |
| toulouse-tarbes | Variante | 24.7 (7.2) | 116.3 | 10 €/h | 0 | 0 | 0 | 0 | 384 m | 3 | 22 | 2.2 | 2 |
| bayonne-bordeaux | Rapide | 34.63 (13.1) | 120.7 | — | 0 | 0 | 0 | 0 | 31 m | 1 | 34 | 1.6 | 1 |
| bayonne-bordeaux | Éco | 17.89 (0) | 181.5 | 16.5 €/h | 0 | 0 | 0 | 1 | 1338 m | 12 | 39 | 2.8 | 2 |
| bayonne-bordeaux | Compromis | 29.1 (7.4) | 154.8 | 9.7 €/h | 0 | 0 | 0 | 1 | 1587 m | 6 | 49 | 2.5 | 3 |
| bordeaux-bayonne | Rapide | 34.57 (13.1) | 117.5 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 37 | 1.1 | 1 |
| bordeaux-bayonne | Éco | 17.41 (0) | 178.4 | 16.9 €/h | 0 | 0 | 0 | 0 | 1810 m | 10 | 44 | 2.9 | 3 |
| bordeaux-bayonne | Variante | 25.65 (4.3) | 141.9 | 21.9 €/h | 0 | 0 | 0 | 0 | 1759 m | 4 | 43 | 1.9 | 3 |
| pau-nay | Rapide | 2.48 (0) | 37.5 | — | 0 | 0 | 0 | 0 | 129 m | 1 | 8 | 9.2 | 0 |
| pau-nay | Variante | 2.32 (0) | 38.8 | 7.4 €/h | 0 | 0 | 0 | 1 | 1017 m | 1 | 20 | 13.6 | 0 |
| pau-nay | Variante | 2.34 (0) | 39.7 | 3.8 €/h | 0 | 0 | 0 | 1 | 0 m | 1 | 32 | 11 | 0 |
| nay-pau | Rapide | 2.07 (0) | 35.3 | — | 0 | 0 | 0 | 1 | 1541 m | 1 | 3 | 13.4 | 0 |
| pau-oloron | Rapide | 3.49 (0) | 52.4 | — | 0 | 0 | 0 | 0 | 52 m | 4 | 15 | 6.1 | 0 |
| oloron-pau | Rapide | 3.55 (0) | 52.5 | — | 0 | 0 | 0 | 0 | 0 m | 4 | 14 | 6.4 | 0 |
| oloron-pau | Variante | 3.49 (0) | 56.1 | 1 €/h | 0 | 0 | 0 | 0 | 544 m | 1 | 30 | 7.6 | 0 |
| oloron-pau | Extremiling | 3.45 (0) | 54 | 4 €/h | 0 | 0 | 0 | 0 | 11 m | 5 | 14 | 6.8 | 0 |
| tarbes-lourdes | Rapide | 2.34 (0) | 31.4 | — | 0 | 0 | 0 | 0 | 361 m | 3 | 13 | 9.4 | 0 |
| tarbes-lourdes | Éco | 2.01 (0) | 34.8 | 5.8 €/h | 0 | 0 | 0 | 0 | 276 m | 4 | 16 | 11.5 | 0 |
| lourdes-tarbes | Rapide | 2.05 (0) | 31.3 | — | 0 | 0 | 0 | 0 | 126 m | 2 | 12 | 8.6 | 0 |
| lourdes-tarbes | Éco | 1.72 (0) | 32.6 | 15.2 €/h | 0 | 0 | 0 | 0 | 25 m | 4 | 15 | 9.5 | 0 |
| lourdes-tarbes | Variante | 2.03 (0) | 31.4 | — | 0 | 0 | 0 | 0 | 126 m | 2 | 15 | 8.8 | 0 |
| auch-condom | Rapide | 3.95 (0) | 45.8 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 10 | 3.1 | 0 |
| auch-condom | Éco | 3.66 (0) | 46.6 | — | 0 | 0 | 0 | 0 | 8 m | 3 | 6 | 4.7 | 0 |
| condom-auch | Rapide | 4.22 (0) | 44.5 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 9 | 3.6 | 0 |
| condom-auch | Éco | 3.93 (0) | 47.9 | 5.1 €/h | 0 | 0 | 0 | 0 | 0 m | 4 | 8 | 4.6 | 0 |
| pau-gourette | Rapide | 6.62 (0) | 83.2 | — | 0 | 0 | 0 | 0 | 561 m | 7 | 16 | 6.2 | 0 |
| gourette-pau | échec : Aucun trajet complet compatible avec les options. Reference replay unavailable | | | | | | | | | | | | |
| tarbes-luchon | Rapide | 13.08 (3.6) | 79.4 | — | 0 | 0 | 0 | 0 | 0 m | 3 | 10 | 2 | 1 |
| tarbes-luchon | Éco | 9.58 (1.1) | 92.5 | 16 €/h | 0 | 0 | 0 | 0 | 82 m | 4 | 15 | 3.3 | 1 |
| tarbes-luchon | Variante | 11.42 (1.7) | 90.5 | 9 €/h | 0 | 0 | 0 | 0 | 0 m | 5 | 12 | 2.8 | 2 |
| tarbes-luchon | Extremiling | 7.79 (0) | 112 | 9.7 €/h | 0 | 0 | 0 | 0 | 75 m | 15 | 10 | 3.6 | 0 |
| luchon-tarbes | Rapide | 12.38 (3.6) | 83.5 | — | 0 | 0 | 0 | 0 | 185 m | 2 | 9 | 2.5 | 1 |
| luchon-tarbes | Éco | 7.6 (0) | 97.8 | 20.1 €/h | 0 | 0 | 0 | 0 | 195 m | 6 | 9 | 3.7 | 1 |
| luchon-tarbes | Variante | 9.38 (1.1) | 94.5 | 16.4 €/h | 0 | 0 | 0 | 0 | 230 m | 4 | 11 | 3.5 | 1 |
| toulouse-urbain | Rapide | 1.33 (0) | 20.9 | — | 0 | 0 | 0 | 1 | 882 m | 1 | 19 | 8.4 | 1 |
| urbain-toulouse | Rapide | 1.27 (0) | 23.1 | — | 0 | 0 | 0 | 0 | 48 m | 1 | 34 | 9.2 | 1 |
| bayonne-anglet | Rapide | 0.53 (0) | 14 | — | 0 | 0 | 0 | 0 | 78 m | 0 | 13 | 22.8 | 0 |
| anglet-bayonne | Rapide | 0.49 (0) | 14.4 | — | 0 | 0 | 0 | 0 | 331 m | 0 | 13 | 20.4 | 0 |
| anglet-bayonne | Variante | 0.47 (0) | 14.5 | — | 0 | 0 | 0 | 0 | 0 m | 0 | 16 | 11.2 | 0 |
| pau-montpellier | Rapide | 90.4 (42) | 230.4 | — | 0 | 0 | 1 | 0 | 1231 m | 1 | 20 | 0.6 | 1 |
| pau-montpellier | Éco | 40.54 (0) | 418.8 | 15.9 €/h | 0 | 0 | 0 | 1 | 814 m | 23 | 53 | 2 | 3 |
| pau-montpellier | Variante | 39.89 (2.4) | 430.1 | 15.2 €/h | 0 | 0 | 0 | 0 | 976 m | 30 | 54 | 3 | 2 |
| pau-montpellier | Extremiling | 33.79 (0) | 470.6 | 14.1 €/h | 0 | 0 | 0 | 0 | 994 m | 35 | 65 | 3.3 | 2 |
| montpellier-pau | Rapide | 85.87 (34.4) | 240.9 | — | 0 | 0 | 0 | 0 | 971 m | 1 | 18 | 0.4 | 1 |
| montpellier-pau | Éco | 50.12 (12) | 348 | 20 €/h | 0 | 0 | 0 | 0 | 1237 m | 12 | 31 | 1.6 | 2 |
| montpellier-pau | Compromis | 65.82 (19.2) | 304.2 | 19 €/h | 0 | 0 | 0 | 0 | 1237 m | 13 | 35 | 1 | 2 |
| montpellier-pau | Extremiling | 34.26 (0) | 476.7 | 13.1 €/h | 0 | 0 | 0 | 0 | 1504 m | 27 | 63 | 3.5 | 1 |
| montdemarsan-pau | Rapide | 28.52 (16.5) | 72.6 | — | 0 | 0 | 0 | 0 | 199 m | 2 | 10 | 1.8 | 1 |
| montdemarsan-pau | Éco | 7.58 (0) | 92.2 | 64.1 €/h | 0 | 0 | 0 | 0 | 171 m | 6 | 15 | 3.9 | 0 |
| montdemarsan-pau | Compromis | 17.44 (7.7) | 85.9 | 50 €/h | 0 | 0 | 0 | 0 | 79 m | 3 | 19 | 2.8 | 2 |
| pau-montdemarsan | Rapide | 27.71 (16.5) | 71.2 | — | 0 | 0 | 0 | 1 | 201 m | 1 | 11 | 1.6 | 1 |
| pau-montdemarsan | Éco | 6.83 (0) | 89.3 | 69.2 €/h | 0 | 0 | 0 | 0 | 201 m | 6 | 13 | 4 | 0 |
| pau-montdemarsan | Compromis | 20.29 (11) | 73.6 | 185.5 €/h | 0 | 0 | 0 | 0 | 66 m | 1 | 15 | 2.7 | 1 |
| agen-toulouse | Rapide | 24.06 (10.8) | 80.4 | — | 0 | 0 | 0 | 0 | 161 m | 2 | 35 | 1.9 | 1 |
| agen-toulouse | Éco | 11.15 (0) | 135.5 | 14.1 €/h | 0 | 0 | 0 | 0 | 294 m | 5 | 39 | 3.4 | 1 |
| agen-toulouse | Compromis | 18.57 (6) | 116 | 9.3 €/h | 0 | 0 | 0 | 1 | 194 m | 9 | 41 | 3.4 | 1 |
| toulouse-agen | Rapide | 23.71 (10.8) | 80.6 | — | 0 | 0 | 0 | 0 | 412 m | 2 | 35 | 1.7 | 1 |
| toulouse-agen | Éco | 11.27 (0) | 134.7 | 13.8 €/h | 0 | 0 | 0 | 0 | 431 m | 5 | 20 | 3.1 | 1 |
| toulouse-agen | Variante | 21.17 (8.2) | 100.7 | 7.6 €/h | 0 | 0 | 0 | 0 | 496 m | 6 | 20 | 2.5 | 1 |
| dax-pau | Rapide | 14.74 (4.8) | 74.3 | — | 0 | 0 | 0 | 1 | 80 m | 1 | 13 | 2.1 | 1 |
| dax-pau | Éco | 6.9 (0) | 89.3 | 31.4 €/h | 0 | 0 | 0 | 0 | 880 m | 11 | 12 | 3.9 | 0 |
| dax-pau | Variante | 12.37 (3.7) | 78.8 | 31.6 €/h | 0 | 0 | 0 | 0 | 928 m | 6 | 14 | 4.4 | 1 |
| pau-dax | Rapide | 13.79 (4.8) | 77.3 | — | 0 | 0 | 0 | 1 | 106 m | 4 | 16 | 3.6 | 1 |
| pau-dax | Éco | 6.14 (0) | 89.3 | 38.2 €/h | 0 | 0 | 0 | 0 | 121 m | 11 | 15 | 4 | 0 |
| pau-dax | Variante | 11.56 (3.7) | 80.2 | 46.1 €/h | 0 | 0 | 0 | 1 | 66 m | 6 | 17 | 4.5 | 1 |
| carcassonne-toulouse | Rapide | 20.68 (9.9) | 69.2 | — | 0 | 0 | 0 | 0 | 719 m | 1 | 36 | 2.3 | 1 |
| carcassonne-toulouse | Éco | 10.01 (1.7) | 104.6 | 18.1 €/h | 0 | 0 | 0 | 0 | 804 m | 7 | 42 | 3.5 | 1 |
| carcassonne-toulouse | Compromis | 16.02 (5.5) | 91.6 | 12.5 €/h | 0 | 0 | 0 | 1 | 872 m | 5 | 36 | 3.7 | 2 |
| carcassonne-toulouse | Extremiling | 7.67 (0) | 123.7 | 14.3 €/h | 0 | 0 | 0 | 0 | 1124 m | 11 | 46 | 4.9 | 1 |
| toulouse-carcassonne | Rapide | 20.63 (9.9) | 67.9 | — | 0 | 0 | 0 | 0 | 315 m | 1 | 24 | 1.8 | 1 |
| toulouse-carcassonne | Éco | 10.72 (2.4) | 98.8 | 19.2 €/h | 0 | 0 | 0 | 0 | 379 m | 3 | 28 | 3.1 | 1 |
| toulouse-carcassonne | Compromis | 16.94 (6.9) | 76.8 | 24.9 €/h | 0 | 0 | 0 | 0 | 561 m | 1 | 24 | 2.8 | 1 |
| toulouse-carcassonne | Extremiling | 7.59 (0) | 121.7 | 14.5 €/h | 0 | 0 | 0 | 0 | 741 m | 9 | 35 | 5.1 | 1 |
| pau-biarritz-sans-peage | Rapide | 11.35 (0) | 146.7 | — | 0 | 0 | 0 | 0 | 230 m | 10 | 30 | 3.9 | 1 |
| pau-biarritz-sans-peage | Éco | 9.77 (0) | 148.2 | 63.2 €/h | 0 | 0 | 0 | 0 | 291 m | 11 | 35 | 4.6 | 0 |
| pau-biarritz-sans-peage | Variante | 10.06 (0) | 153.9 | 10.7 €/h | 0 | 0 | 0 | 0 | 629 m | 11 | 45 | 4.4 | 0 |
| pau-bordeaux-sans-peage | Rapide | 18.77 (0) | 195.4 | — | 0 | 0 | 0 | 0 | 212 m | 12 | 35 | 2.5 | 1 |
| pau-bordeaux-sans-peage | Éco | 16.09 (0) | 210.9 | 10.4 €/h | 0 | 0 | 0 | 0 | 1088 m | 9 | 57 | 2.5 | 1 |
| pau-bordeaux-sans-peage | Variante | 16.53 (0) | 212 | 8.1 €/h | 0 | 0 | 0 | 0 | 36 m | 6 | 67 | 2.5 | 1 |
| pau-valdurenque-gros-axes | Rapide | ? (?) | 158 | — | 0 | 0 | 0 | 1 | 84 m | 1 | 5 | 0.5 | 1 |
| pau-valdurenque-gros-axes | Variante | ? (?) | 158.1 | — | 0 | 0 | 0 | 2 | 84 m | 1 | 5 | 0.5 | 1 |
| pau-valdurenque-gros-axes | Variante | ? (?) | 166.8 | — | 0 | 0 | 0 | 1 | 84 m | 4 | 9 | 0.8 | 2 |
| pau-valdurenque-gros-axes | Extremiling | 30.54 (6.6) | 279.9 | — | 0 | 0 | 0 | 2 | 122 m | 9 | 23 | 2.9 | 2 |
| orthez-gros-axes | Rapide | 1.27 (0) | 17.6 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 2 | 3.3 | 0 |

## Règles de rendement (docs/MOTEUR-MODES.md §4.9) appliquées aux tracés trouvés

Même ensemble de tracés, rôles redistribués selon les seuils (Éco 10 €/h, Compromis 20 €/h, Extremiling 5 €/h au-delà d’Éco, garde-fous de durée). Aucun tracé n’est supprimé : on compte les rôles remplis.

| Trajet | Cartes aujourd’hui | Rôles avec les règles | Éco | Compromis | Extremiling | Remarque |
|---|---|---|---|---|---|---|
| pau-biarritz | 4 | 4 | 21.77 € · 91.6 min | 23.17 € · 84 min | 11.03 € · 147.7 min | Éco actuel hors garde-fou (147.7 > 123 min) ; Compromis actuel : 7.6 €/h gagnée vs Éco ; Extremiling actuel gardé : 11.1 €/h au-delà d’Éco |
| biarritz-pau | 3 | 3 | 24.38 € · 77.8 min | — | 11.67 € · 147 min | Éco actuel hors garde-fou (147 > 123 min) ; Compromis actuel : 8.5 €/h gagnée vs Éco |
| pau-valdurenque | 4 | 1 | — | — | — | Éco = Rapide ; Extremiling actuel = tracé Éco ou plus rapide |
| valdurenque-pau | 4 | 1 | — | — | — | Éco = Rapide ; Extremiling actuel = tracé Éco ou plus rapide |
| orthez | 1 | 1 | — | — | — | Éco = Rapide |
| orthez-retour | 1 | 1 | — | — | — | Éco = Rapide |
| pau-urbain | 1 | 1 | — | — | — | Éco = Rapide |
| urbain-pau | 1 | 1 | — | — | — | Éco = Rapide |
| pau-bordeaux | 4 | 3 | 17.55 € · 199.8 min | — | 14.92 € · 225.6 min | Compromis actuel : 28.1 €/h gagnée vs Éco (refusé) |
| bordeaux-pau | 3 | 2 | 18.18 € · 199.1 min | — | — | Compromis actuel : 81.9 €/h gagnée vs Éco (refusé) |
| pau-toulouse | 3 | 2 | — | — | 15.85 € · 188.7 min | Éco actuel hors garde-fou (188.7 > 185 min) ; Éco = Rapide |
| toulouse-pau | 3 | 3 | 32.96 € · 127.5 min | — | 16.87 € · 189.3 min | Éco actuel hors garde-fou (189.3 > 178 min) |
| tarbes-toulouse | 3 | 2 | 11.86 € · 154.6 min | — | — | Compromis actuel : 38.6 €/h gagnée vs Éco (refusé) |
| toulouse-tarbes | 3 | 3 | 14.2 € · 154.6 min | 25.49 € · 111.1 min | — | Compromis actuel : 16.5 €/h gagnée vs Éco |
| bayonne-bordeaux | 3 | 3 | 17.89 € · 181.5 min | 30.32 € · 136.2 min | — | Compromis actuel : 25.2 €/h gagnée vs Éco (refusé) |
| bordeaux-bayonne | 3 | 3 | 17.41 € · 178.4 min | 30.29 € · 134.1 min | — | Compromis actuel : 16.2 €/h gagnée vs Éco |
| pau-nay | 3 | 2 | — | — | 2.32 € · 38.8 min | Éco = Rapide |
| nay-pau | 1 | 1 | — | — | — | Éco = Rapide |
| pau-oloron | 1 | 1 | — | — | — | Éco = Rapide |
| oloron-pau | 3 | 1 | — | — | — | Éco = Rapide ; Extremiling actuel refusé : 4 €/h au-delà d’Éco |
| tarbes-lourdes | 2 | 2 | — | — | 2.01 € · 34.8 min | Éco actuel refusé : 5.8 €/h < 10 ; Éco = Rapide |
| lourdes-tarbes | 3 | 2 | 1.72 € · 32.6 min | — | — |  |
| auch-condom | 2 | 2 | 3.66 € · 46.6 min | — | — |  |
| condom-auch | 2 | 2 | — | — | 3.93 € · 47.9 min | Éco actuel refusé : 5.1 €/h < 10 ; Éco = Rapide |
| pau-gourette | 1 | 1 | — | — | — | Éco = Rapide |
| tarbes-luchon | 4 | 3 | 9.58 € · 92.5 min | — | 7.79 € · 112 min |  |
| luchon-tarbes | 3 | 2 | 7.6 € · 97.8 min | — | — |  |
| toulouse-urbain | 1 | 1 | — | — | — | Éco = Rapide |
| urbain-toulouse | 1 | 1 | — | — | — | Éco = Rapide |
| bayonne-anglet | 1 | 1 | — | — | — | Éco = Rapide |
| anglet-bayonne | 2 | 2 | 0.47 € · 14.5 min | — | — |  |
| pau-montpellier | 4 | 2 | — | — | 40.54 € · 418.8 min | Éco actuel hors garde-fou (418.8 > 356 min) ; Éco = Rapide ; Extremiling actuel gardé : 14.1 €/h au-delà d’Éco |
| montpellier-pau | 4 | 2 | 50.12 € · 348 min | — | — | Compromis actuel : 21.5 €/h gagnée vs Éco (refusé) ; Extremiling actuel gardé : 7.4 €/h au-delà d’Éco |
| montdemarsan-pau | 3 | 2 | 7.58 € · 92.2 min | — | — | Compromis actuel : 93.9 €/h gagnée vs Éco (refusé) |
| pau-montdemarsan | 3 | 2 | 6.83 € · 89.3 min | — | — | Compromis actuel : 51.4 €/h gagnée vs Éco (refusé) |
| agen-toulouse | 3 | 3 | 20.89 € · 98.4 min | — | 11.15 € · 135.5 min | Éco actuel hors garde-fou (135.5 > 131 min) ; Compromis actuel : 7.9 €/h gagnée vs Éco |
| toulouse-agen | 3 | 2 | — | — | 11.27 € · 134.7 min | Éco actuel hors garde-fou (134.7 > 131 min) ; Éco = Rapide |
| dax-pau | 3 | 2 | 6.9 € · 89.3 min | — | — | Compromis actuel : 35.5 €/h gagnée vs Éco (refusé) |
| pau-dax | 3 | 2 | 6.14 € · 89.3 min | — | — | Compromis actuel : 158 €/h gagnée vs Éco (refusé) |
| carcassonne-toulouse | 4 | 3 | 10.01 € · 104.6 min | — | 7.67 € · 123.7 min | Compromis actuel : 27.7 €/h gagnée vs Éco (refusé) |
| toulouse-carcassonne | 4 | 4 | 10.72 € · 98.8 min | 16.94 € · 76.8 min | 7.59 € · 121.7 min |  |
| pau-biarritz-sans-peage | 3 | 2 | 9.77 € · 148.2 min | — | — |  |
| pau-bordeaux-sans-peage | 3 | 2 | 16.09 € · 210.9 min | — | — |  |
| pau-valdurenque-gros-axes | 4 | 1 | — | — | — | Éco = Rapide ; Extremiling actuel = tracé Éco ou plus rapide |
| orthez-gros-axes | 1 | 1 | — | — | — | Éco = Rapide |
