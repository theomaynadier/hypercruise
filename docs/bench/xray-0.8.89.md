# Radiographie des itinéraires — Hypercruise 0.8.89

2026-11-19 04:17 · moteur JVM réel, cartes E0_N40.rd5, W5_N40.rd5, sans trafic · 46 trajets.
Défauts mesurés sur les tags OSM renvoyés par le moteur pour chaque tracé (`tools/xray/analyze.cjs`).
Cartes interactives : `build/test-output/xray/…/index.html` (non versionnées, à régénérer).

## Synthèse

| Mesure (cartes affichées et Extremiling, 147 tracés) | Valeur |
|---|---|
| Tracés avec contre-sens explicite | 0 (0 m au total) |
| Tracés avec accès interdit | 0 |
| Tracés avec demi-tour (hors 300 m des extrémités) | 4 |
| Tracés avec boucle | 16 |
| Tracés avec détour suspect | 24 |
| Tracés avec > 300 m de petites routes hors extrémités | 87 |
| Petites routes hors extrémités, total | 266.8 km |
| Temps de calcul (normal) médian / max | 7 s / 32 s |
| Temps de calcul Extremiling médian / max | 3.4 s / 50.2 s |

## Par trajet

| Trajet | Carte | € (péage) | min | Rendement vs Rapide | Contre-sens | Demi-tours | Boucles | Détours | Petites routes | Villages | Feux/stops | Manœuvres /10 km | Passages autoroute |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pau-biarritz | Rapide | 24.48 (10.9) | 75.5 | — | 0 | 0 | 0 | 1 | 206 m | 2 | 9 | 1.7 | 1 |
| pau-biarritz | Éco | 9.56 (0) | 150.7 | 11.9 €/h | 0 | 0 | 0 | 0 | 469 m | 16 | 40 | 5.4 | 0 |
| pau-biarritz | Compromis | 18.17 (5.2) | 120 | 8.5 €/h | 0 | 0 | 0 | 1 | 119 m | 9 | 12 | 4 | 3 |
| pau-biarritz | Extremiling | 8.89 (0) | 161.8 | 10.8 €/h | 0 | 0 | 0 | 0 | 4131 m | 14 | 51 | 4.7 | 0 |
| biarritz-pau | Rapide | 24.99 (10.9) | 75.3 | — | 0 | 0 | 0 | 1 | 70 m | 2 | 10 | 1.1 | 1 |
| biarritz-pau | Éco | 10.52 (0) | 146.6 | 12.2 €/h | 0 | 1 | 0 | 0 | 223 m | 10 | 32 | 4.7 | 0 |
| biarritz-pau | Compromis | 19.49 (6.2) | 112.3 | 8.9 €/h | 0 | 0 | 0 | 0 | 496 m | 8 | 11 | 3.6 | 3 |
| biarritz-pau | Extremiling | 9.73 (0) | 159.3 | 10.9 €/h | 0 | 1 | 0 | 0 | 3845 m | 8 | 44 | 4.2 | 0 |
| pau-valdurenque | Rapide | 46.14 (15.5) | 184.3 | — | 0 | 0 | 1 | 1 | 185 m | 3 | 6 | 1 | 1 |
| pau-valdurenque | Éco | 23.02 (0) | 268.4 | 16.5 €/h | 0 | 0 | 0 | 1 | 526 m | 17 | 21 | 2.7 | 1 |
| pau-valdurenque | Variante | 42.27 (13.8) | 191.4 | 32.7 €/h | 0 | 0 | 0 | 2 | 329 m | 10 | 15 | 1.7 | 1 |
| pau-valdurenque | Extremiling | 21.08 (0) | 318.1 | 11.2 €/h | 0 | 0 | 1 | 1 | 10842 m | 25 | 38 | 4.4 | 2 |
| valdurenque-pau | Rapide | 45.09 (15.5) | 185.8 | — | 0 | 0 | 0 | 0 | 192 m | 5 | 7 | 1.4 | 1 |
| valdurenque-pau | Éco | 23.48 (0) | 266.9 | 16 €/h | 0 | 0 | 0 | 0 | 456 m | 14 | 23 | 3.1 | 1 |
| valdurenque-pau | Variante | 26.1 (1.7) | 254.1 | 16.7 €/h | 0 | 0 | 0 | 0 | 456 m | 15 | 17 | 3.1 | 2 |
| valdurenque-pau | Extremiling | 21.32 (0) | 314.1 | 11.1 €/h | 0 | 0 | 0 | 0 | 10626 m | 19 | 51 | 4.3 | 1 |
| orthez | Rapide | 1.27 (0) | 17.6 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 2 | 3.3 | 0 |
| orthez-retour | Rapide | 1.49 (0) | 17.4 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 2 | 2.6 | 0 |
| orthez-retour | Extremiling | 1.34 (0) | 19 | 5.6 €/h | 0 | 0 | 0 | 0 | 628 m | 1 | 2 | 3.9 | 0 |
| pau-urbain | Rapide | 0.52 (0) | 15 | — | 0 | 0 | 0 | 0 | 2060 m | 0 | 13 | 44.3 | 0 |
| urbain-pau | Rapide | 0.51 (0) | 13.9 | — | 0 | 0 | 0 | 0 | 1228 m | 0 | 14 | 34.1 | 0 |
| urbain-pau | Variante | 0.51 (0) | 14 | — | 0 | 0 | 0 | 0 | 1258 m | 0 | 14 | 34.5 | 0 |
| pau-bordeaux | Rapide | 58.25 (34) | 129.6 | — | 0 | 0 | 0 | 0 | 1110 m | 1 | 33 | 1.3 | 1 |
| pau-bordeaux | Éco | 17.59 (0) | 199.4 | 35 €/h | 0 | 0 | 0 | 0 | 212 m | 12 | 37 | 2.6 | 1 |
| pau-bordeaux | Compromis | 37.95 (16.9) | 155.2 | 47.6 €/h | 0 | 0 | 0 | 0 | 1247 m | 7 | 37 | 1.9 | 2 |
| pau-bordeaux | Extremiling | 14.32 (0) | 233.6 | 25.3 €/h | 0 | 0 | 0 | 0 | 7562 m | 9 | 66 | 3 | 1 |
| bordeaux-pau | Rapide | 59.15 (34) | 127.6 | — | 0 | 0 | 0 | 0 | 70 m | 1 | 35 | 0.7 | 1 |
| bordeaux-pau | Éco | 18.21 (0) | 198.3 | 34.7 €/h | 0 | 0 | 0 | 0 | 84 m | 12 | 31 | 2.5 | 1 |
| bordeaux-pau | Compromis | 33.56 (13.3) | 163.7 | 42.5 €/h | 0 | 0 | 0 | 0 | 70 m | 5 | 35 | 1.4 | 2 |
| bordeaux-pau | Extremiling | 15.22 (0) | 233.3 | 24.9 €/h | 0 | 0 | 0 | 0 | 9878 m | 8 | 59 | 2.7 | 1 |
| pau-toulouse | Rapide | 35.47 (13.8) | 115 | — | 0 | 0 | 0 | 0 | 183 m | 1 | 24 | 0.7 | 1 |
| pau-toulouse | Éco | 15.21 (0) | 190.8 | 16 €/h | 0 | 0 | 0 | 0 | 4544 m | 7 | 37 | 3 | 1 |
| pau-toulouse | Compromis | 29.9 (8.7) | 166 | 6.6 €/h | 0 | 0 | 0 | 0 | 69 m | 8 | 39 | 2.3 | 1 |
| pau-toulouse | Extremiling | 14.37 (0) | 203.3 | 14.3 €/h | 0 | 0 | 0 | 0 | 5542 m | 8 | 45 | 3.1 | 1 |
| toulouse-pau | Rapide | 35.51 (13.8) | 111.3 | — | 0 | 0 | 0 | 0 | 324 m | 1 | 15 | 0.8 | 1 |
| toulouse-pau | Éco | 16.79 (0) | 188 | 14.6 €/h | 0 | 0 | 0 | 0 | 588 m | 9 | 25 | 3 | 1 |
| toulouse-pau | Variante | 32.94 (11.2) | 126.5 | 10.1 €/h | 0 | 0 | 0 | 0 | 324 m | 1 | 15 | 1.3 | 2 |
| toulouse-pau | Extremiling | 15.12 (0) | 225 | 10.8 €/h | 0 | 0 | 0 | 0 | 9657 m | 10 | 47 | 4.2 | 1 |
| tarbes-toulouse | Rapide | 26.79 (9.9) | 100.6 | — | 0 | 0 | 1 | 0 | 198 m | 1 | 27 | 1 | 1 |
| tarbes-toulouse | Éco | 11.79 (0) | 152.1 | 17.5 €/h | 0 | 0 | 0 | 0 | 321 m | 16 | 31 | 1.5 | 1 |
| tarbes-toulouse | Compromis | 21.4 (4.6) | 138.2 | 8.6 €/h | 0 | 0 | 0 | 0 | 82 m | 5 | 37 | 2.2 | 2 |
| toulouse-tarbes | Rapide | 27.42 (9.9) | 98.3 | — | 0 | 0 | 1 | 0 | 342 m | 1 | 14 | 1.6 | 1 |
| toulouse-tarbes | Éco | 13.66 (0) | 182.7 | 9.8 €/h | 0 | 0 | 0 | 0 | 3325 m | 20 | 23 | 4.3 | 2 |
| toulouse-tarbes | Compromis | 22.93 (5.4) | 129.6 | 8.6 €/h | 0 | 0 | 1 | 0 | 384 m | 7 | 20 | 3 | 3 |
| toulouse-tarbes | Extremiling | 12.24 (0) | 181.8 | 10.9 €/h | 0 | 0 | 0 | 0 | 4397 m | 18 | 32 | 3.7 | 1 |
| bayonne-bordeaux | Rapide | 34.63 (13.1) | 120.8 | — | 0 | 0 | 0 | 0 | 31 m | 1 | 36 | 1.7 | 1 |
| bayonne-bordeaux | Éco | 17.89 (0) | 181.4 | 16.6 €/h | 0 | 0 | 0 | 1 | 1338 m | 12 | 41 | 2.8 | 2 |
| bayonne-bordeaux | Compromis | 24.9 (4.4) | 159 | 15.3 €/h | 0 | 0 | 0 | 0 | 1338 m | 10 | 38 | 2.5 | 1 |
| bayonne-bordeaux | Extremiling | 14.43 (0) | 250.5 | 9.3 €/h | 0 | 0 | 0 | 0 | 7861 m | 15 | 82 | 4.3 | 1 |
| bordeaux-bayonne | Rapide | 34.43 (13.1) | 117.7 | — | 0 | 0 | 0 | 0 | 12 m | 1 | 29 | 1.5 | 1 |
| bordeaux-bayonne | Éco | 17.16 (0) | 180.6 | 16.5 €/h | 0 | 0 | 0 | 0 | 215 m | 9 | 57 | 3.4 | 3 |
| bordeaux-bayonne | Compromis | 29.89 (8.7) | 130.9 | 20.6 €/h | 0 | 0 | 0 | 0 | 12 m | 3 | 32 | 1.8 | 2 |
| bordeaux-bayonne | Extremiling | 14.29 (0) | 249.2 | 9.2 €/h | 0 | 0 | 0 | 0 | 9840 m | 13 | 71 | 4.4 | 1 |
| pau-nay | Rapide | 2.31 (0) | 37.4 | — | 0 | 0 | 0 | 1 | 1017 m | 1 | 15 | 11.9 | 0 |
| pau-nay | Variante | 2.14 (0) | 38.8 | 7.3 €/h | 0 | 0 | 0 | 1 | 488 m | 1 | 21 | 12.7 | 0 |
| pau-nay | Extremiling | 1.99 (0) | 48.7 | 1.7 €/h | 0 | 0 | 0 | 1 | 5172 m | 1 | 36 | 13.4 | 0 |
| nay-pau | Rapide | 2.07 (0) | 35.3 | — | 0 | 0 | 0 | 1 | 1541 m | 1 | 3 | 13.4 | 0 |
| nay-pau | Variante | 1.87 (0) | 41.5 | 1.9 €/h | 0 | 0 | 0 | 1 | 316 m | 1 | 21 | 11.4 | 0 |
| nay-pau | Variante | 1.81 (0) | 46.3 | 1.4 €/h | 0 | 0 | 0 | 1 | 3936 m | 1 | 25 | 12.6 | 0 |
| pau-oloron | Rapide | 3.49 (0) | 52.4 | — | 0 | 0 | 0 | 0 | 52 m | 4 | 15 | 6.1 | 0 |
| pau-oloron | Variante | 3.38 (0) | 58.4 | 1.1 €/h | 0 | 0 | 0 | 0 | 739 m | 1 | 43 | 6.7 | 0 |
| pau-oloron | Variante | 3.48 (0) | 66.3 | 0 €/h | 0 | 0 | 0 | 0 | 7267 m | 1 | 46 | 7.8 | 0 |
| oloron-pau | Rapide | 3.55 (0) | 52.4 | — | 0 | 0 | 0 | 0 | 0 m | 4 | 14 | 6.4 | 0 |
| oloron-pau | Variante | 3.45 (0) | 59.6 | 0.8 €/h | 0 | 0 | 0 | 0 | 138 m | 1 | 49 | 4.8 | 0 |
| oloron-pau | Variante | 3.53 (0) | 70.6 | 0.1 €/h | 0 | 0 | 0 | 0 | 2270 m | 6 | 55 | 8.6 | 0 |
| tarbes-lourdes | Rapide | 2.34 (0) | 31.4 | — | 0 | 0 | 0 | 0 | 361 m | 3 | 12 | 9.4 | 0 |
| tarbes-lourdes | Éco | 2 (0) | 34.8 | 6 €/h | 0 | 0 | 0 | 0 | 276 m | 4 | 15 | 10.5 | 0 |
| lourdes-tarbes | Rapide | 2.05 (0) | 31.4 | — | 0 | 0 | 0 | 0 | 126 m | 2 | 11 | 8.6 | 0 |
| lourdes-tarbes | Éco | 1.7 (0) | 33.2 | 11.7 €/h | 0 | 0 | 0 | 0 | 25 m | 4 | 20 | 9.9 | 0 |
| lourdes-tarbes | Variante | 1.74 (0) | 32.6 | 15.5 €/h | 0 | 0 | 0 | 0 | 25 m | 4 | 14 | 9.5 | 0 |
| auch-condom | Rapide | 3.95 (0) | 45.8 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 10 | 3.1 | 0 |
| auch-condom | Éco | 3.65 (0) | 46.5 | — | 0 | 0 | 0 | 0 | 0 m | 3 | 6 | 4.7 | 0 |
| auch-condom | Variante | 3.8 (0) | 46.9 | 8.2 €/h | 0 | 0 | 0 | 0 | 57 m | 3 | 7 | 4.9 | 0 |
| condom-auch | Rapide | 4.22 (0) | 44.5 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 9 | 3.6 | 0 |
| condom-auch | Éco | 3.9 (0) | 48.8 | 4.5 €/h | 0 | 0 | 0 | 0 | 575 m | 4 | 11 | 5.8 | 0 |
| condom-auch | Variante | 4.01 (0) | 55.1 | 1.2 €/h | 0 | 0 | 0 | 0 | 4349 m | 3 | 11 | 5.8 | 0 |
| condom-auch | Extremiling | 3.48 (0) | 51.1 | 6.7 €/h | 0 | 0 | 0 | 0 | 398 m | 4 | 10 | 5.3 | 0 |
| pau-gourette | Rapide | 6.62 (0) | 83.1 | — | 0 | 0 | 0 | 0 | 561 m | 7 | 16 | 6.2 | 0 |
| pau-gourette | Variante | 6.43 (0) | 91.6 | 1.3 €/h | 0 | 0 | 0 | 0 | 1607 m | 4 | 46 | 8.1 | 0 |
| pau-gourette | Variante | 6.46 (0) | 92.9 | 1 €/h | 0 | 0 | 0 | 0 | 2540 m | 4 | 46 | 9.1 | 0 |
| pau-gourette | Extremiling | 6.29 (0) | 92.1 | 2.2 €/h | 0 | 0 | 0 | 0 | 1668 m | 4 | 46 | 8.1 | 0 |
| gourette-pau | échec : Aucun trajet complet compatible avec les options. Reference replay unavailable | | | | | | | | | | | | |
| tarbes-luchon | Rapide | 13.08 (3.6) | 79.4 | — | 0 | 0 | 1 | 0 | 0 m | 3 | 10 | 2 | 1 |
| tarbes-luchon | Éco | 8.33 (0) | 108.6 | 9.8 €/h | 0 | 0 | 0 | 0 | 75 m | 15 | 10 | 3.6 | 0 |
| tarbes-luchon | Compromis | 10.02 (1.1) | 90.8 | 16.1 €/h | 0 | 0 | 1 | 0 | 82 m | 4 | 15 | 3.3 | 1 |
| tarbes-luchon | Extremiling | 7.72 (0) | 120.1 | 7.9 €/h | 0 | 0 | 0 | 0 | 4593 m | 13 | 14 | 3.9 | 0 |
| luchon-tarbes | Rapide | 12.37 (3.6) | 82.9 | — | 0 | 0 | 1 | 0 | 183 m | 2 | 8 | 2.5 | 1 |
| luchon-tarbes | Éco | 7.58 (0) | 97.2 | 20.1 €/h | 0 | 0 | 1 | 0 | 193 m | 6 | 8 | 3.7 | 1 |
| luchon-tarbes | Variante | 9.37 (1.1) | 94 | 16.2 €/h | 0 | 0 | 1 | 0 | 228 m | 4 | 10 | 3.5 | 1 |
| luchon-tarbes | Extremiling | 7 (0) | 115.7 | 9.8 €/h | 0 | 0 | 0 | 0 | 4691 m | 11 | 9 | 4.4 | 1 |
| toulouse-urbain | Rapide | 1.33 (0) | 20.9 | — | 0 | 0 | 0 | 1 | 882 m | 1 | 19 | 8.4 | 1 |
| toulouse-urbain | Variante | 1.15 (0) | 37.7 | 0.6 €/h | 0 | 0 | 0 | 0 | 592 m | 0 | 63 | 19.2 | 0 |
| toulouse-urbain | Variante | 1.21 (0) | 38.3 | 0.4 €/h | 0 | 0 | 0 | 0 | 128 m | 0 | 61 | 18.2 | 0 |
| urbain-toulouse | Rapide | 1.27 (0) | 23.1 | — | 0 | 0 | 0 | 0 | 49 m | 1 | 32 | 9.2 | 1 |
| urbain-toulouse | Variante | 1.06 (0) | 36.2 | 1 €/h | 0 | 0 | 0 | 0 | 702 m | 0 | 67 | 18 | 0 |
| urbain-toulouse | Variante | 1.03 (0) | 37.5 | 1 €/h | 0 | 0 | 0 | 0 | 903 m | 0 | 68 | 15.4 | 0 |
| bayonne-anglet | Rapide | 0.53 (0) | 13.9 | — | 0 | 0 | 0 | 0 | 160 m | 0 | 11 | 22.4 | 0 |
| bayonne-anglet | Variante | 0.53 (0) | 14 | — | 0 | 0 | 0 | 0 | 74 m | 0 | 13 | 18.3 | 0 |
| bayonne-anglet | Variante | 0.53 (0) | 14 | — | 0 | 0 | 0 | 0 | 0 m | 0 | 14 | 11.3 | 0 |
| anglet-bayonne | Rapide | 0.49 (0) | 14.4 | — | 0 | 0 | 0 | 0 | 331 m | 0 | 13 | 20.4 | 0 |
| anglet-bayonne | Variante | 0.47 (0) | 14.5 | — | 0 | 0 | 0 | 0 | 0 m | 0 | 16 | 11.2 | 0 |
| pau-montpellier | échec : Aucun trajet complet compatible avec les options. operation killed by thread-priority-watchdog after 4 seconds | | | | | | | | | | | | |
| montpellier-pau | Rapide | 85.89 (34.4) | 241 | — | 0 | 2 | 0 | 0 | 483 m | 1 | 16 | 0.5 | 1 |
| montpellier-pau | Éco | 38.16 (0) | 536.1 | 9.7 €/h | 0 | 4 | 0 | 0 | 38042 m | 37 | 65 | 4.9 | 3 |
| montpellier-pau | Compromis | 60.67 (15.1) | 334.9 | 16.1 €/h | 0 | 0 | 0 | 0 | 1641 m | 17 | 51 | 1.6 | 2 |
| montpellier-pau | Extremiling | 32.95 (0) | 498.2 | 12.3 €/h | 0 | 0 | 0 | 0 | 14253 m | 40 | 89 | 3.9 | 0 |
| montdemarsan-pau | Rapide | 28.52 (16.5) | 72.6 | — | 0 | 0 | 0 | 0 | 199 m | 2 | 10 | 1.8 | 1 |
| montdemarsan-pau | Éco | 7.57 (0) | 91.9 | 65.1 €/h | 0 | 0 | 0 | 0 | 171 m | 6 | 15 | 3.9 | 0 |
| montdemarsan-pau | Compromis | 21.02 (11) | 75.1 | 180 €/h | 0 | 0 | 0 | 0 | 70 m | 2 | 19 | 2.2 | 1 |
| pau-montdemarsan | Rapide | 27.71 (16.5) | 71.2 | — | 0 | 0 | 0 | 1 | 201 m | 1 | 11 | 1.6 | 1 |
| pau-montdemarsan | Éco | 6.87 (0) | 88.9 | 70.6 €/h | 0 | 0 | 0 | 0 | 201 m | 6 | 13 | 4 | 0 |
| pau-montdemarsan | Compromis | 20.3 (11) | 73.7 | 177.8 €/h | 0 | 0 | 0 | 0 | 133 m | 1 | 11 | 2.7 | 1 |
| pau-montdemarsan | Extremiling | 6.06 (0) | 99.7 | 45.6 €/h | 0 | 0 | 0 | 0 | 1143 m | 6 | 26 | 4.6 | 0 |
| agen-toulouse | Rapide | 23.99 (10.8) | 77.9 | — | 0 | 0 | 0 | 0 | 361 m | 2 | 22 | 1.9 | 1 |
| agen-toulouse | Éco | 10.1 (0) | 146.8 | 12.1 €/h | 0 | 0 | 0 | 0 | 2757 m | 17 | 32 | 6.1 | 1 |
| agen-toulouse | Variante | 20.83 (8.2) | 96.3 | 10.3 €/h | 0 | 0 | 0 | 0 | 171 m | 6 | 31 | 2.9 | 1 |
| agen-toulouse | Extremiling | 9.17 (0) | 158.6 | 11 €/h | 0 | 0 | 0 | 0 | 2541 m | 15 | 74 | 6 | 0 |
| toulouse-agen | Rapide | 24.21 (10.8) | 80.5 | — | 0 | 0 | 0 | 0 | 403 m | 2 | 12 | 1.8 | 1 |
| toulouse-agen | Éco | 11.15 (0) | 133.2 | 14.9 €/h | 0 | 0 | 0 | 0 | 423 m | 5 | 16 | 3.1 | 1 |
| toulouse-agen | Variante | 21.06 (7.6) | 108.5 | 6.8 €/h | 0 | 0 | 1 | 0 | 380 m | 5 | 14 | 3.4 | 2 |
| toulouse-agen | Extremiling | 8.91 (0) | 174.7 | 9.7 €/h | 0 | 0 | 0 | 0 | 11411 m | 9 | 52 | 7.6 | 0 |
| dax-pau | Rapide | 14.74 (4.8) | 74.3 | — | 0 | 0 | 1 | 1 | 80 m | 1 | 13 | 2.1 | 1 |
| dax-pau | Éco | 6.94 (0) | 89 | 31.8 €/h | 0 | 0 | 0 | 0 | 880 m | 11 | 12 | 3.9 | 0 |
| dax-pau | Variante | 12.37 (3.7) | 78.8 | 31.6 €/h | 0 | 0 | 0 | 0 | 928 m | 6 | 14 | 4.4 | 1 |
| dax-pau | Extremiling | 6.21 (0) | 98.9 | 20.8 €/h | 0 | 0 | 0 | 0 | 2809 m | 11 | 32 | 4.2 | 0 |
| pau-dax | Rapide | 13.79 (4.8) | 77.3 | — | 0 | 0 | 1 | 1 | 106 m | 4 | 16 | 3.6 | 1 |
| pau-dax | Éco | 6.16 (0) | 88.5 | 40.9 €/h | 0 | 0 | 0 | 0 | 878 m | 11 | 11 | 3.9 | 0 |
| pau-dax | Variante | 11.56 (3.7) | 80.2 | 46.1 €/h | 0 | 0 | 0 | 1 | 66 m | 6 | 17 | 4.5 | 1 |
| pau-dax | Extremiling | 5.43 (0) | 98.6 | 23.5 €/h | 0 | 0 | 0 | 0 | 2809 m | 11 | 33 | 4.1 | 0 |
| carcassonne-toulouse | Rapide | 20.68 (9.9) | 69.2 | — | 0 | 0 | 0 | 0 | 720 m | 1 | 35 | 2.3 | 1 |
| carcassonne-toulouse | Éco | 8.37 (0) | 118.7 | 14.9 €/h | 0 | 0 | 0 | 0 | 1125 m | 11 | 45 | 4.9 | 1 |
| carcassonne-toulouse | Compromis | 16.02 (5.5) | 91.6 | 12.5 €/h | 0 | 0 | 0 | 1 | 873 m | 5 | 35 | 3.7 | 2 |
| carcassonne-toulouse | Extremiling | 7.63 (0) | 142.2 | 10.7 €/h | 0 | 0 | 0 | 0 | 441 m | 11 | 82 | 5.4 | 0 |
| toulouse-carcassonne | Rapide | 20.56 (9.9) | 66.3 | — | 0 | 0 | 0 | 0 | 1246 m | 1 | 14 | 1.8 | 1 |
| toulouse-carcassonne | Éco | 8.3 (0) | 115.6 | 14.9 €/h | 0 | 0 | 0 | 0 | 741 m | 9 | 31 | 5.1 | 1 |
| toulouse-carcassonne | Compromis | 16.07 (5.5) | 90.1 | 11.3 €/h | 0 | 0 | 0 | 1 | 343 m | 3 | 20 | 3.2 | 2 |
| toulouse-carcassonne | Extremiling | 7.55 (0) | 136.8 | 11.1 €/h | 0 | 0 | 0 | 0 | 2997 m | 11 | 59 | 5.2 | 1 |
| pau-biarritz-sans-peage | Rapide | 11.44 (0) | 146.1 | — | 0 | 0 | 0 | 0 | 230 m | 10 | 30 | 3.9 | 1 |
| pau-biarritz-sans-peage | Éco | 9.56 (0) | 150.7 | 24.5 €/h | 0 | 0 | 0 | 0 | 469 m | 16 | 40 | 5.4 | 0 |
| pau-biarritz-sans-peage | Variante | 9.9 (0) | 147.4 | 71.1 €/h | 0 | 0 | 0 | 0 | 291 m | 11 | 35 | 4.6 | 0 |
| pau-biarritz-sans-peage | Extremiling | 8.89 (0) | 161.8 | 9.7 €/h | 0 | 0 | 0 | 0 | 4131 m | 14 | 51 | 4.7 | 0 |
| pau-bordeaux-sans-peage | Rapide | 18.86 (0) | 194.8 | — | 0 | 0 | 0 | 0 | 212 m | 12 | 37 | 2.6 | 1 |
| pau-bordeaux-sans-peage | Éco | 15.66 (0) | 214.9 | 9.6 €/h | 0 | 0 | 0 | 0 | 1332 m | 10 | 50 | 2.8 | 1 |
| pau-bordeaux-sans-peage | Variante | 16.15 (0) | 212.8 | 9 €/h | 0 | 0 | 0 | 0 | 1258 m | 9 | 51 | 3 | 1 |
| pau-bordeaux-sans-peage | Extremiling | 14.32 (0) | 233.6 | 7 €/h | 0 | 0 | 0 | 0 | 7562 m | 9 | 66 | 3 | 1 |
| pau-valdurenque-gros-axes | Rapide | 46.12 (15.5) | 184.4 | — | 0 | 0 | 1 | 1 | 172 m | 3 | 6 | 1 | 1 |
| pau-valdurenque-gros-axes | Éco | 29.21 (3.8) | 306.8 | 8.3 €/h | 0 | 0 | 2 | 2 | 93 m | 17 | 41 | 3.2 | 2 |
| pau-valdurenque-gros-axes | Variante | ? (?) | 194 | — | 0 | 0 | 1 | 1 | 172 m | 4 | 6 | 1.3 | 2 |
| orthez-gros-axes | Rapide | 1.27 (0) | 17.6 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 2 | 3.3 | 0 |

## Règles de rendement (docs/MOTEUR-MODES.md §4.9) appliquées aux tracés trouvés

Même ensemble de tracés, rôles redistribués selon les seuils (Éco 10 €/h, Compromis 20 €/h, Extremiling 5 €/h au-delà d’Éco, garde-fous de durée). Aucun tracé n’est supprimé : on compte les rôles remplis.

| Trajet | Cartes aujourd’hui | Rôles avec les règles | Éco | Compromis | Extremiling | Remarque |
|---|---|---|---|---|---|---|
| pau-biarritz | 4 | 3 | 21.77 € · 91.5 min | — | 9.56 € · 150.7 min | Éco actuel hors garde-fou (150.7 > 123 min) ; Compromis actuel : 7.6 €/h gagnée vs Éco ; Extremiling actuel gardé : 11 €/h au-delà d’Éco |
| biarritz-pau | 4 | 3 | 23.34 € · 81.4 min | — | 10.52 € · 146.6 min | Éco actuel hors garde-fou (146.6 > 123 min) ; Compromis actuel : 7.5 €/h gagnée vs Éco ; Extremiling actuel gardé : 10.5 €/h au-delà d’Éco |
| pau-valdurenque | 4 | 3 | 23.02 € · 268.4 min | 42.27 € · 191.4 min | — | Compromis actuel : 25.5 €/h gagnée vs Éco (refusé) ; Extremiling actuel refusé : 2.3 €/h au-delà d’Éco |
| valdurenque-pau | 4 | 3 | 23.48 € · 266.9 min | 42.31 € · 194.7 min | — | Extremiling actuel refusé : 2.7 €/h au-delà d’Éco |
| orthez | 1 | 1 | — | — | — | Éco = Rapide |
| orthez-retour | 2 | 2 | — | — | 1.34 € · 19 min | Éco = Rapide |
| pau-urbain | 1 | 1 | — | — | — | Éco = Rapide |
| urbain-pau | 2 | 1 | — | — | — | Éco = Rapide |
| pau-bordeaux | 4 | 4 | 17.59 € · 199.4 min | 24.98 € · 174.5 min | 14.32 € · 233.6 min | Compromis actuel : 27.6 €/h gagnée vs Éco (refusé) |
| bordeaux-pau | 4 | 3 | 18.21 € · 198.3 min | — | 15.22 € · 233.3 min | Compromis actuel : 26.6 €/h gagnée vs Éco (refusé) |
| pau-toulouse | 4 | 2 | — | — | 15.21 € · 190.8 min | Éco actuel hors garde-fou (190.8 > 183 min) ; Éco = Rapide ; Extremiling actuel gardé : 14.3 €/h au-delà d’Éco |
| toulouse-pau | 4 | 3 | 32.94 € · 126.5 min | — | 16.79 € · 188 min | Éco actuel hors garde-fou (188 > 177 min) ; Extremiling actuel gardé : 10.9 €/h au-delà d’Éco |
| tarbes-toulouse | 3 | 3 | 11.79 € · 152.1 min | 13.22 € · 147.8 min | — | Compromis actuel : 41.5 €/h gagnée vs Éco (refusé) |
| toulouse-tarbes | 4 | 3 | 14.65 € · 150.8 min | 25.45 € · 109.5 min | — | Éco actuel hors garde-fou (182.7 > 157 min) ; Compromis actuel : 23.4 €/h gagnée vs Éco (refusé) ; Extremiling actuel refusé : 4.7 €/h au-delà d’Éco |
| bayonne-bordeaux | 4 | 3 | 17.89 € · 181.4 min | 24.9 € · 159 min | — | Extremiling actuel refusé : 3 €/h au-delà d’Éco |
| bordeaux-bayonne | 4 | 3 | 17.16 € · 180.6 min | 29.89 € · 130.9 min | — | Extremiling actuel refusé : 2.5 €/h au-delà d’Éco |
| pau-nay | 3 | 2 | — | — | 2.14 € · 38.8 min | Éco = Rapide ; Extremiling actuel refusé : 1.7 €/h au-delà d’Éco |
| nay-pau | 3 | 1 | — | — | — | Éco = Rapide |
| pau-oloron | 3 | 1 | — | — | — | Éco = Rapide |
| oloron-pau | 3 | 1 | — | — | — | Éco = Rapide |
| tarbes-lourdes | 2 | 2 | — | — | 2 € · 34.8 min | Éco actuel refusé : 6 €/h < 10 ; Éco = Rapide |
| lourdes-tarbes | 3 | 2 | 1.74 € · 32.6 min | — | — | Éco change de tracé |
| auch-condom | 3 | 2 | 3.65 € · 46.5 min | — | — |  |
| condom-auch | 4 | 2 | — | — | 3.48 € · 51.1 min | Éco actuel refusé : 4.5 €/h < 10 ; Éco = Rapide |
| pau-gourette | 4 | 1 | — | — | — | Éco = Rapide ; Extremiling actuel refusé : 2.2 €/h au-delà d’Éco |
| tarbes-luchon | 4 | 3 | 10.02 € · 90.8 min | — | 8.33 € · 108.6 min | Éco actuel refusé : 9.8 €/h < 10 ; Compromis actuel hors intervalle ; Extremiling actuel refusé : 4.7 €/h au-delà d’Éco |
| luchon-tarbes | 4 | 2 | 7.58 € · 97.2 min | — | — | Extremiling actuel refusé : 1.9 €/h au-delà d’Éco |
| toulouse-urbain | 3 | 1 | — | — | — | Éco = Rapide |
| urbain-toulouse | 3 | 1 | — | — | — | Éco = Rapide |
| bayonne-anglet | 3 | 1 | — | — | — | Éco = Rapide |
| anglet-bayonne | 2 | 2 | 0.47 € · 14.5 min | — | — |  |
| montpellier-pau | 4 | 3 | 60.67 € · 334.9 min | — | 43.52 € · 389.2 min | Éco actuel hors garde-fou (536.1 > 372 min) ; Compromis actuel hors intervalle ; Extremiling actuel gardé : 10.2 €/h au-delà d’Éco |
| montdemarsan-pau | 3 | 2 | 7.57 € · 91.9 min | — | — | Compromis actuel : 48 €/h gagnée vs Éco (refusé) |
| pau-montdemarsan | 4 | 2 | 6.87 € · 88.9 min | — | — | Compromis actuel : 53 €/h gagnée vs Éco (refusé) ; Extremiling actuel refusé : 4.5 €/h au-delà d’Éco |
| agen-toulouse | 4 | 3 | 20.83 € · 96.3 min | — | 11.24 € · 131.4 min | Éco actuel hors garde-fou (146.8 > 127 min) ; Compromis actuel : 13.7 €/h gagnée vs Éco ; Extremiling actuel gardé : 11.2 €/h au-delà d’Éco |
| toulouse-agen | 4 | 3 | 23.71 € · 80.6 min | — | 11.15 € · 133.2 min | Éco actuel hors garde-fou (133.2 > 131 min) ; Compromis actuel : 4.8 €/h gagnée vs Éco ; Extremiling actuel gardé : 9.4 €/h au-delà d’Éco |
| dax-pau | 4 | 2 | 6.94 € · 89 min | — | — | Compromis actuel : 29.2 €/h gagnée vs Éco (refusé) ; Extremiling actuel refusé : 4.4 €/h au-delà d’Éco |
| pau-dax | 4 | 2 | 6.16 € · 88.5 min | — | — | Compromis actuel : 516 €/h gagnée vs Éco (refusé) ; Extremiling actuel refusé : 4.3 €/h au-delà d’Éco |
| carcassonne-toulouse | 4 | 3 | 10.32 € · 103.3 min | — | 8.37 € · 118.7 min | Éco actuel hors garde-fou (118.7 > 114 min) ; Compromis actuel : 29.2 €/h gagnée vs Éco (refusé) ; Extremiling actuel refusé : 4.1 €/h au-delà d’Éco |
| toulouse-carcassonne | 4 | 3 | 10.15 € · 104.9 min | — | 8.3 € · 115.6 min | Éco actuel hors garde-fou (115.6 > 109 min) ; Compromis actuel : 24 €/h gagnée vs Éco (refusé) ; Extremiling actuel refusé : 4.9 €/h au-delà d’Éco |
| pau-biarritz-sans-peage | 4 | 3 | 9.9 € · 147.4 min | — | 9.56 € · 150.7 min | Éco change de tracé ; Extremiling actuel refusé : 4.2 €/h au-delà d’Éco |
| pau-bordeaux-sans-peage | 4 | 2 | — | — | 15.66 € · 214.9 min | Éco actuel refusé : 9.6 €/h < 10 ; Éco = Rapide ; Extremiling actuel gardé : 7 €/h au-delà d’Éco |
| pau-valdurenque-gros-axes | 3 | 2 | — | — | 29.21 € · 306.8 min | Éco actuel hors garde-fou (306.8 > 287 min) ; Éco = Rapide |
| orthez-gros-axes | 1 | 1 | — | — | — | Éco = Rapide |
