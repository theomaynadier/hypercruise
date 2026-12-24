# Modes de la version Rust : mesures sur 36 trajets

Mesuré le 2026-12-24, profil Peugeot 306 (3,5 L/100, 1,75 €/L), cartes RD5 locales, sans trafic.
Le banc tournait volontairement bridé : 3 cœurs partagés avec des compilations, priorité minimale : les temps varient de ± 30 %. Sur 4 cœurs libres, Pau → Valdurenque prenait 7,2 s.
Ce sont des **estimations du moteur**, jamais des mesures sur la route.

```sh
cd rust && cargo run --release -p hc-ui --example trajets -- pau-valdurenque   # HC_LINKS=1 : pourquoi chaque candidat est gardé ou non
```

Chaque case : durée · coût total · péage. « Gratuit » = km d'autoroute gratuite du Compromis.

| Trajet | Éco | Compromis | Gratuit | Rapide | 1re carte | Total |
|---|---|---|---|---|---|---|
| pau-valdurenque | 268 min · 23,02 € · 0,00 € | 234 min · 36,46 € · 6,50 € | 103 | 184 min · 46,14 € · 15,50 € | 0,7 s | 12,6 s |
| valdurenque-pau | 267 min · 23,48 € · 0,00 € | 236 min · 35,06 € · 6,50 € | 96 | 186 min · 45,09 € · 15,50 € | 1,0 s | 13,0 s |
| pau-biarritz | 147 min · 11,07 € · 0,00 € | 108 min · 19,15 € · 6,50 € | 31 | 76 min · 24,48 € · 10,90 € | 0,5 s | 3,7 s |
| biarritz-pau | 147 min · 11,71 € · 0,00 € | 107 min · 19,61 € · 6,50 € | 31 | 75 min · 24,99 € · 10,90 € | 0,3 s | 3,2 s |
| pau-bordeaux | 199 min · 17,59 € · 0,00 € | 156 min · 37,98 € · 16,90 € | 20 | 130 min · 58,25 € · 34,00 € | 1,0 s | 10,4 s |
| bordeaux-pau | 198 min · 18,21 € · 0,00 € | 156 min · 45,20 € · 22,30 € | 24 | 128 min · 59,15 € · 34,00 € | 0,4 s | 5,1 s |
| pau-toulouse | 186 min · 15,74 € · 0,00 € | 142 min · 29,89 € · 8,50 € | 66 | 115 min · 35,48 € · 13,80 € | 0,8 s | 8,1 s |
| toulouse-pau | 188 min · 16,79 € · 0,00 € | 161 min · 25,48 € · 4,80 € | 63 | 111 min · 35,51 € · 13,80 € | 0,8 s | 7,0 s |
| tarbes-toulouse | 150 min · 12,76 € · 0,00 € | 119 min · 22,96 € · 6,10 € | 101 | 101 min · 26,80 € · 9,90 € | 0,9 s | 6,3 s |
| toulouse-tarbes | 153 min · 14,13 € · 0,00 € | 116 min · 23,29 € · 6,10 € | 97 | 98 min · 27,42 € · 9,90 € | 0,5 s | 5,6 s |
| bayonne-bordeaux | 181 min · 17,89 € · 0,00 € | 147 min · 25,44 € · 4,30 € | 152 | 121 min · 34,63 € · 13,10 € | 0,8 s | 4,6 s |
| bordeaux-bayonne | 150 min · 21,74 € · 4,30 € | 125 min · 29,81 € · 8,70 € | 164 | 117 min · 34,57 € · 13,10 € | 0,5 s | 3,1 s |
| pau-montpellier | 422 min · 40,19 € · 0,00 € | 314 min · 67,75 € · 19,40 € | 145 | 230 min · 90,40 € · 42,00 € | 1,6 s | 17,3 s |
| montpellier-pau | 347 min · 50,15 € · 12,00 € | 304 min · 65,84 € · 19,20 € | 146 | 241 min · 85,89 € · 34,40 € | 1,8 s | 16,6 s |
| montdemarsan-pau | 92 min · 7,62 € · 0,00 € | 75 min · 21,02 € · 11,00 € | 0 | 73 min · 28,52 € · 16,50 € | 0,5 s | 2,6 s |
| pau-montdemarsan | 89 min · 6,95 € · 0,00 € | 78 min · 19,40 € · 10,10 € | 0 | 71 min · 27,71 € · 16,50 € | 0,6 s | 2,7 s |
| agen-toulouse | 133 min · 11,03 € · 0,00 € | 112 min · 17,62 € · 5,70 € | 5 | 78 min · 24,00 € · 10,80 € | 1,2 s | 6,9 s |
| toulouse-agen | 133 min · 11,15 € · 0,00 € | 114 min · 17,90 € · 5,70 € | 13 | 80 min · 24,21 € · 10,80 € | 0,8 s | 6,8 s |
| orthezest-orthezouest | 18 min · 1,16 € · 0,00 € | — | — | 18 min · 1,27 € · 0,00 € | 0,1 s | 0,3 s |
| orthezouest-orthezest | 18 min · 1,38 € · 0,00 € | — | — | 17 min · 1,49 € · 0,00 € | 0,1 s | 0,4 s |
| pau-nay | 39 min · 2,32 € · 0,00 € | — | — | 38 min · 2,48 € · 0,00 € | 0,3 s | 1,4 s |
| nay-pau | 36 min · 1,93 € · 0,00 € | — | — | 35 min · 2,07 € · 0,00 € | 0,3 s | 1,3 s |
| pau-oloron | 53 min · 3,34 € · 0,00 € | — | — | 52 min · 3,49 € · 0,00 € | 0,5 s | 2,8 s |
| oloron-pau | 53 min · 3,42 € · 0,00 € | — | — | 52 min · 3,55 € · 0,00 € | 0,4 s | 2,3 s |
| tarbes-lourdes | 35 min · 2,01 € · 0,00 € | — | — | 31 min · 2,34 € · 0,00 € | 0,2 s | 1,2 s |
| lourdes-tarbes | 33 min · 1,72 € · 0,00 € | — | — | 31 min · 2,05 € · 0,00 € | 0,2 s | 1,1 s |
| auch-condom | 47 min · 3,66 € · 0,00 € | — | — | 46 min · 3,95 € · 0,00 € | 0,3 s | 1,8 s |
| condom-auch | 48 min · 3,93 € · 0,00 € | — | — | 44 min · 4,22 € · 0,00 € | 0,3 s | 2,2 s |
| pau-gourette | 84 min · 6,46 € · 0,00 € | — | — | 83 min · 6,62 € · 0,00 € | 0,9 s | 6,6 s |
| gourette-pau | 87 min · 4,10 € · 0,00 € | — | — | 86 min · 4,33 € · 0,00 € | 0,6 s | 3,4 s |
| tarbes-luchon | 94 min · 8,52 € · 0,00 € | 90 min · 11,42 € · 1,70 € | 32 | 79 min · 13,08 € · 3,60 € | 0,6 s | 2,3 s |
| luchon-tarbes | 97 min · 7,58 € · 0,00 € | 94 min · 9,37 € · 1,10 € | 0 | 83 min · 12,37 € · 3,60 € | 0,3 s | 1,6 s |
| dax-pau | 89 min · 6,94 € · 0,00 € | 80 min · 12,41 € · 3,70 € | 0 | 74 min · 14,74 € · 4,80 € | 0,4 s | 2,5 s |
| pau-dax | 89 min · 6,18 € · 0,00 € | 80 min · 11,56 € · 3,70 € | 0 | 77 min · 13,79 € · 4,80 € | 0,6 s | 2,4 s |
| carcassonne-toulouse | 99 min · 10,71 € · 2,40 € | 86 min · 15,06 € · 5,40 € | 3 | 69 min · 20,68 € · 9,90 € | 0,9 s | 5,1 s |
| toulouse-carcassonne | 98 min · 10,70 € · 2,40 € | 84 min · 15,04 € · 5,40 € | 7 | 67 min · 20,61 € · 9,90 € | 0,4 s | 4,6 s |

## Ce que ça montre

- Dès que le Rapide paie un péage, le Compromis en paie moins, et garde les morceaux gratuits quand il y en a.
  Pau → Valdurenque : 6,50 € au lieu de 15,50 €, avec 103 km d'autoroute gratuite.
- Il y a toujours au moins deux cartes. Sans autoroute, il n'y a en général pas de Compromis : rien à arbitrer.
- L'Éco peut garder un petit péage (Bordeaux → Bayonne, Montpellier → Pau) quand l'éviter ferait gagner moins de 10 €
  par heure perdue. C'est la règle de `MOTEUR-MODES.md` ; « Sans péage » donne la route entièrement gratuite.

## Sans péage

| Trajet | Éco | Compromis | Rapide |
|---|---|---|---|
| pau-valdurenque | 272 min · 22,75 € | 270 min · 23,17 € | 265 min · 23,61 € |
| valdurenque-pau | 267 min · 23,48 € | — | 264 min · 24,11 € |
| pau-toulouse | 190 min · 15,47 € | 188 min · 15,77 € | 184 min · 16,21 € |

Péage nul partout. Enchaîner tous les morceaux gratuits de l'A64 a bien été essayé (Pau → Valdurenque) : 301 min et 27,00 €,
donc plus lent **et** plus cher que les nationales, à cause des allers-retours aux échangeurs. Il est écarté à raison.

## Défauts trouvés par ce corpus et corrigés

- **Bayonne → Bordeaux** n'avait pas de vrai Compromis : la bretelle et le rond-point d'un échangeur (520 m) étaient pris
  pour une boucle inutile. Toléré pour les seuls détours d'échangeur.
- **Pau → Nay** montrait une variante moins chère que l'Éco : seuil de l'Éco aligné, variantes battues par l'Éco retirées.
- Le corpus entier a été remesuré après ces corrections : seuls ces deux trajets ont changé de cartes.
- **Sans péage**, un détour d'échangeurs n'était pas rejoué à 110 et 130 km/h (tronçon « péage » au tarif 0 € refusé). Corrigé ;
  les cartes de Pau → Valdurenque et Pau → Toulouse sont inchangées.

## Mémoire

L'app dépassait 1,2 Go, assez pour qu'Android la tue. La moitié était de la fragmentation de l'allocateur glibc.

| Pau → Valdurenque | Pic | Temps (bridé) |
|---|---|---|
| Avant | 1 355 Mo | 14,5 s |
| Seuils fixes, 2 arènes, 128 Mo de cases | 656 Mo | 16,3 s |

Android utilise un autre allocateur (mimalloc) : seul le cache de cases plus petit y joue, et le gain n'y est pas mesuré.

## Recalcul en route

`cargo run --release -p hc-ui --example trajets -- pau-biarritz --recalcul` : recalcul après 10 % du trajet, sur la route suivie
(2 cœurs à basse priorité, 24/12/2026). « ? » : départ au milieu d'une autoroute payante, entrée inconnue, donc péage à confirmer.

| Trajet | Mode | Péage de la route suivie | Avant : péage (temps) | Après : péage (temps) |
|---|---|---|---|---|
| Pau → Biarritz | Éco | 0 € | **10,10 €** (5,2 s) | 0 € (1,4 s) |
| Pau → Biarritz | Compromis | 6,50 € | 6,50 € (1,6 s) | 6,50 € (1,3 s) |
| Bayonne → Bordeaux | Éco | 0 € | **8,80 €** (6,8 s) | 0 € (0,6 s) |
| Bayonne → Bordeaux | Compromis | 4,30 € | **8,70 €** (1,6 s) | 4,30 € (0,5 s) |
| Pau → Valdurenque | Éco | 0 € | 1,70 € (14,2 s) | 0 € (2,3 s) |
| Pau → Valdurenque | Compromis | 6,50 € | 9,40 € (2,8 s) | 7,60 € (1,8 s) |
| Pau → Toulouse | Éco | 0 € | **échec** | 0 € (1,2 s) |
| Pau → Toulouse | Compromis | 8,50 € | **échec** | ? (0,7 s) |
| Tarbes → Toulouse | Éco | 0 € | **échec** | 0 € (1,0 s) |

Passage du Rapide à l'Éco demandé en roulant : 0 € de péage sur Pau → Biarritz (2,9 s), Bayonne → Bordeaux (5,9 s), Pau → Toulouse (7,3 s).

Appareil très lent : avec deux calculs sur le même cœur, Pau → Toulouse rendait un Éco à 8,50 € de péage, la recherche de la route
gratuite étant coupée trop tôt. Elle a maintenant jusqu'à 45 s (hors mode de parité JS) : Éco à 15,74 € sans péage dans les mêmes
conditions (60 s, 1re carte à 4,6 s), et 11,5 s avec 3 cœurs.
