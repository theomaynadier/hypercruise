# Radiographie des itinéraires — Hypercruise 0.8.90 (passe faite avant le changement de numéro, code identique)

2026-11-19 04:57 · moteur JVM réel, cartes E0_N40.rd5, W5_N40.rd5, sans trafic · 46 trajets.
Défauts mesurés sur les tags OSM renvoyés par le moteur pour chaque tracé (`tools/xray/analyze.cjs`).
Cartes interactives : `build/test-output/xray/…/index.html` (non versionnées, à régénérer).

## Synthèse

| Mesure (cartes affichées et Extremiling, 113 tracés) | Valeur |
|---|---|
| Tracés avec contre-sens explicite | 0 (0 m au total) |
| Tracés avec accès interdit | 0 |
| Tracés avec demi-tour (hors 300 m des extrémités) | 1 |
| Tracés avec boucle | 0 |
| Tracés avec détour suspect | 22 |
| Tracés avec > 300 m de petites routes hors extrémités | 49 |
| Petites routes hors extrémités, total | 46.3 km |
| Temps de calcul (normal) médian / max | 7.7 s / 57.5 s |
| Temps de calcul Extremiling médian / max | 4.3 s / 53.3 s |

## Par trajet

| Trajet | Carte | € (péage) | min | Rendement vs Rapide | Contre-sens | Demi-tours | Boucles | Détours | Petites routes | Villages | Feux/stops | Manœuvres /10 km | Passages autoroute |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| pau-biarritz | Rapide | 24.48 (10.9) | 75.6 | — | 0 | 0 | 0 | 1 | 66 m | 2 | 9 | 1.6 | 1 |
| pau-biarritz | Éco | 11.07 (0) | 147.3 | 11.2 €/h | 0 | 0 | 0 | 0 | 230 m | 10 | 30 | 3.9 | 1 |
| pau-biarritz | Compromis | 18.17 (5.2) | 120 | 8.5 €/h | 0 | 0 | 0 | 1 | 119 m | 9 | 12 | 4 | 3 |
| pau-biarritz | Extremiling | 9.35 (0) | 158.7 | 10.9 €/h | 0 | 0 | 0 | 0 | 629 m | 11 | 45 | 4.4 | 0 |
| biarritz-pau | Rapide | 24.99 (10.9) | 75.3 | — | 0 | 0 | 0 | 1 | 70 m | 2 | 10 | 1.1 | 1 |
| biarritz-pau | Éco | 11.71 (0) | 146.7 | 11.2 €/h | 0 | 0 | 0 | 0 | 144 m | 9 | 28 | 3.8 | 1 |
| biarritz-pau | Compromis | 19.49 (6.2) | 112.3 | 8.9 €/h | 0 | 0 | 0 | 0 | 496 m | 8 | 11 | 3.6 | 3 |
| pau-valdurenque | Rapide | 46.14 (15.5) | 184.3 | — | 0 | 0 | 0 | 1 | 185 m | 3 | 6 | 1 | 1 |
| pau-valdurenque | Éco | 23.02 (0) | 268.4 | 16.5 €/h | 0 | 0 | 0 | 1 | 526 m | 17 | 21 | 2.7 | 1 |
| pau-valdurenque | Variante | 43.75 (13.3) | 202.7 | 7.8 €/h | 0 | 0 | 0 | 1 | 323 m | 5 | 7 | 1.4 | 2 |
| valdurenque-pau | Rapide | 45.09 (15.5) | 185.8 | — | 0 | 0 | 0 | 0 | 192 m | 5 | 7 | 1.4 | 1 |
| valdurenque-pau | Éco | 23.48 (0) | 266.9 | 16 €/h | 0 | 0 | 0 | 0 | 456 m | 14 | 23 | 3.1 | 1 |
| valdurenque-pau | Variante | 26.18 (1.7) | 253.4 | 16.8 €/h | 0 | 0 | 0 | 0 | 456 m | 13 | 17 | 3.1 | 1 |
| orthez | Rapide | 1.27 (0) | 17.6 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 2 | 3.3 | 0 |
| orthez-retour | Rapide | 1.49 (0) | 17.4 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 2 | 2.6 | 0 |
| pau-urbain | Rapide | 0.53 (0) | 15.1 | — | 0 | 0 | 0 | 0 | 2063 m | 0 | 13 | 39.5 | 0 |
| urbain-pau | Rapide | 0.51 (0) | 13.9 | — | 0 | 0 | 0 | 0 | 1228 m | 0 | 14 | 34.1 | 0 |
| pau-bordeaux | Rapide | 58.25 (34) | 129.6 | — | 0 | 0 | 0 | 0 | 1110 m | 1 | 33 | 1.3 | 1 |
| pau-bordeaux | Éco | 17.59 (0) | 199.4 | 35 €/h | 0 | 0 | 0 | 0 | 212 m | 12 | 37 | 2.6 | 1 |
| pau-bordeaux | Compromis | 37.98 (16.9) | 156 | 46.1 €/h | 0 | 0 | 0 | 0 | 1088 m | 7 | 45 | 1.7 | 2 |
| pau-bordeaux | Extremiling | 14.93 (0) | 226 | 27 €/h | 0 | 0 | 0 | 0 | 36 m | 6 | 71 | 2.3 | 1 |
| bordeaux-pau | Rapide | 59.15 (34) | 127.6 | — | 0 | 0 | 0 | 0 | 70 m | 1 | 35 | 0.7 | 1 |
| bordeaux-pau | Éco | 18.21 (0) | 198.3 | 34.7 €/h | 0 | 0 | 0 | 0 | 84 m | 12 | 31 | 2.5 | 1 |
| bordeaux-pau | Variante | 50.87 (26) | 143.2 | 31.8 €/h | 0 | 0 | 0 | 0 | 70 m | 4 | 35 | 1.1 | 2 |
| pau-toulouse | Rapide | 35.48 (13.8) | 115.3 | — | 0 | 0 | 0 | 0 | 66 m | 1 | 29 | 0.6 | 1 |
| pau-toulouse | Éco | 15.74 (0) | 186.1 | 16.7 €/h | 0 | 0 | 0 | 0 | 369 m | 9 | 36 | 2.5 | 1 |
| pau-toulouse | Variante | 33.09 (11.6) | 133.7 | 7.8 €/h | 0 | 0 | 0 | 0 | 204 m | 3 | 30 | 1.2 | 2 |
| toulouse-pau | Rapide | 35.51 (13.8) | 111.3 | — | 0 | 0 | 0 | 0 | 324 m | 1 | 15 | 0.8 | 1 |
| toulouse-pau | Éco | 16.79 (0) | 188 | 14.6 €/h | 0 | 0 | 0 | 0 | 588 m | 9 | 25 | 3 | 1 |
| toulouse-pau | Variante | 32.94 (11.2) | 126.5 | 10.1 €/h | 0 | 0 | 0 | 0 | 324 m | 1 | 15 | 1.3 | 2 |
| tarbes-toulouse | Rapide | 26.8 (9.9) | 100.9 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 32 | 0.9 | 1 |
| tarbes-toulouse | Éco | 11.81 (0) | 152.5 | 17.4 €/h | 0 | 0 | 0 | 0 | 178 m | 16 | 36 | 1.5 | 1 |
| tarbes-toulouse | Compromis | 21.4 (4.6) | 138.2 | 8.7 €/h | 0 | 0 | 0 | 0 | 82 m | 5 | 37 | 2.2 | 2 |
| toulouse-tarbes | Rapide | 27.42 (9.9) | 98.3 | — | 0 | 0 | 0 | 0 | 342 m | 1 | 14 | 1.6 | 1 |
| toulouse-tarbes | Éco | 14.13 (0) | 153.4 | 14.5 €/h | 0 | 0 | 0 | 0 | 425 m | 7 | 23 | 2.3 | 1 |
| toulouse-tarbes | Variante | 24.66 (7.2) | 114.7 | 10.1 €/h | 0 | 0 | 0 | 0 | 382 m | 3 | 17 | 2.2 | 2 |
| bayonne-bordeaux | Rapide | 34.63 (13.1) | 120.8 | — | 0 | 0 | 0 | 0 | 31 m | 1 | 36 | 1.7 | 1 |
| bayonne-bordeaux | Éco | 17.89 (0) | 181.4 | 16.6 €/h | 0 | 0 | 0 | 1 | 1338 m | 12 | 41 | 2.8 | 2 |
| bayonne-bordeaux | Compromis | 29.08 (7.4) | 154.7 | 9.8 €/h | 0 | 0 | 0 | 1 | 1587 m | 6 | 51 | 2.6 | 3 |
| bordeaux-bayonne | Rapide | 34.57 (13.1) | 117 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 35 | 1.1 | 1 |
| bordeaux-bayonne | Éco | 17.4 (0) | 178 | 16.9 €/h | 0 | 0 | 0 | 0 | 1810 m | 10 | 42 | 3 | 3 |
| bordeaux-bayonne | Variante | 25.64 (4.3) | 141.3 | 22 €/h | 0 | 0 | 0 | 0 | 1759 m | 4 | 41 | 1.9 | 3 |
| pau-nay | Rapide | 2.48 (0) | 37.5 | — | 0 | 0 | 0 | 0 | 129 m | 1 | 8 | 9.2 | 0 |
| pau-nay | Variante | 2.32 (0) | 38.8 | 7.4 €/h | 0 | 0 | 0 | 1 | 1017 m | 1 | 20 | 13.6 | 0 |
| pau-nay | Variante | 2.34 (0) | 39.6 | 4 €/h | 0 | 0 | 0 | 1 | 0 m | 1 | 32 | 11 | 0 |
| nay-pau | Rapide | 2.07 (0) | 35.3 | — | 0 | 0 | 0 | 1 | 1541 m | 1 | 3 | 13.4 | 0 |
| pau-oloron | Rapide | 3.49 (0) | 52.4 | — | 0 | 0 | 0 | 0 | 52 m | 4 | 15 | 6.1 | 0 |
| oloron-pau | Rapide | 3.55 (0) | 52.4 | — | 0 | 0 | 0 | 0 | 0 m | 4 | 14 | 6.4 | 0 |
| tarbes-lourdes | Rapide | 2.34 (0) | 31.4 | — | 0 | 0 | 0 | 0 | 361 m | 3 | 12 | 9.4 | 0 |
| tarbes-lourdes | Éco | 2.01 (0) | 34.8 | 5.8 €/h | 0 | 0 | 0 | 0 | 276 m | 4 | 15 | 11.5 | 0 |
| lourdes-tarbes | Rapide | 2.05 (0) | 31.4 | — | 0 | 0 | 0 | 0 | 126 m | 2 | 11 | 8.6 | 0 |
| lourdes-tarbes | Éco | 1.72 (0) | 32.6 | 16.5 €/h | 0 | 0 | 0 | 0 | 25 m | 4 | 14 | 9.5 | 0 |
| lourdes-tarbes | Variante | 2.03 (0) | 31.5 | — | 0 | 0 | 0 | 0 | 126 m | 2 | 14 | 8.8 | 0 |
| auch-condom | Rapide | 3.95 (0) | 45.8 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 10 | 3.1 | 0 |
| auch-condom | Éco | 3.66 (0) | 46.6 | — | 0 | 0 | 0 | 0 | 8 m | 3 | 6 | 4.7 | 0 |
| condom-auch | Rapide | 4.22 (0) | 44.5 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 9 | 3.6 | 0 |
| condom-auch | Éco | 3.93 (0) | 47.9 | 5.1 €/h | 0 | 0 | 0 | 0 | 0 m | 4 | 8 | 4.6 | 0 |
| pau-gourette | Rapide | 6.62 (0) | 83.1 | — | 0 | 0 | 0 | 0 | 561 m | 7 | 16 | 6.2 | 0 |
| gourette-pau | échec : Aucun trajet complet compatible avec les options. Reference replay unavailable | | | | | | | | | | | | |
| tarbes-luchon | Rapide | 13.08 (3.6) | 79.4 | — | 0 | 0 | 0 | 0 | 0 m | 3 | 10 | 2 | 1 |
| tarbes-luchon | Éco | 9.58 (1.1) | 92.5 | 16 €/h | 0 | 0 | 0 | 0 | 82 m | 4 | 15 | 3.3 | 1 |
| tarbes-luchon | Variante | 11.42 (1.7) | 90.5 | 9 €/h | 0 | 0 | 0 | 0 | 0 m | 5 | 12 | 2.8 | 2 |
| tarbes-luchon | Extremiling | 7.8 (0) | 112.1 | 9.7 €/h | 0 | 0 | 0 | 0 | 75 m | 15 | 10 | 3.6 | 0 |
| luchon-tarbes | Rapide | 12.37 (3.6) | 82.9 | — | 0 | 0 | 0 | 0 | 183 m | 2 | 8 | 2.5 | 1 |
| luchon-tarbes | Éco | 7.58 (0) | 97.2 | 20.1 €/h | 0 | 0 | 0 | 0 | 193 m | 6 | 8 | 3.7 | 1 |
| luchon-tarbes | Variante | 9.37 (1.1) | 94 | 16.2 €/h | 0 | 0 | 0 | 0 | 228 m | 4 | 10 | 3.5 | 1 |
| toulouse-urbain | Rapide | 1.33 (0) | 20.9 | — | 0 | 0 | 0 | 1 | 882 m | 1 | 19 | 8.4 | 1 |
| urbain-toulouse | Rapide | 1.27 (0) | 23.1 | — | 0 | 0 | 0 | 0 | 49 m | 1 | 32 | 9.2 | 1 |
| bayonne-anglet | Rapide | 0.53 (0) | 14 | — | 0 | 0 | 0 | 0 | 74 m | 0 | 13 | 18.3 | 0 |
| anglet-bayonne | Rapide | 0.49 (0) | 14.4 | — | 0 | 0 | 0 | 0 | 331 m | 0 | 13 | 20.4 | 0 |
| anglet-bayonne | Variante | 0.47 (0) | 14.5 | — | 0 | 0 | 0 | 0 | 0 m | 0 | 16 | 11.2 | 0 |
| pau-montpellier | Rapide | 90.4 (42) | 229.9 | — | 0 | 1 | 0 | 0 | 1912 m | 1 | 16 | 0.7 | 1 |
| pau-montpellier | Éco | 40.46 (0) | 417.2 | 16 €/h | 0 | 0 | 0 | 1 | 830 m | 23 | 56 | 1.9 | 3 |
| pau-montpellier | Variante | 39.87 (2.4) | 429 | 15.2 €/h | 0 | 0 | 0 | 0 | 802 m | 30 | 54 | 3 | 2 |
| pau-montpellier | Extremiling | 33.76 (0) | 469.5 | 14.2 €/h | 0 | 0 | 0 | 0 | 820 m | 35 | 65 | 3.3 | 2 |
| montpellier-pau | Rapide | 85.89 (34.4) | 241 | — | 0 | 0 | 0 | 0 | 483 m | 1 | 16 | 0.5 | 1 |
| montpellier-pau | Éco | 50.15 (12) | 346.9 | 20.2 €/h | 0 | 0 | 0 | 0 | 1237 m | 12 | 31 | 1.6 | 2 |
| montpellier-pau | Compromis | 65.84 (19.2) | 304.3 | 19 €/h | 0 | 0 | 0 | 0 | 749 m | 13 | 33 | 1.1 | 2 |
| montdemarsan-pau | Rapide | 28.52 (16.5) | 72.6 | — | 0 | 0 | 0 | 0 | 199 m | 2 | 10 | 1.8 | 1 |
| montdemarsan-pau | Éco | 7.62 (0) | 91.9 | 65 €/h | 0 | 0 | 0 | 0 | 171 m | 6 | 15 | 3.9 | 0 |
| montdemarsan-pau | Compromis | 21.02 (11) | 75.1 | 180 €/h | 0 | 0 | 0 | 0 | 70 m | 2 | 19 | 2.2 | 1 |
| pau-montdemarsan | Rapide | 27.71 (16.5) | 71.2 | — | 0 | 0 | 0 | 1 | 201 m | 1 | 11 | 1.6 | 1 |
| pau-montdemarsan | Éco | 6.95 (0) | 89 | 70 €/h | 0 | 0 | 0 | 0 | 201 m | 6 | 13 | 3.9 | 0 |
| pau-montdemarsan | Compromis | 20.29 (11) | 73.6 | 185.5 €/h | 0 | 0 | 0 | 0 | 66 m | 1 | 15 | 2.7 | 1 |
| agen-toulouse | Rapide | 24 (10.8) | 78.2 | — | 0 | 0 | 0 | 0 | 161 m | 2 | 27 | 1.8 | 1 |
| agen-toulouse | Éco | 11.03 (0) | 132.9 | 14.2 €/h | 0 | 0 | 0 | 0 | 294 m | 5 | 31 | 3.2 | 1 |
| agen-toulouse | Compromis | 18.51 (6) | 113.8 | 9.3 €/h | 0 | 0 | 0 | 1 | 194 m | 9 | 33 | 3.4 | 1 |
| toulouse-agen | Rapide | 24.21 (10.8) | 80.5 | — | 0 | 0 | 0 | 0 | 403 m | 2 | 12 | 1.8 | 1 |
| toulouse-agen | Éco | 11.15 (0) | 133.2 | 14.9 €/h | 0 | 0 | 0 | 0 | 423 m | 5 | 16 | 3.1 | 1 |
| toulouse-agen | Variante | 21.14 (8.2) | 99.7 | 9.6 €/h | 0 | 0 | 0 | 0 | 496 m | 6 | 16 | 2.5 | 1 |
| dax-pau | Rapide | 14.74 (4.8) | 74.3 | — | 0 | 0 | 0 | 1 | 80 m | 1 | 13 | 2.1 | 1 |
| dax-pau | Éco | 6.94 (0) | 89 | 31.8 €/h | 0 | 0 | 0 | 0 | 880 m | 11 | 12 | 3.9 | 0 |
| dax-pau | Variante | 12.37 (3.7) | 78.8 | 31.6 €/h | 0 | 0 | 0 | 0 | 928 m | 6 | 14 | 4.4 | 1 |
| pau-dax | Rapide | 13.79 (4.8) | 77.3 | — | 0 | 0 | 0 | 1 | 106 m | 4 | 16 | 3.6 | 1 |
| pau-dax | Éco | 6.18 (0) | 89 | 39 €/h | 0 | 0 | 0 | 0 | 121 m | 11 | 15 | 4 | 0 |
| pau-dax | Variante | 11.56 (3.7) | 80.2 | 46.1 €/h | 0 | 0 | 0 | 1 | 66 m | 6 | 17 | 4.5 | 1 |
| carcassonne-toulouse | Rapide | 20.68 (9.9) | 69.2 | — | 0 | 0 | 0 | 0 | 720 m | 1 | 35 | 2.3 | 1 |
| carcassonne-toulouse | Éco | 10.01 (1.7) | 104.7 | 18 €/h | 0 | 0 | 0 | 0 | 805 m | 7 | 41 | 3.5 | 1 |
| carcassonne-toulouse | Compromis | 16.02 (5.5) | 91.6 | 12.5 €/h | 0 | 0 | 0 | 1 | 873 m | 5 | 35 | 3.7 | 2 |
| carcassonne-toulouse | Extremiling | 7.67 (0) | 123.8 | 14.3 €/h | 0 | 0 | 0 | 0 | 1125 m | 11 | 45 | 4.9 | 1 |
| toulouse-carcassonne | Rapide | 20.61 (9.9) | 66.9 | — | 0 | 0 | 0 | 0 | 315 m | 1 | 20 | 1.8 | 1 |
| toulouse-carcassonne | Éco | 10.7 (2.4) | 97.8 | 19.2 €/h | 0 | 0 | 0 | 0 | 379 m | 3 | 24 | 3.1 | 1 |
| toulouse-carcassonne | Compromis | 16.92 (6.9) | 75.8 | 24.9 €/h | 0 | 0 | 0 | 0 | 561 m | 1 | 20 | 2.8 | 1 |
| toulouse-carcassonne | Extremiling | 7.57 (0) | 120.7 | 14.5 €/h | 0 | 0 | 0 | 0 | 741 m | 9 | 31 | 5.1 | 1 |
| pau-biarritz-sans-peage | Rapide | 11.44 (0) | 146.1 | — | 0 | 0 | 0 | 0 | 230 m | 10 | 30 | 3.9 | 1 |
| pau-biarritz-sans-peage | Éco | 9.81 (0) | 147.8 | 57.5 €/h | 0 | 0 | 0 | 0 | 291 m | 11 | 35 | 4.6 | 0 |
| pau-biarritz-sans-peage | Variante | 10.15 (0) | 153.3 | 10.7 €/h | 0 | 0 | 0 | 0 | 629 m | 11 | 45 | 4.4 | 0 |
| pau-bordeaux-sans-peage | Rapide | 18.86 (0) | 194.8 | — | 0 | 0 | 0 | 0 | 212 m | 12 | 37 | 2.6 | 1 |
| pau-bordeaux-sans-peage | Éco | 16.1 (0) | 211.3 | 10 €/h | 0 | 0 | 0 | 0 | 1088 m | 9 | 58 | 2.4 | 1 |
| pau-bordeaux-sans-peage | Variante | 16.54 (0) | 212.4 | 7.9 €/h | 0 | 0 | 0 | 0 | 36 m | 6 | 68 | 2.5 | 1 |
| pau-valdurenque-gros-axes | Rapide | 46.12 (15.5) | 184.4 | — | 0 | 0 | 0 | 1 | 172 m | 3 | 6 | 1 | 1 |
| pau-valdurenque-gros-axes | Éco | 31.76 (6.6) | 273 | 9.7 €/h | 0 | 0 | 0 | 2 | 122 m | 8 | 23 | 2.9 | 2 |
| pau-valdurenque-gros-axes | Variante | ? (?) | 194 | — | 0 | 0 | 0 | 1 | 172 m | 4 | 6 | 1.3 | 2 |
| orthez-gros-axes | Rapide | 1.27 (0) | 17.6 | — | 0 | 0 | 0 | 0 | 0 m | 1 | 2 | 3.3 | 0 |

## Règles de rendement (docs/MOTEUR-MODES.md §4.9) appliquées aux tracés trouvés

Même ensemble de tracés, rôles redistribués selon les seuils (Éco 10 €/h, Compromis 20 €/h, Extremiling 5 €/h au-delà d’Éco, garde-fous de durée). Aucun tracé n’est supprimé : on compte les rôles remplis.

| Trajet | Cartes aujourd’hui | Rôles avec les règles | Éco | Compromis | Extremiling | Remarque |
|---|---|---|---|---|---|---|
| pau-biarritz | 4 | 4 | 21.77 € · 91.5 min | 23.17 € · 84 min | 11.07 € · 147.3 min | Éco actuel hors garde-fou (147.3 > 123 min) ; Compromis actuel : 7.6 €/h gagnée vs Éco ; Extremiling actuel gardé : 11.1 €/h au-delà d’Éco |
| biarritz-pau | 3 | 3 | 24.38 € · 77.7 min | — | 11.71 € · 146.7 min | Éco actuel hors garde-fou (146.7 > 123 min) ; Compromis actuel : 8.5 €/h gagnée vs Éco |
| pau-valdurenque | 3 | 3 | 23.02 € · 268.4 min | 43.9 € · 200.6 min | — | Compromis actuel : 29.3 €/h gagnée vs Éco (refusé) |
| valdurenque-pau | 3 | 3 | 23.48 € · 266.9 min | 42.52 € · 201 min | — |  |
| orthez | 1 | 1 | — | — | — | Éco = Rapide |
| orthez-retour | 1 | 1 | — | — | — | Éco = Rapide |
| pau-urbain | 1 | 1 | — | — | — | Éco = Rapide |
| urbain-pau | 1 | 1 | — | — | — | Éco = Rapide |
| pau-bordeaux | 4 | 3 | 17.59 € · 199.4 min | — | 14.93 € · 226 min | Compromis actuel : 28.2 €/h gagnée vs Éco (refusé) |
| bordeaux-pau | 3 | 2 | 18.21 € · 198.3 min | — | — | Compromis actuel : 103.2 €/h gagnée vs Éco (refusé) |
| pau-toulouse | 3 | 2 | — | — | 15.74 € · 186.1 min | Éco actuel hors garde-fou (186.1 > 183 min) ; Éco = Rapide |
| toulouse-pau | 3 | 3 | 32.94 € · 126.5 min | — | 16.79 € · 188 min | Éco actuel hors garde-fou (188 > 177 min) |
| tarbes-toulouse | 3 | 3 | 11.81 € · 152.5 min | 13.22 € · 147.8 min | — | Compromis actuel : 40.2 €/h gagnée vs Éco (refusé) |
| toulouse-tarbes | 3 | 3 | 14.13 € · 153.4 min | 25.45 € · 109.5 min | — | Compromis actuel : 16.4 €/h gagnée vs Éco |
| bayonne-bordeaux | 3 | 3 | 17.89 € · 181.4 min | 30.31 € · 136.2 min | — | Compromis actuel : 25.1 €/h gagnée vs Éco (refusé) |
| bordeaux-bayonne | 3 | 3 | 17.4 € · 178 min | 30.28 € · 133.6 min | — | Compromis actuel : 16 €/h gagnée vs Éco |
| pau-nay | 3 | 2 | — | — | 2.32 € · 38.8 min | Éco = Rapide |
| nay-pau | 1 | 1 | — | — | — | Éco = Rapide |
| pau-oloron | 1 | 1 | — | — | — | Éco = Rapide |
| oloron-pau | 1 | 1 | — | — | — | Éco = Rapide |
| tarbes-lourdes | 2 | 2 | — | — | 2.01 € · 34.8 min | Éco actuel refusé : 5.8 €/h < 10 ; Éco = Rapide |
| lourdes-tarbes | 3 | 2 | 1.72 € · 32.6 min | — | — |  |
| auch-condom | 2 | 2 | 3.66 € · 46.6 min | — | — |  |
| condom-auch | 2 | 2 | — | — | 3.93 € · 47.9 min | Éco actuel refusé : 5.1 €/h < 10 ; Éco = Rapide |
| pau-gourette | 1 | 1 | — | — | — | Éco = Rapide |
| tarbes-luchon | 4 | 3 | 9.58 € · 92.5 min | — | 7.8 € · 112.1 min |  |
| luchon-tarbes | 3 | 2 | 7.58 € · 97.2 min | — | — |  |
| toulouse-urbain | 1 | 1 | — | — | — | Éco = Rapide |
| urbain-toulouse | 1 | 1 | — | — | — | Éco = Rapide |
| bayonne-anglet | 1 | 1 | — | — | — | Éco = Rapide |
| anglet-bayonne | 2 | 2 | 0.47 € · 14.5 min | — | — |  |
| pau-montpellier | 4 | 2 | — | — | 40.46 € · 417.2 min | Éco actuel hors garde-fou (417.2 > 355 min) ; Éco = Rapide ; Extremiling actuel gardé : 14.2 €/h au-delà d’Éco |
| montpellier-pau | 3 | 2 | 50.15 € · 346.9 min | — | — | Compromis actuel : 22.1 €/h gagnée vs Éco (refusé) |
| montdemarsan-pau | 3 | 2 | 7.62 € · 91.9 min | — | — | Compromis actuel : 47.9 €/h gagnée vs Éco (refusé) |
| pau-montdemarsan | 3 | 2 | 6.95 € · 89 min | — | — | Compromis actuel : 52 €/h gagnée vs Éco (refusé) |
| agen-toulouse | 3 | 3 | 20.83 € · 96.3 min | — | 11.03 € · 132.9 min | Éco actuel hors garde-fou (132.9 > 127 min) ; Compromis actuel : 8 €/h gagnée vs Éco |
| toulouse-agen | 3 | 3 | 23.71 € · 80.6 min | — | 11.15 € · 133.2 min | Éco actuel hors garde-fou (133.2 > 131 min) ; Compromis actuel : 4.8 €/h gagnée vs Éco |
| dax-pau | 3 | 2 | 6.94 € · 89 min | — | — | Compromis actuel : 29.2 €/h gagnée vs Éco (refusé) |
| pau-dax | 3 | 2 | 6.18 € · 89 min | — | — | Compromis actuel : 84 €/h gagnée vs Éco (refusé) |
| carcassonne-toulouse | 4 | 3 | 10.01 € · 104.7 min | — | 7.67 € · 123.8 min | Compromis actuel : 27.5 €/h gagnée vs Éco (refusé) |
| toulouse-carcassonne | 4 | 4 | 10.7 € · 97.8 min | 16.92 € · 75.8 min | 7.57 € · 120.7 min |  |
| pau-biarritz-sans-peage | 3 | 2 | 9.81 € · 147.8 min | — | — |  |
| pau-bordeaux-sans-peage | 3 | 2 | 16.1 € · 211.3 min | — | — |  |
| pau-valdurenque-gros-axes | 3 | 2 | — | — | 31.76 € · 273 min | Éco actuel refusé : 9.7 €/h < 10 ; Éco = Rapide |
| orthez-gros-axes | 1 | 1 | — | — | — | Éco = Rapide |
