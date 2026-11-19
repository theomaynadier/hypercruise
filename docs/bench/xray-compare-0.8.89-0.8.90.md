# Radiographie comparée — xray-0.8.89 → xray-0.8.90

Mêmes trajets, mêmes cartes RD5, même grille de péages, moteur JVM réel sans trafic. Cartes affichées et Extremiling.

| Mesure | Avant | Après |
|---|---|---|
| Trajets en échec | gourette-pau, pau-montpellier | gourette-pau |
| Tracés affichés | 147 | 113 |
| Contre-sens / accès interdit | 0 | 0 |
| Petites routes hors extrémités (km, total) | 266.8 | 46.3 |
| Tracés avec > 300 m de petites routes | 87 | 49 |
| Villages traversés (total) | 959 | 642 |
| Cartes Éco qui rapportent < 10 €/h | 7 | 3 |
| Cartes Éco | 30 | 31 |
| Cartes Compromis | 15 | 11 |
| Cartes Variante | 31 | 20 |
| Calcul normal médian / max (s, PC) | 7 / 32 | 7.7 / 57.5 |
| Calcul Extremiling médian / max (s, PC) | 3.4 / 50.2 | 4.3 / 53.3 |

## Trajet par trajet

Format d’une carte : coût total · durée · rendement face au Rapide · km de petites routes hors extrémités · villages.

| Trajet | Rapide avant → après | Éco avant | Éco après | Compromis avant | Compromis après | Extremiling avant | Extremiling après |
|---|---|---|---|---|---|---|---|
| pau-biarritz | 24.48 € · 75.5 min → 24.48 € · 75.6 min | 9.56 € · 150.7 min · 11.9 €/h · 0.5 km pet. · 16 vill. | 11.07 € · 147.3 min · 11.2 €/h · 0.2 km pet. · 10 vill. | 18.17 € · 120 min · 8.5 €/h · 0.1 km pet. · 9 vill. | 18.17 € · 120 min · 8.5 €/h · 0.1 km pet. · 9 vill. | 8.89 € · 161.8 min · 10.8 €/h · 4.1 km pet. · 14 vill. | 9.35 € · 158.7 min · 10.9 €/h · 0.6 km pet. · 11 vill. |
| biarritz-pau | 24.99 € · 75.3 min → 24.99 € · 75.3 min | 10.52 € · 146.6 min · 12.2 €/h · 0.2 km pet. · 10 vill. | 11.71 € · 146.7 min · 11.2 €/h · 0.1 km pet. · 9 vill. | 19.49 € · 112.3 min · 8.9 €/h · 0.5 km pet. · 8 vill. | 19.49 € · 112.3 min · 8.9 €/h · 0.5 km pet. · 8 vill. | 9.73 € · 159.3 min · 10.9 €/h · 3.8 km pet. · 8 vill. | — |
| pau-valdurenque | 46.14 € · 184.3 min → 46.14 € · 184.3 min | 23.02 € · 268.4 min · 16.5 €/h · 0.5 km pet. · 17 vill. | 23.02 € · 268.4 min · 16.5 €/h · 0.5 km pet. · 17 vill. | — | — | 21.08 € · 318.1 min · 11.2 €/h · 10.8 km pet. · 25 vill. | — |
| valdurenque-pau | 45.09 € · 185.8 min → 45.09 € · 185.8 min | 23.48 € · 266.9 min · 16 €/h · 0.5 km pet. · 14 vill. | 23.48 € · 266.9 min · 16 €/h · 0.5 km pet. · 14 vill. | — | — | 21.32 € · 314.1 min · 11.1 €/h · 10.6 km pet. · 19 vill. | — |
| orthez | 1.27 € · 17.6 min → 1.27 € · 17.6 min | — | — | — | — | — | — |
| orthez-retour | 1.49 € · 17.4 min → 1.49 € · 17.4 min | — | — | — | — | 1.34 € · 19 min · 5.6 €/h · 0.6 km pet. · 1 vill. | — |
| pau-urbain | 0.52 € · 15 min → 0.53 € · 15.1 min | — | — | — | — | — | — |
| urbain-pau | 0.51 € · 13.9 min → 0.51 € · 13.9 min | — | — | — | — | — | — |
| pau-bordeaux | 58.25 € · 129.6 min → 58.25 € · 129.6 min | 17.59 € · 199.4 min · 35 €/h · 0.2 km pet. · 12 vill. | 17.59 € · 199.4 min · 35 €/h · 0.2 km pet. · 12 vill. | 37.95 € · 155.2 min · 47.6 €/h · 1.2 km pet. · 7 vill. | 37.98 € · 156 min · 46.1 €/h · 1.1 km pet. · 7 vill. | 14.32 € · 233.6 min · 25.3 €/h · 7.6 km pet. · 9 vill. | 14.93 € · 226 min · 27 €/h · 0.0 km pet. · 6 vill. |
| bordeaux-pau | 59.15 € · 127.6 min → 59.15 € · 127.6 min | 18.21 € · 198.3 min · 34.7 €/h · 0.1 km pet. · 12 vill. | 18.21 € · 198.3 min · 34.7 €/h · 0.1 km pet. · 12 vill. | 33.56 € · 163.7 min · 42.5 €/h · 0.1 km pet. · 5 vill. | — | 15.22 € · 233.3 min · 24.9 €/h · 9.9 km pet. · 8 vill. | — |
| pau-toulouse | 35.47 € · 115 min → 35.48 € · 115.3 min | 15.21 € · 190.8 min · 16 €/h · 4.5 km pet. · 7 vill. | 15.74 € · 186.1 min · 16.7 €/h · 0.4 km pet. · 9 vill. | 29.9 € · 166 min · 6.6 €/h · 0.1 km pet. · 8 vill. | — | 14.37 € · 203.3 min · 14.3 €/h · 5.5 km pet. · 8 vill. | — |
| toulouse-pau | 35.51 € · 111.3 min → 35.51 € · 111.3 min | 16.79 € · 188 min · 14.6 €/h · 0.6 km pet. · 9 vill. | 16.79 € · 188 min · 14.6 €/h · 0.6 km pet. · 9 vill. | — | — | 15.12 € · 225 min · 10.8 €/h · 9.7 km pet. · 10 vill. | — |
| tarbes-toulouse | 26.79 € · 100.6 min → 26.8 € · 100.9 min | 11.79 € · 152.1 min · 17.5 €/h · 0.3 km pet. · 16 vill. | 11.81 € · 152.5 min · 17.4 €/h · 0.2 km pet. · 16 vill. | 21.4 € · 138.2 min · 8.6 €/h · 0.1 km pet. · 5 vill. | 21.4 € · 138.2 min · 8.7 €/h · 0.1 km pet. · 5 vill. | — | — |
| toulouse-tarbes | 27.42 € · 98.3 min → 27.42 € · 98.3 min | 13.66 € · 182.7 min · 9.8 €/h · 3.3 km pet. · 20 vill. | 14.13 € · 153.4 min · 14.5 €/h · 0.4 km pet. · 7 vill. | 22.93 € · 129.6 min · 8.6 €/h · 0.4 km pet. · 7 vill. | — | 12.24 € · 181.8 min · 10.9 €/h · 4.4 km pet. · 18 vill. | — |
| bayonne-bordeaux | 34.63 € · 120.8 min → 34.63 € · 120.8 min | 17.89 € · 181.4 min · 16.6 €/h · 1.3 km pet. · 12 vill. | 17.89 € · 181.4 min · 16.6 €/h · 1.3 km pet. · 12 vill. | 24.9 € · 159 min · 15.3 €/h · 1.3 km pet. · 10 vill. | 29.08 € · 154.7 min · 9.8 €/h · 1.6 km pet. · 6 vill. | 14.43 € · 250.5 min · 9.3 €/h · 7.9 km pet. · 15 vill. | — |
| bordeaux-bayonne | 34.43 € · 117.7 min → 34.57 € · 117 min | 17.16 € · 180.6 min · 16.5 €/h · 0.2 km pet. · 9 vill. | 17.4 € · 178 min · 16.9 €/h · 1.8 km pet. · 10 vill. | 29.89 € · 130.9 min · 20.6 €/h · 0.0 km pet. · 3 vill. | — | 14.29 € · 249.2 min · 9.2 €/h · 9.8 km pet. · 13 vill. | — |
| pau-nay | 2.31 € · 37.4 min → 2.48 € · 37.5 min | — | — | — | — | 1.99 € · 48.7 min · 1.7 €/h · 5.2 km pet. · 1 vill. | — |
| nay-pau | 2.07 € · 35.3 min → 2.07 € · 35.3 min | — | — | — | — | — | — |
| pau-oloron | 3.49 € · 52.4 min → 3.49 € · 52.4 min | — | — | — | — | — | — |
| oloron-pau | 3.55 € · 52.4 min → 3.55 € · 52.4 min | — | — | — | — | — | — |
| tarbes-lourdes | 2.34 € · 31.4 min → 2.34 € · 31.4 min | 2 € · 34.8 min · 6 €/h · 0.3 km pet. · 4 vill. | 2.01 € · 34.8 min · 5.8 €/h · 0.3 km pet. · 4 vill. | — | — | — | — |
| lourdes-tarbes | 2.05 € · 31.4 min → 2.05 € · 31.4 min | 1.7 € · 33.2 min · 11.7 €/h · 0.0 km pet. · 4 vill. | 1.72 € · 32.6 min · 16.5 €/h · 0.0 km pet. · 4 vill. | — | — | — | — |
| auch-condom | 3.95 € · 45.8 min → 3.95 € · 45.8 min | 3.65 € · 46.5 min · 0.0 km pet. · 3 vill. | 3.66 € · 46.6 min · 0.0 km pet. · 3 vill. | — | — | — | — |
| condom-auch | 4.22 € · 44.5 min → 4.22 € · 44.5 min | 3.9 € · 48.8 min · 4.5 €/h · 0.6 km pet. · 4 vill. | 3.93 € · 47.9 min · 5.1 €/h · 0.0 km pet. · 4 vill. | — | — | 3.48 € · 51.1 min · 6.7 €/h · 0.4 km pet. · 4 vill. | — |
| pau-gourette | 6.62 € · 83.1 min → 6.62 € · 83.1 min | — | — | — | — | 6.29 € · 92.1 min · 2.2 €/h · 1.7 km pet. · 4 vill. | — |
| gourette-pau (échec : Aucun trajet complet compatible avec les options. Reference ) (échec avant) | — → — | — | — | — | — | — | — |
| tarbes-luchon | 13.08 € · 79.4 min → 13.08 € · 79.4 min | 8.33 € · 108.6 min · 9.8 €/h · 0.1 km pet. · 15 vill. | 9.58 € · 92.5 min · 16 €/h · 0.1 km pet. · 4 vill. | 10.02 € · 90.8 min · 16.1 €/h · 0.1 km pet. · 4 vill. | — | 7.72 € · 120.1 min · 7.9 €/h · 4.6 km pet. · 13 vill. | 7.8 € · 112.1 min · 9.7 €/h · 0.1 km pet. · 15 vill. |
| luchon-tarbes | 12.37 € · 82.9 min → 12.37 € · 82.9 min | 7.58 € · 97.2 min · 20.1 €/h · 0.2 km pet. · 6 vill. | 7.58 € · 97.2 min · 20.1 €/h · 0.2 km pet. · 6 vill. | — | — | 7 € · 115.7 min · 9.8 €/h · 4.7 km pet. · 11 vill. | — |
| toulouse-urbain | 1.33 € · 20.9 min → 1.33 € · 20.9 min | — | — | — | — | — | — |
| urbain-toulouse | 1.27 € · 23.1 min → 1.27 € · 23.1 min | — | — | — | — | — | — |
| bayonne-anglet | 0.53 € · 13.9 min → 0.53 € · 14 min | — | — | — | — | — | — |
| anglet-bayonne | 0.49 € · 14.4 min → 0.49 € · 14.4 min | — | — | — | — | — | — |
| pau-montpellier (échec avant) | — → 90.4 € · 229.9 min | — | 40.46 € · 417.2 min · 16 €/h · 0.8 km pet. · 23 vill. | — | — | — | 33.76 € · 469.5 min · 14.2 €/h · 0.8 km pet. · 35 vill. |
| montpellier-pau | 85.89 € · 241 min → 85.89 € · 241 min | 38.16 € · 536.1 min · 9.7 €/h · 38.0 km pet. · 37 vill. | 50.15 € · 346.9 min · 20.2 €/h · 1.2 km pet. · 12 vill. | 60.67 € · 334.9 min · 16.1 €/h · 1.6 km pet. · 17 vill. | 65.84 € · 304.3 min · 19 €/h · 0.7 km pet. · 13 vill. | 32.95 € · 498.2 min · 12.3 €/h · 14.3 km pet. · 40 vill. | — |
| montdemarsan-pau | 28.52 € · 72.6 min → 28.52 € · 72.6 min | 7.57 € · 91.9 min · 65.1 €/h · 0.2 km pet. · 6 vill. | 7.62 € · 91.9 min · 65 €/h · 0.2 km pet. · 6 vill. | 21.02 € · 75.1 min · 180 €/h · 0.1 km pet. · 2 vill. | 21.02 € · 75.1 min · 180 €/h · 0.1 km pet. · 2 vill. | — | — |
| pau-montdemarsan | 27.71 € · 71.2 min → 27.71 € · 71.2 min | 6.87 € · 88.9 min · 70.6 €/h · 0.2 km pet. · 6 vill. | 6.95 € · 89 min · 70 €/h · 0.2 km pet. · 6 vill. | 20.3 € · 73.7 min · 177.8 €/h · 0.1 km pet. · 1 vill. | 20.29 € · 73.6 min · 185.5 €/h · 0.1 km pet. · 1 vill. | 6.06 € · 99.7 min · 45.6 €/h · 1.1 km pet. · 6 vill. | — |
| agen-toulouse | 23.99 € · 77.9 min → 24 € · 78.2 min | 10.1 € · 146.8 min · 12.1 €/h · 2.8 km pet. · 17 vill. | 11.03 € · 132.9 min · 14.2 €/h · 0.3 km pet. · 5 vill. | — | 18.51 € · 113.8 min · 9.3 €/h · 0.2 km pet. · 9 vill. | 9.17 € · 158.6 min · 11 €/h · 2.5 km pet. · 15 vill. | — |
| toulouse-agen | 24.21 € · 80.5 min → 24.21 € · 80.5 min | 11.15 € · 133.2 min · 14.9 €/h · 0.4 km pet. · 5 vill. | 11.15 € · 133.2 min · 14.9 €/h · 0.4 km pet. · 5 vill. | — | — | 8.91 € · 174.7 min · 9.7 €/h · 11.4 km pet. · 9 vill. | — |
| dax-pau | 14.74 € · 74.3 min → 14.74 € · 74.3 min | 6.94 € · 89 min · 31.8 €/h · 0.9 km pet. · 11 vill. | 6.94 € · 89 min · 31.8 €/h · 0.9 km pet. · 11 vill. | — | — | 6.21 € · 98.9 min · 20.8 €/h · 2.8 km pet. · 11 vill. | — |
| pau-dax | 13.79 € · 77.3 min → 13.79 € · 77.3 min | 6.16 € · 88.5 min · 40.9 €/h · 0.9 km pet. · 11 vill. | 6.18 € · 89 min · 39 €/h · 0.1 km pet. · 11 vill. | — | — | 5.43 € · 98.6 min · 23.5 €/h · 2.8 km pet. · 11 vill. | — |
| carcassonne-toulouse | 20.68 € · 69.2 min → 20.68 € · 69.2 min | 8.37 € · 118.7 min · 14.9 €/h · 1.1 km pet. · 11 vill. | 10.01 € · 104.7 min · 18 €/h · 0.8 km pet. · 7 vill. | 16.02 € · 91.6 min · 12.5 €/h · 0.9 km pet. · 5 vill. | 16.02 € · 91.6 min · 12.5 €/h · 0.9 km pet. · 5 vill. | 7.63 € · 142.2 min · 10.7 €/h · 0.4 km pet. · 11 vill. | 7.67 € · 123.8 min · 14.3 €/h · 1.1 km pet. · 11 vill. |
| toulouse-carcassonne | 20.56 € · 66.3 min → 20.61 € · 66.9 min | 8.3 € · 115.6 min · 14.9 €/h · 0.7 km pet. · 9 vill. | 10.7 € · 97.8 min · 19.2 €/h · 0.4 km pet. · 3 vill. | 16.07 € · 90.1 min · 11.3 €/h · 0.3 km pet. · 3 vill. | 16.92 € · 75.8 min · 24.9 €/h · 0.6 km pet. · 1 vill. | 7.55 € · 136.8 min · 11.1 €/h · 3.0 km pet. · 11 vill. | 7.57 € · 120.7 min · 14.5 €/h · 0.7 km pet. · 9 vill. |
| pau-biarritz-sans-peage | 11.44 € · 146.1 min → 11.44 € · 146.1 min | 9.56 € · 150.7 min · 24.5 €/h · 0.5 km pet. · 16 vill. | 9.81 € · 147.8 min · 57.5 €/h · 0.3 km pet. · 11 vill. | — | — | 8.89 € · 161.8 min · 9.7 €/h · 4.1 km pet. · 14 vill. | — |
| pau-bordeaux-sans-peage | 18.86 € · 194.8 min → 18.86 € · 194.8 min | 15.66 € · 214.9 min · 9.6 €/h · 1.3 km pet. · 10 vill. | 16.1 € · 211.3 min · 10 €/h · 1.1 km pet. · 9 vill. | — | — | 14.32 € · 233.6 min · 7 €/h · 7.6 km pet. · 9 vill. | — |
| pau-valdurenque-gros-axes | 46.12 € · 184.4 min → 46.12 € · 184.4 min | 29.21 € · 306.8 min · 8.3 €/h · 0.1 km pet. · 17 vill. | 31.76 € · 273 min · 9.7 €/h · 0.1 km pet. · 8 vill. | — | — | — | — |
| orthez-gros-axes | 1.27 € · 17.6 min → 1.27 € · 17.6 min | — | — | — | — | — | — |
