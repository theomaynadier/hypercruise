# Moteur d'itinéraires : théorie, modèle par mode, cahier des charges

Rédigé le 2026-11-19 (branche `moteur-modes-theorie`, base 0.8.89). **Rien n'est codé** : c'est la
proposition à valider avant de toucher au moteur. À lire avec [PLAN.md](PLAN.md) (étapes B et C) et
[CAHIER-DES-CHARGES.md](CAHIER-DES-CHARGES.md) §4 (modèle physique actuel).

Statut des affirmations :
- **vérifié** : lu dans le code ou calculé avec les formules du code ;
- **mesuré** : sorti du banc `npm run bench` (0.8.75, cartes W5_N40/E0_N40) ;
- **hypothèse** : plausible, à mesurer avec l'outil de l'étape 0 avant d'agir.

## Règles fixées par Théo (2026-11-19)

Elles priment sur les propositions du reste du document. Leur traduction en calcul est en §4.9 et §4.10.

1. **Séparer avec et sans péage.** Deux familles d'itinéraires, calculées et présentées à part : sans
   aucun péage, et avec péages. Le réglage « Sans péage » ne garde que la première. Chaque carte dit
   clairement dans quelle famille elle est.
2. **La route et l'allure sont deux décisions.** D'un côté, quelles routes et quels péages ; de l'autre,
   à quelle vitesse rouler sur autoroute, sur voie rapide gratuite, sur départementale. Chaque mode
   tranche les deux.
3. **Éco s'adresse au conducteur du quotidien qui compte ses dépenses** (péages et carburant), et doit
   rester acceptable pour un conducteur moyen.
4. **Toute minute perdue doit être rentable.** Chaque choix (prendre un péage ou non, ralentir d'un
   palier, faire un détour) est jugé par son **rendement** : euros gagnés par heure perdue. Un mode ne
   fait un choix que si son rendement atteint le seuil du mode.
5. **Extremiling se dose au rendement, pas à l'extrême.** On avance vers moins de carburant tant que
   chaque pas rapporte assez, et on s'arrête au coude de la courbe, avant la zone où l'on perd beaucoup
   de temps pour quelques centimes.

---

## 0. En une page

### Ce que Théo constate, et pourquoi

| Constat sur la route | Mécanisme | Statut |
|---|---|---|
| Le calcul est long | 25 à 42 recherches complètes enchaînées sur le graphe, chacune avec son budget. 23 à 47 s sur PC, environ 4 fois plus sur téléphone. | mesuré |
| Éco rallonge beaucoup le trajet | Le temps vaut 3 L/h en Éco, soit **≈ 5,25 €/h** à 1,75 €/L, sans aucun plafond de durée. Pau → Biarritz : Éco 151 min contre 75 min en Rapide. | vérifié + mesuré |
| Petites routes, chemins bizarres | 1) Le modèle de conso trouve que **35 km/h est la vitesse la plus économe**, et les petites routes sans limitation sont simulées à 35 km/h : pour le modèle, ce sont les routes qui consomment le moins (en Éco, une petite route gagne dès qu'elle raccourcit d'un tiers ; dans la recherche propre d'Extremiling, qui ne compte pas le temps, elle gagne toujours). 2) La pénalité « petite route » en Éco vaut **1 à 6 centimes par km**. 3) Aucun coût de manœuvre (tourner à gauche, couper un axe) sauf au départ. 4) Les recherches de découverte posent des cercles interdits de 35 à 150 m sur la route et jusqu'à 14 points de passage, qui forcent des contournements par les rues voisines. | 1 à 3 vérifiés, 4 hypothèse |
| Sens interdits | Pistes : un point de passage accroché à la mauvaise chaussée ou à une rue latérale, d'où un demi-tour ou une boucle ; tags de sens unique absents des cartes (`oneway:conditional` n'existe pas dans les cartes RD5) ; rejeu d'un tracé imposé. | hypothèse, à mesurer |
| Villages traversés sans raison | Dans le modèle, traverser un village (1 km à 50 au lieu de 80) coûte 0,01 L et 27 s : **≈ 5 centimes équivalents** en Éco. Le moteur ne les voit pas. | vérifié (calcul) |
| Le bon compromis n'apparaît pas | Le compromis est trouvé par des recettes (poids globaux, exclusions, raccordements), pas par une recherche systématique des sections de péage rentables. | vérifié (PLAN §1.1) |

### Ce que je propose

1. **Un seul coût, en euros, pour tous les modes.** Chaque itinéraire a un prix complet : carburant,
   péages, temps, désagrément (petites routes, villages, manœuvres). Chaque mode est un **jeu de poids**
   sur ce coût, plus des garde-fous. On peut alors dire à l'utilisateur : « Éco accepte 1 minute de plus
   pour au moins 0,17 € d'économie ».
2. **Des règles absolues avant tout calcul** : aucun contre-sens, aucun accès interdit, aucun demi-tour
   hors du départ, aucun détour local absurde (test d'« optimalité locale », §4.8).
3. **Un modèle de vitesse réaliste** (vitesse pratiquée, pas la vitesse légale) pour que les durées de
   tous les modes soient justes, et que Rapide se comporte comme Waze.
4. **Un modèle de consommation qui tient compte du régime moteur**, pour que 30-40 km/h ne soit plus
   la vitesse « idéale ».
5. **Le Compromis calculé sur un graphe des échangeurs** : pour chaque section d'autoroute payante,
   combien de minutes elle fait gagner et combien elle coûte. On garde les sections les plus rentables,
   on sort avant les barrières quand ça vaut le coup. C'est exactement l'intuition de Théo, et c'est un
   calcul exact sur un petit graphe (quelques dizaines de nœuds), donc rapide.
6. **Moins de recherches, mieux choisies** : 4 à 6 recherches au lieu de 25 à 42.
7. **Des variantes honnêtes**, choisies avec les critères de la littérature sur les itinéraires
   alternatifs : peu de partage avec les autres, pas de détour local, allongement borné.

Rien de tout ça ne se fait à l'aveugle : **l'étape 0 est un outil de radiographie** qui chiffre les
défauts actuels sur un corpus de 40 trajets. Chaque étape suivante est jugée sur ce corpus.

---

## 1. Ce que fait le moteur aujourd'hui (vérifié)

### 1.1 Le score d'une section

BRouter cherche le chemin de score minimal. Pour une section de longueur `d` (cahier §4.2) :

```text
score ≈ (L + λ·T/3600 + préférence_L_km · d/1000) / c0      (Éco, Compromis, Extremiling)
score ≈ T + pénalité_s_km · d/1000                            (Rapide)
```

`L` = litres simulés, `T` = secondes simulées, `λ` = valeur du temps en **litres équivalents par heure**.

| Mode | λ (L/h) | Valeur du temps à 1,75 €/L | Source |
|---|---|---|---|
| Rapide | temps seul | infinie | `thermal_time_lph = 0` + mode temps |
| Éco | 3 (trajet < 300 km), jusqu'à 13 au-delà de 500 km | **5,25 €/h** (jusqu'à 22,75 €/h) | `local-planner.js:255` |
| Compromis | 4, 8 ou 12 | 7, 14 ou 21 €/h | `compromise-options.js:5-7` |
| Extremiling | 0 dans la recherche propre à 70 km/h | **0 €/h** | `local-planner.js:1380-1395` |

Repère : France Stratégie (rapport Quinet, 2013) donne une valeur du temps d'environ 7,90 €₂₀₁₀/h pour
un déplacement urbain et 19,10 €₂₀₁₀/h pour un déplacement interurbain moyen, tous modes confondus. L'Éco
actuel valorise le temps moins qu'un trajet urbain.

### 1.2 Les pénalités de confort

En Éco et Extremiling, seule `thermal_preference_lpkm` agit (`KinematicPath.java:286-288`) :

| Type de route | Pénalité Éco | En euros (1,75 €/L) |
|---|---|---|
| `service` (accès, parkings) | 0,14 L/km | 25 c/km |
| zone de rencontre | 0,12 L/km | 21 c/km |
| résidentielle | 0,035 L/km | **6 c/km** |
| `unclassified` (petite route) | 0,004 à 0,012 L/km | **0,7 à 2 c/km** |
| voie étroite à double sens | +0,08 L/km | +14 c/km |

Un raccourci de 400 m par un lotissement coûte donc 2,4 centimes de pénalité. En Rapide, les mêmes
routes coûtent 35 à 180 s/km supplémentaires.

Seul coût de virage : au **point de départ** (`KinematicPath.java:172`). Ailleurs, un virage coûte
uniquement le freinage physique. Tourner à gauche en coupant une départementale, attendre un trou dans
la circulation, s'engager depuis un stop : rien de tout cela n'est compté.

### 1.3 Les vitesses simulées

La vitesse de croisière est le minimum de la limite (marquée ou par défaut selon la classe), de la cible
du mode (Éco : 110 sur 130, 100 sur 110, 85 sur 90) et de plafonds : giratoire 25, zone de rencontre 20,
voie étroite à double sens 30, **`unclassified` sans limitation 35**, `service` sans limitation 20.
Ce sont des vitesses de simulation, pas des vitesses pratiquées mesurées.

### 1.4 Le modèle de consommation

Rendement moteur **constant** (η ≈ 0,28), calibré sur une seule valeur saisie (3,5 L/100 km à 75 km/h).
Consommation en régime stabilisé (calcul avec les formules du code, masse 1300 kg) :

| km/h | 30 | 40 | 50 | 60 | 70 | 80 | 90 | 110 | 130 |
|---|---|---|---|---|---|---|---|---|---|
| L/100 km (modèle actuel) | **2,60** | **2,60** | 2,74 | 2,98 | 3,31 | 3,71 | 4,18 | 5,31 | 6,70 |

La vitesse la plus économe du modèle est **34,7 km/h**. Avec un moteur réel, rouler à 30-40 km/h
oblige à rouler en 2ᵉ ou 3ᵉ : le moteur tourne plus vite pour la même vitesse et ses frottements
internes augmentent. Le modèle actuel ne le sait pas. Résultat : les petites routes simulées à 35 km/h
sont, pour lui, les plus économes du réseau. C'est un mécanisme direct vers les « mini rues ».

Une relance de 50 à 80 km/h coûte 0,019 L ; un feu rouge depuis 50 km/h coûte 0,015 L.

### 1.5 La recherche des candidats

`HCLocalPlanner.plan` enchaîne : guide Rapide, Éco (λ = 3), Compromis (λ = 8), Rapide sans péage,
contournements de sections payantes par cercles interdits, Compromis λ = 4, autres contournements,
« frontière de prix », jusqu'à 6 raccordements locaux (`LocalSplice`), recherche de diversité, puis
cercles interdits de 35 ou 100 m à 35 %, 60 % et 80 % du tracé (`local-planner.js:1055-1062`).
Chaque job a un budget en millisecondes ; le tout jusqu'à 110 s (150 s en Extremiling).

### 1.6 Ce que donne le banc (0.8.75, mesuré)

| Trajet | Rapide | Éco | Compromis | Extremiling | Calcul PC |
|---|---|---|---|---|---|
| Pau → Biarritz | 24,48 € · 75 min | 9,56 € · **151 min** | 18,17 € · 120 min | 8,89 € · 162 min | 23 s, 42 jobs |
| Pau → Valdurenque | 46,14 € · 184 min | 23,02 € · **268 min** | — | 21,08 € · **318 min** | 47 s, 28 jobs |
| Valdurenque → Pau | 45,09 € · 186 min | 23,48 € · 267 min | — | 21,32 € · 314 min | 42 s, 25 jobs |
| Orthez (court) | 1,27 € · 17,6 min | — | — | 1,16 € · 18,2 min | 2 s |

Lecture : Éco Pau → Biarritz économise 14,92 € pour 75 min de plus, soit 11,90 €/h. Extremiling
Pau → Valdurenque économise 1,94 € de plus qu'Éco pour 50 min de plus, soit **2,34 €/h**.

---

## 2. Diagnostic détaillé

### 2.1 Lenteur

- **Vérifié** : la référence Rapide arrive en 0,4 à 5 s sur PC ; tout le reste vient des 25 à 42 jobs
  suivants, chacun une recherche A* sur tout le graphe ou une fenêtre locale.
- **Vérifié** : plusieurs jobs ne servent qu'à **découvrir** un tracé différent (cercles interdits,
  points de passage). Un job qui pose un cercle de 150 m sur la nationale coûte une recherche entière
  pour produire, au mieux, une variante locale.
- **Proposition** : remplacer la découverte par exclusions par 4 à 6 recherches dont chacune est
  l'optimum d'un objectif connu (§4.7), plus des recherches locales **courtes** entre échangeurs (§4.6).

### 2.2 Éco trop long

- **Vérifié** : λ = 3 L/h (5,25 €/h) et aucun plafond (cahier §2 : « Aucun plafond de durée du voyage »).
- Le plafond n'est pas mauvais en soi, le problème est qu'**aucun taux de change n'est garanti** :
  Éco peut prendre une minute de plus pour 9 centimes d'économie.
- **Proposition** : une valeur du temps propre à Éco (§5.2) **et** un garde-fou de durée relatif à Rapide.

### 2.3 Petites routes

Quatre mécanismes s'additionnent, chacun vérifié dans le code :

1. **Vitesse « idéale » à 35 km/h** (§1.4) : une petite route simulée à 35 km/h consomme 2,6 L/100,
   une départementale à 80 en consomme 3,7. Pour le modèle, 1 km de petite route économise 0,011 L.
   En Éco (λ = 3), le temps perdu compense : 1 km de petite route coûte 0,112 L équivalent contre
   0,075 pour la départementale, donc la petite route gagne **dès qu'elle raccourcit le trajet d'un
   tiers** (un raccourci). Dans la recherche propre d'Extremiling (λ = 0), elle gagne **toujours**.
2. **Pénalités trop faibles** (§1.2) : 0,7 à 6 centimes par km de petite route.
3. **Pas de coût de manœuvre** : 12 virages à travers un lotissement coûtent autant que 12 courbes.
4. **Découverte par exclusion** (hypothèse sur l'effet, mécanisme vérifié) : un cercle interdit de 35 à
   150 m posé sur la route principale oblige le moteur à la quitter juste avant et à la rejoindre juste
   après, souvent par une rue voisine. Si ce candidat gagne ensuite au classement, le contournement reste
   dans le tracé.

### 2.4 Sens interdits (hypothèses à mesurer)

Le profil interdit bien le contre-sens (`isbadoneway` → vitesse 0 → coût 10000 → arête bloquée) et
BRouter gère l'accès « riverains » (pas d'accès `destination` au milieu du trajet, `OsmPath.java:175`).
Restent quatre pistes :

| Piste | Comment le vérifier |
|---|---|
| Point de passage accroché à la chaussée d'en face ou à une rue latérale : BRouter doit l'atteindre, puis repartir (boucle ou demi-tour) | Radiographie : demi-tours et boucles près des points de passage des jobs `corridor` et `splice` |
| Tags absents des cartes : `oneway:conditional`, `oneway:motor_vehicle`, `access:conditional` ne sont pas dans `lookups.dat` | Lister les ways du tracé et comparer avec OSM en ligne sur quelques cas |
| Rejeu d'un tracé imposé (`op = fixed`) qui suit des coordonnées sans revalider le sens | Radiographie sur les tracés rejoués |
| Le guidage annonce un demi-tour alors que le tracé est légal (bug terrain connu) | Rejeu des traces GPS de Théo (`npm run replay`) |

Sans tracé fautif sous la main, je ne sais pas laquelle domine. **Une capture ou un export de trace
d'un cas réel vaut plus que toutes ces hypothèses.**

### 2.5 Villages et relances

Dans le modèle actuel (calcul) :

| Événement | Carburant | Temps | Coût en Éco (λ = 3) |
|---|---|---|---|
| Traversée de village, 1 km à 50 au lieu de 80 | +0,0096 L | +27 s | ≈ 5 c |
| Feu rouge depuis 50 (15 s d'attente) | 0,015 L | 15 s + relance | ≈ 5 c |
| Relance 50 → 80 | 0,019 L | quelques s | ≈ 3 c |

Pour un conducteur, un village c'est aussi : radars, piétons, ralentisseurs, priorités à droite, bus
à l'arrêt. Le modèle ne voit ni ces risques ni ces micro-arrêts. L'intuition de Théo pour Extremiling
(« moins de villages, moins de relances inutiles ») n'a aujourd'hui **aucune prise** sur le calcul.

---

## 3. À la place du conducteur

### 3.1 Qui utilise l'application, pour quoi

| Situation | Ce qu'il veut voir | Ce qui le ferait désinstaller |
|---|---|---|
| Trajet quotidien, 25 km, connaît la route | Gagner un peu sans changer ses habitudes ; ETA juste | Un détour par un lotissement pour 3 centimes |
| Week-end, 120 km (Pau → Biarritz) | « Combien je gagne si je ne prends pas l'autoroute, et combien de temps je perds ? » | Un Éco qui double le temps sans le dire |
| Long trajet, 300 km (Pau → Valdurenque) | Payer seulement les morceaux d'autoroute qui valent le coup | 6 sorties-rentrées d'autoroute pour 4 € |
| Vacances, 800 km | Peu de décisions, de longues sections simples, des pauses possibles | 40 villages traversés |
| Ville, 5 km | Le plus simple, pas de rues de 3 m de large | Des sens interdits, des demi-tours |
| Hypermileur (Extremiling) | La route où il peut rouler à 70 sans gêner, sans freiner, sans relancer | Des montées-descentes qui l'obligent à freiner, des bourgs tous les 3 km |

### 3.2 Principes qui en découlent

- **P1 — Une carte se défend en une phrase.** « −9,40 € pour +18 min, par la D817 et l'A64 jusqu'à
  Orthez ». Chaque mode doit pouvoir dire **pourquoi** il est différent.
- **P2 — Un habitant ne trouverait rien d'absurde au tracé.** Pas de boucle, pas de lotissement
  traversé pour gagner 200 m, pas de demi-tour. Testable (§4.8).
- **P3 — Le temps perdu est proportionné au gain.** Chaque mode a un taux de change €/h explicite.
- **P4 — Conduire doit rester simple.** Nombre de manœuvres, de sorties d'autoroute et de changements
  de route bornés et affichés.
- **P5 — Légalité absolue.** Aucun mètre à contre-sens ni sur un accès interdit, quel que soit le mode.
- **P6 — Réponse rapide.** Première carte en moins de 3 s sur téléphone, trois cartes en moins de 15 s
  sur un trajet de 300 km.
- **P7 — Chiffres honnêtes.** Règle du cahier inchangée : un inconnu reste inconnu.

---

## 4. Le modèle théorique

### 4.1 Le graphe et ses attributs

Le réseau est un graphe orienté. Chaque **arête** est un morceau de route dans un sens ; chaque
**nœud** est une intersection ou un point ; chaque **mouvement** est le passage d'une arête à la
suivante (un virage). Le coût se répartit sur ces trois objets :

```text
J(R) = Σ arêtes c(e)  +  Σ nœuds c(n)  +  Σ mouvements c(e_entrée → e_sortie)
```

Les mouvements sont la pièce qui manque aujourd'hui : tourner à gauche depuis une petite route sur une
départementale n'a pas le même coût que continuer tout droit, et ce n'est pas une propriété de l'arête.

### 4.2 Le coût généralisé, en euros

Pour un mode `m`, le coût d'un itinéraire R :

```text
J_m(R) = p · F_m(R)                  carburant simulé à l'allure du mode (€)
       + Péage(R)                    montant exact entrée-sortie (€)
       + v_m · T_m(R) / 3600         valeur du temps du mode (€/h × s)
       + Σ_e a_m(e) · d_e / 1000     désagrément par km de route (€/km)
       + Σ_mouvements b_m(mouvement) désagrément par manœuvre (€)
       + Σ_événements q_m(événement) village, arrêt, sortie d'autoroute (€)
```

- `p` : prix du litre (réglage).
- `F_m`, `T_m` : carburant et temps simulés **avec la vitesse pratiquée** (§4.3) et le modèle
  énergétique (§4.4), à l'allure du mode.
- `v_m` : combien le mode accepte de payer pour une heure gagnée.
- `a_m`, `b_m`, `q_m` : désagréments, **en euros**. On peut les énoncer : « Éco paierait 0,30 € pour
  éviter 1 km de rue résidentielle ». Ils servent **à choisir**, jamais à afficher un coût.
- Contraintes dures (§4.8) : coût infini, pas un gros coût.

Pourquoi tout en euros : un seul étalon rend les arbitrages lisibles, réglables et testables. Le moteur
travaille déjà en litres équivalents, il suffit de diviser par `p`.

Chaque terme est enregistré séparément pour chaque itinéraire retenu : la carte peut afficher « 3 villages
de moins » ou « 2 sorties d'autoroute » sans recalcul.

### 4.3 La vitesse pratiquée

Aujourd'hui : vitesse = limite (ou défaut de classe), plafonnée. Une route à 80 est simulée à 80 dès que
la courbure le permet. Proposition :

```text
V_pratiquée(e) = min( V_légale(e), V_courbe(e), V_surface(e) ) × f_classe(classe, voies, agglomération)
                 × f_trafic(classe de trafic estimée, heure)        si connu
```

Plus des **délais aux nœuds** :

| Nœud ou mouvement | Délai moyen (à calibrer) | Fondement |
|---|---|---|
| Feu tricolore | 50 % de rouge × demi-cycle ≈ 15-25 s | Déjà 15 s aujourd'hui |
| Stop | arrêt complet + 3 à 10 s d'attente selon l'axe coupé | Aujourd'hui 2 s |
| Cédez-le-passage | ralentir à 20 km/h + 0 à 8 s | Absent |
| Giratoire | ralentir à 25-30 km/h | Présent (plafond 25) |
| Tourner à gauche en coupant un axe plus important | 5 à 20 s selon sa classe et son trafic | Absent |
| Priorité à droite en agglomération | ralentir à 30 km/h | Absent |
| Ralentisseur (`traffic_calming`) | ralentir à 30 km/h | Absent, tag disponible |
| Passage à niveau | 0 à 60 s, moyenne faible | Présent (vitesse 0 au nœud) |

Les facteurs `f_classe` se calibrent sur les traces GPS réelles de Théo (§8.5) : vitesse moyenne
observée par classe de route, limite et type de zone. C'est ce qui rend l'ETA comparable à celle de
Waze, et c'est ce qui donne à Éco une durée juste à comparer à Rapide.

### 4.4 Le modèle de consommation

Le modèle actuel est bon pour la physique de la voiture (roulement, air, pente, inertie, freinage) mais
suppose un moteur au rendement constant. Proposition : un modèle de type « ligne de Willans », standard
en modélisation de consommation :

```text
Puissance carburant = ( P_roues / η_transmission + P_auxiliaires + P_frottements(régime) ) / η_indiqué
régime = vitesse × rapport engagé ; rapport = le plus haut qui garde le régime ≥ 1250 tr/min (diesel)
P_frottements(N) = PMF(N) × cylindrée × N / 120,  PMF(N) ≈ 0,97 + 0,15·N/1000 + 0,05·(N/1000)² bar
```

Calcul indicatif, calibré pour donner la même valeur qu'aujourd'hui à 75 km/h (3,5 L/100) :

| km/h | 30 | 40 | 50 | 60 | 70 | 80 | 90 | 110 | 130 |
|---|---|---|---|---|---|---|---|---|---|
| Régime (tr/min) | 1300 | 1290 | 1250 | 1500 | 1750 | 2000 | 2250 | 2750 | 3250 |
| Avec régime (L/100) | **3,51** | **3,04** | 2,83 | 3,05 | 3,34 | 3,68 | 4,06 | 4,98 | 6,09 |
| Actuel (L/100) | 2,60 | 2,60 | 2,74 | 2,98 | 3,31 | 3,71 | 4,18 | 5,31 | 6,70 |

Lecture : de 50 à 90 km/h les deux modèles sont proches ; **en dessous de 45 km/h le modèle actuel
sous-estime de 15 à 35 %**, au-dessus de 100 km/h il surestime de 5 à 10 %. L'avantage artificiel des
petites routes lentes disparaît. Les rapports de boîte et la courbe de frottement sont des ordres de
grandeur pour une 306 HDi, à remplacer par une calibration (étape 6) : saisie de deux valeurs par
l'utilisateur (conso à 75 et en ville), puis journal des pleins (PLAN étape G).

Ce changement touche `KinematicPath.java` et impose `HC.VERSION` 14 : **décision de Théo** (§10).

### 4.5 Les événements

Ce que le conducteur ressent comme une « chose qui arrive » sur la route, détecté sur le tracé :

| Événement | Détection (tags disponibles dans les cartes) | Coût proposé |
|---|---|---|
| Traversée d'agglomération | Passage d'une limite ≥ 70 à une limite ≤ 50, ou `estimated_town_class` élevé, sur ≥ 200 m | carburant (freinage + relance) + temps + `q_village` |
| Arrêt complet | `highway=stop`, `traffic_signals`, passage à niveau | carburant + délai (§4.3) + `q_arrêt` |
| Relance | Toute baisse de vitesse cible ≥ 20 km/h suivie d'une remontée | énergie cinétique perdue (déjà simulée) |
| Entrée/sortie d'autoroute | Passage `motorway_link` ↔ autre classe | temps des bretelles + `q_bretelle` |
| Manœuvre | Changement de route avec angle > 45°, classée gauche/droite, axe coupé ou non | délai (§4.3) + `b_manœuvre` |
| Demi-tour | Angle > 165° hors départ | **interdit** |
| Petite route | `unclassified` sans limite, `residential`, `service`, étroite à double sens, revêtement dégradé, hors 500 m des extrémités | `a(e)` par km |
| Montée ou descente forte | Pente filtrée > 6 % sur > 300 m | déjà dans la physique ; en Extremiling, `q_pente` (freinage obligatoire en descente = énergie perdue) |

### 4.6 Péages : le graphe des échangeurs

C'est le cœur du Compromis. Idée : **le choix de l'autoroute se fait échangeur par échangeur**.

Construction :

1. Prendre le tracé Rapide (et, si l'autoroute n'est pas sur ce tracé, le meilleur couloir autoroutier).
2. Lister les **échangeurs** le long des sections payantes : chaque endroit où l'on peut entrer ou sortir
   (`motorway_link`), plus le départ et l'arrivée. Typiquement 5 à 30 échangeurs.
3. Pour chaque paire d'échangeurs **consécutifs**, chercher par le réseau gratuit le meilleur chemin
   entre la sortie de l'un et l'entrée de l'autre. Ce sont des **recherches courtes** (quelques km à
   quelques dizaines de km), donc rapides.
4. Pour chaque paire (entrée i, sortie j) sur l'autoroute, prendre le **prix exact** de la matrice
   (système fermé) ou la somme des barrières franchies (système ouvert), avec le temps et le carburant
   de la section.
5. On obtient un petit graphe orienté sans cycle : nœuds = échangeurs, arêtes = « autoroute de i à j »
   ou « route gratuite de i à i+1 ».

Sur ce petit graphe, la **frontière exacte temps/argent** se calcule en quelques millisecondes (recherche
bicritère par étiquettes). Elle contient d'office :

- **sortir juste avant une barrière** : en système ouvert, l'arête gratuite i → i+1 contourne la barrière ;
- **les sections les plus rentables** : chaque section payante a un rendement `r = minutes gagnées / €
  payés` ; la frontière les ajoute dans l'ordre du rendement ;
- **les effets de matrice** : en système fermé, sortir un échangeur plus tôt peut faire baisser le prix
  plus que la distance ne le laisse penser ; le prix exact de chaque paire le révèle.

Chaque sortie-rentrée a un coût (`q_bretelle` + temps des bretelles + relance). Cela suffit à éviter le
« yo-yo », et on ajoute une borne dure : au plus 2 sorties intermédiaires (3 au-delà de 300 km).

Pour un trajet sans autoroute, le même principe vaut avec les voies rapides gratuites (2×2 voies) contre
les départementales : la frontière se fait sur le temps et le carburant.

Le tracé final est ensuite **rejoué en entier** par le moteur (comme aujourd'hui) et repassé dans la
matrice de péage exacte : le graphe sert à choisir, le rejeu sert à chiffrer.

### 4.7 La frontière temps / argent

Pour une valeur du temps `v`, minimiser `J = argent + v × temps (+ désagréments)` donne un itinéraire
optimal pour ce `v`. En faisant varier `v`, on parcourt la frontière :

```text
v = ∞    → Rapide
v = v_C  → points intermédiaires (Compromis, surtout via le graphe des échangeurs)
v = v_E  → Éco
v = v_X  → Extremiling (seuil 5 €/h au-delà d'Éco, allure calculée, désagréments propres)
```

C'est la méthode de PLAN étape C, avec deux ajouts : le péage est un vrai coût dans la recherche
(dérivé de `toll-data.js` en €/km par section, pour la découverte seulement), et les désagréments sont
dans le coût, pas seulement dans les filtres.

**Le Compromis** est le **coude** de la frontière : le point qui maximise la distance à la droite
Rapide–Éco dans le plan (temps normalisé, coût normalisé). Les formules de la .71 (`t < 0,75`,
`c < 0,75`, part de péage entre 25 et 75 %) restent les garde-fous.

### 4.8 Qualité d'un tracé : les filtres universels

Appliqués à tout candidat, quel que soit le mode, **avant** de lui donner un rôle :

| Filtre | Règle | Pourquoi |
|---|---|---|
| Légalité | 0 m à contre-sens, 0 m sur accès interdit (vérifié sur les tags du tracé rejoué) | P5 |
| Demi-tour | 0 hors des 300 premiers mètres | P2, P5 |
| Optimalité locale | Pour des fenêtres glissantes de longueur `max(2 km, 10 % du trajet)`, le morceau de tracé ne coûte pas plus de `(1 + ε)` fois le meilleur chemin entre ses deux bouts, pour le coût du mode (`ε` = 10 %) | Supprime boucles, zigzags, contournements de cercles interdits |
| Petites routes | Hors 500 m des extrémités : ≤ 300 m, ou ≤ 2 % de la longueur, sauf si aucune alternative à moins de 5 % de coût | P2 |
| Manœuvres | Manœuvres par 10 km ≤ 1,5 × celles de Rapide + 2 | P4 |
| Distinct | Recouvrement avec chaque autre carte < 70 % (ou critère actuel §4.2.4 du cahier) | Pas de doublon |
| Allongement borné | `J_mode(R) ≤ (1 + 0,15) × J_mode(meilleur)` pour une variante | Variante honnête |

Le test d'optimalité locale vient de la littérature des itinéraires alternatifs (Abraham, Delling,
Goldberg, Werneck, « Alternative routes in road networks », 2010) : partage limité, optimalité locale,
allongement uniformément borné. Il se calcule avec quelques recherches locales courtes, ou de façon
approchée en comparant chaque fenêtre au tracé Rapide quand ils se rejoignent.

### 4.9 Le rendement : la règle commune à tous les modes (règle de Théo)

Le **rendement** d'un choix, c'est ce qu'il rapporte par heure perdue :

```text
rendement = euros économisés / heures perdues        (en €/h)
```

Chaque mode a un **seuil** : il ne fait un choix plus lent que si ce choix rapporte au moins le seuil.
Pour un péage, c'est le même raisonnement à l'envers : un mode paie une section si elle coûte **moins**
que son seuil par heure gagnée.

| Mode | Seuil | En clair |
|---|---|---|
| Rapide | aucun | le temps d'abord |
| Compromis | 20 €/h, ou le prix de l'heure du Rapide s'il est plus élevé | paie une section si elle fait gagner au moins 3 min par euro ; quand l'autoroute entière coûte plus cher que ça à l'heure (A65 : 35 €/h), le Compromis doit rester une meilleure affaire que le Rapide |
| Éco | **10 €/h** | une heure perdue doit rapporter au moins 10 € (1 min ↔ 0,17 €), à peu près un SMIC horaire net : une économie qui rapporte moins que ça ne vaut pas le temps du conducteur moyen |
| Extremiling | 5 €/h, **à partir d'Éco** | chaque pas au-delà d'Éco doit rapporter au moins 5 €/h ; on s'arrête au premier qui rapporte moins |

C'est la même chose que minimiser `argent + seuil × temps` (§4.2) : un choix est pris si et seulement
si son rendement dépasse le seuil. La règle de Théo et le coût généralisé sont donc **un seul et même
calcul**, et la carte peut toujours afficher le rendement de ses choix.

**Ce que ça donne sur le banc** (0.8.75, durées du modèle actuel ; script
`research/modele-conso/rendement-banc.cjs`) :

| Pau → Biarritz, du moins cher au plus rapide | Payer | Pour gagner | Rendement |
|---|---|---|---|
| Extremiling 162 min → Éco 151 min | 0,67 € | 11 min | 3,6 €/h |
| Éco → gratuit 147 min | 0,34 € | 3 min | 6,2 €/h |
| gratuit → 1ᵉʳ compromis 136 min (3,20 € de péage) | 5,95 € | 12 min | **30,5 €/h** |
| → compromis 120 min, 106 min, 92 min | 2 € par pas | 14-16 min par pas | 6,6 à 8,9 €/h |
| → Rapide 75,5 min | 2,71 € | 16 min | 10,2 €/h |

| Pau → Valdurenque | Payer | Pour gagner | Rendement |
|---|---|---|---|
| Extremiling 318 min → Éco 268 min | 1,94 € | 50 min | **2,3 €/h** |
| Éco → compromis 264 min (1,70 € de péage) | 2,00 € | 5 min | 25,5 €/h |
| → compromis 191 min (13,80 € de péage) | 17,25 € | 72 min | 14,3 €/h |
| → Rapide 184 min | 3,87 € | 7 min | 32,7 €/h |

Quatre leçons :

1. **Les Extremiling actuels ne passent pas la règle** : 3,6 et 2,3 €/h au-delà d'Éco, sous le seuil de
   5 €/h. C'est le « logarithmique vénère » que Théo veut éviter : 50 min pour 1,94 €.
2. **Entrer sur l'autoroute coûte cher, la suite est bon marché.** Sur Pau → Biarritz, le premier
   morceau payant coûte 30,5 € par heure gagnée, les suivants 7 à 10 €/h. La courbe n'est pas
   régulière : aucun seuil ne choisit les compromis du milieu (à 5 €/h on reste en Éco, à 15 €/h on
   prend tout). Une recherche qui fait seulement varier la valeur du temps (PLAN étape C) **ne peut pas
   trouver ces compromis**. Le graphe des échangeurs (§4.6), qui calcule tous les points de la frontière,
   le peut. C'est un argument fort pour lui.
3. **Les durées doivent être justes avant tout réglage.** Le modèle met 2 h 31 sur la route gratuite
   Pau → Biarritz ; en vrai c'est plutôt de l'ordre de 1 h 50 (à vérifier). Avec la durée du modèle, le
   gratuit rapporte 11,9 €/h face à Rapide, juste au-dessus du seuil Éco ; avec une durée réaliste,
   plutôt 25 €/h. Un seuil appliqué à des durées fausses donne des choix faux. D'où la vitesse pratiquée
   (§4.3) avancée dans la feuille de route (§10).
4. **Pau → Valdurenque en Éco reste gratuit** jusqu'à une valeur du temps de 14 €/h : 1 h 24 de plus
   pour 23 € d'économie, soit 16,5 €/h. Selon la règle, c'est rentable pour le conducteur moyen.

### 4.10 L'allure est une décision (règle de Théo)

Sur une section de longueur `d`, rouler à la vitesse `V` coûte `p × f(V) × d` en carburant et
`d / V` en temps. La vitesse qui minimise `argent + seuil × temps` est celle où ralentir d'un cran ne
rapporte plus le seuil. Elle dépend **de la voiture** (sa consommation) et **du seuil du mode**.

Rendement de chaque palier de vitesse (modèle avec régime §4.4, 1,75 €/L, sur 100 km ; script
`research/modele-conso/allure.cjs`) :

| Palier | Voiture sobre (3,5 L/100 à 75, réglage par défaut) | Voiture courante (6 L/100 à 75) |
|---|---|---|
| 130 → 110 sur autoroute | 1,94 € pour +8 min = **13,8 €/h** | 3,32 € pour +8 min = **23,7 €/h** |
| 110 → 100 | 9,3 €/h | 15,9 €/h |
| 110 → 90 | 8,0 €/h | 13,7 €/h |
| 90 → 80 | 4,9 €/h | 8,4 €/h |
| 80 → 70 | **3,3 €/h** | **5,7 €/h** |
| 70 → 60 | 2,1 €/h | 3,6 €/h |

Vitesse rentable sans limite légale (la limite et un plancher d'acceptabilité s'appliquent ensuite) :

| Seuil | 5 €/h (Extremiling) | 10 €/h (Éco) | 20 €/h (Compromis) |
|---|---|---|---|
| Voiture sobre | 86 km/h | 107 km/h | 130 km/h |
| Voiture courante | 72 km/h | 90 km/h | 113 km/h |

Ce qu'on en tire :

- **Passer de 130 à 110 sur autoroute est presque toujours rentable** (14 à 24 €/h) : Éco le fait,
  Compromis aussi avec une voiture courante.
- **Rouler à 70 au lieu de 80 ne rapporte que 3 à 6 €/h.** C'est rentable pour Extremiling avec une
  voiture courante, pas avec la voiture sobre du réglage par défaut. Extremiling ne doit donc pas fixer
  70 partout : il roule à **l'allure qui rapporte au moins son seuil avec la voiture de l'utilisateur**,
  souvent 70-75 km/h, plutôt 80 avec une voiture très sobre.
- L'allure s'affiche **dans** la carte (« 110 sur l'autoroute, 80 ailleurs ») ; elle ne crée pas de carte
  à part (cahier §2 : pas de doublon pour une simple vitesse différente).
- **Planchers d'acceptabilité** (conducteur moyen), proposés : Éco ne descend pas sous 100 km/h sur
  autoroute, 90 sur voie rapide, 70 sur route ; Extremiling pas sous 90 sur autoroute (vitesse des
  poids lourds) et 70 sur route. Ces planchers priment sur le calcul.

Les chiffres exacts dépendent du modèle de consommation (§4.4) : avec le modèle actuel à rendement
constant, les rendements sont environ 20 % plus élevés, les conclusions ne changent pas.

### 4.11 Les deux familles : sans péage et avec péages (règle de Théo)

Chaque calcul produit deux frontières séparées :

- **Famille gratuite** : les meilleurs itinéraires sans aucun péage, avec leur allure. Elle contient
  toujours l'Éco « sans péage » et sert de référence affichée : « Sans péage : 9,90 €, 2 h 27 ».
- **Famille payante** : le graphe des échangeurs (§4.6) avec les prix exacts.

Les modes choisissent dans les deux familles avec leur seuil ; la carte dit toujours sa famille et, si
elle paie, ce que chaque section rapporte. Le réglage « Sans péage » supprime la famille payante. Pour
le conducteur qui compte, la question « combien je paie de péage et pour gagner combien de temps » a
toujours une réponse visible.

---

## 5. Les modes, un par un

Chaque mode : l'intention en une phrase de conducteur, l'objectif, l'allure, les préférences de route,
les garde-fous, ce que dit la carte, les critères d'acceptation (testables au banc).

Valeurs par défaut **proposées**, à valider par Théo (§10) et à régler sur le corpus (§8).

### 5.1 Rapide — « Arriver le plus tôt possible, comme Waze »

- **Objectif** : minimiser `T` (vitesse pratiquée + délais aux nœuds + trafic s'il est connu), puis le
  coût en départage.
- **Allure** : vitesse pratiquée (pas la limite légale brute).
- **Désagréments** : faibles mais non nuls, en secondes équivalentes : pas de lotissement pour gagner
  20 s. Proposé : résidentielle +40 s/km, `service` +180 s/km, manœuvre « gauche en coupant un axe »
  +10 s.
- **Garde-fous** : filtres universels.
- **La carte dit** : heure d'arrivée, coût, péages.
- **Acceptation** :
  - ETA à ±10 % de la durée réelle sur les traces de Théo (§8.5) ;
  - jamais plus de 2 % plus lent que la meilleure route légale trouvée par les autres recherches.

### 5.2 Éco — « Payer le moins possible sans y passer la journée »

L'image de Théo : en général, des départementales et nationales gratuites à 80. Le public : le
conducteur du quotidien qui compte chaque euro de péage et de carburant.

- **Objectif** : `J_E = argent + v_E × temps + désagréments`, avec `v_E` = **10 €/h** (aujourd'hui
  5,25) : chaque choix plus lent doit rapporter au moins 10 € par heure perdue (§4.9).
- **Péages** : Éco paie une section seulement si elle coûte moins de 10 € par heure gagnée (rare, mais
  ça arrive : petite barrière qui évite un long détour). Sinon il reste dans la famille gratuite.
- **Garde-fou de durée** : `T_E ≤ 2 × T_Rapide + 15 min` (implémenté en 0.8.90). La première idée,
  1,5 × Rapide + 10 min, écartait la route gratuite Pau → Biarritz (151 min contre 75,5) alors qu'elle
  rapporte 11,9 €/h : les durées simulées sur petites routes sont encore pessimistes (§4.9, leçon 3).
- **Carte Éco montrée seulement si elle rapporte au moins 5 €/h** face au Rapide (implémenté en
  0.8.90) : choisie avec le seuil de 10 €/h, mais pas retirée si elle rapporte entre 5 et 10 €/h, pour
  le conducteur qui compte chaque euro. En dessous de 5 €/h, le tracé reste visible comme Variante.
- **Allure** : la vitesse qui rapporte au moins 10 €/h avec la voiture de l'utilisateur (§4.10), bornée
  par la limite et par les planchers (100 sur autoroute, 90 sur voie rapide, 70 sur route). Avec une
  voiture courante : environ 110 sur autoroute, 90 sur voie rapide, 80-90 sur route.
- **Préférences de route** : forte pour les grands axes gratuits où l'on roule à 70-90 sans arrêt
  (trunk, primary, secondary limités à ≥ 70) ; `a` = 0,10 €/km en `unclassified`, 0,30 €/km en
  résidentielle, 1 €/km en `service`, hors 500 m des extrémités ; `q_village` ≈ 0,20 € ;
  `b_manœuvre` ≈ 0,05 € (0,15 € en coupant un axe).
- **Taux de change garanti** : chaque minute de plus que Rapide économise au moins `v_E / 60`
  ≈ 0,17 €. Affiché.
- **La carte dit** : « −14,90 € pour +40 min, sans péage, par les départementales, 80 km/h », nombre de
  villages.
- **Acceptation** :
  - sur le corpus, 0 Éco dont le gain par heure perdue est < `v_E` ;
  - 0 Éco au-delà du plafond de durée ;
  - km de petites routes hors extrémités ≤ 2 % (sauf absence d'alternative démontrée) ;
  - sur Pau → Biarritz, Éco suit l'axe gratuit principal (à confirmer par Théo sur la carte).

### 5.3 Compromis — « Payer seulement les péages qui valent le coup »

- **Objectif** : le coude de la frontière temps/argent, calculé sur le graphe des échangeurs (§4.6),
  puis rejoué.
- **Règles propres** :
  - chaque section payante gardée coûte au plus `v_C` par heure gagnée (proposé : 20 €/h, soit au
    moins 3 min gagnées par euro), ou au plus le prix de l'heure du Rapide face à Éco quand il est plus
    élevé (0.8.90, appliqué au tracé entier faute de graphe des échangeurs : avec 20 €/h fixes, le banc
    perdait le Compromis Pau → Bordeaux à 27,8 €/h alors que l'A65 entière coûte 35 €/h) ;
  - allure : celle qui rapporte au moins 20 €/h (130 avec une voiture sobre, environ 115 avec une
    voiture courante) ;
  - chaque portion gratuite qui remplace l'autoroute économise ≥ 0,50 € ;
  - au plus 2 sorties intermédiaires (3 au-delà de 300 km) ;
  - garde-fous de la .71 (`t < 0,75`, `c < 0,75`, part de péage 25 à 75 % du péage Rapide).
- **Sans autoroute payante sur le trajet** : même principe entre voies rapides gratuites et
  départementales ; Compromis n'existe que s'il est sur la frontière, au milieu.
- **La carte dit** : la liste des sections payées, chacune avec ses minutes et ses euros :
  « A64 Pau → Orthez : 3,20 € pour −19 min ; puis D817 ». « Sortie avant la barrière de … » quand c'est
  le cas.
- **Acceptation** :
  - Pau → Valdurenque et retour : un Compromis apparaît **sans** ouvrir « Chercher un compromis », au
    moins aussi bon que les milieux de la .71 (9,10 € et 7,80 € de péage) ;
  - 0 compromis avec plus de sorties que la borne ;
  - moins de jobs moteur que la .89 pour un résultat égal ou meilleur.

### 5.4 Extremiling — « Le moins de carburant possible, sur une route qui coule, sans y passer la nuit »

Règle de Théo : se doser au rendement sur la frontière, pas aller à l'extrême.

- **Méthode** : partir d'Éco, puis avancer sur la frontière vers moins de carburant (autre tracé, allure
  plus basse, moins de villages et d'arrêts) **tant que chaque pas rapporte au moins `v_X` = 5 €/h**. On
  s'arrête au premier pas qui rapporte moins : c'est le coude de la courbe. Formellement,
  `J_X = argent + v_X × temps + désagréments_X` sur le même ensemble de candidats qu'Éco, avec
  l'allure calculée (aujourd'hui `v_X` = 0 dans sa recherche propre).
- **Garde-fou de durée** : `T_X ≤ 1,8 × T_Rapide + 15 min`.
- **Allure** : la vitesse qui rapporte au moins 5 €/h avec la voiture de l'utilisateur (§4.10) :
  souvent 70-75 sur route avec une voiture courante, plutôt 80 avec une voiture très sobre ; jamais
  sous 70 sur route ni sous 90 sur autoroute (le 70 n'interdit pas l'autoroute, cahier §2).
- **Conséquence honnête** : sur le banc actuel, les deux Extremiling rapportent 2,3 et 3,6 €/h au-delà
  d'Éco ; ils seraient refusés. Extremiling gagnera sa place surtout là où il évite des villages et des
  arrêts (une fois ceux-ci comptés, §4.5) et avec des voitures qui consomment plus.
- **Préférences de route** (ce qui fait une bonne route d'hypermileur) :
  - limite 70-90 (on roule à 70 sans être une gêne anormale), classe de trafic estimée faible ;
  - peu de villages : `q_village` ≈ 0,40 € (le double d'Éco) ;
  - peu d'arrêts et de relances : `q_arrêt` ≈ 0,15 € par stop ou feu ;
  - pas de descentes qui obligent à freiner (`q_pente`) ;
  - petites routes acceptées si elles sont fluides (limite ≥ 70, peu d'intersections), refusées si elles
    sont lentes, étroites ou en agglomération.
- **Garantie** : calculé sur le **même ensemble de candidats** qu'Éco (PLAN étape B), donc
  `F(Extremiling) ≤ F(Éco)` par construction ; s'il n'y a pas mieux, Extremiling = tracé Éco avec son allure propre.
- **La carte dit** : litres et euros économisés vs Éco, ce que ça rapporte par heure, villages et arrêts
  évités, l'allure conseillée.
- **Acceptation** :
  - 0 cas où Extremiling consomme plus qu'Éco ;
  - 0 pas au-delà d'Éco qui rapporte moins de `v_X` ; à défaut, Extremiling = tracé Éco avec son allure ;
  - nombre de villages et d'arrêts ≤ ceux d'Éco sur le même trajet, sauf gain de carburant démontré ;
  - plafond de durée respecté.

### 5.5 Variante — « Une autre vraie route, si je la préfère »

Pas un objectif de coût : une **alternative honnête** quand il manque un vrai Éco ou Compromis, ou à la
demande (« Autre route »).

- **Méthode** : pénalité sur les arêtes des cartes déjà choisies (× 1,3 à 1,5), nouvelle recherche, puis
  filtres §4.8 : recouvrement < 70 %, optimalité locale, `J ≤ 1,15 × J` du mode de référence.
- **Distinctive** : la carte dit ce qui la distingue, calculé : « par Tarbes », « évite Toulouse »,
  « 4 villages de moins », « que des grands axes ». Le nom d'une ville traversée vient du tracé ; les
  cartes RD5 n'ont pas les numéros de route (`ref`), il faudra une source à part pour « par la D817 ».
- **Préférence de l'utilisateur** : si l'utilisateur choisit souvent la même variante sur un trajet
  connu, on peut la retenir comme couloir préféré (proposition à valider).
- **Acceptation** : 0 variante dominée en temps **et** en coût par une autre carte (déjà en place), 0
  variante qui échoue à l'optimalité locale.

### 5.6 Résumé des paramètres proposés

| | Rapide | Compromis | Éco | Extremiling |
|---|---|---|---|---|
| Seuil de rendement (§4.9) | aucun | paie si ≤ max(20 €/h, prix de l'heure du Rapide) | 10 €/h (carte dès 5 €/h) | 5 €/h au-delà d'Éco |
| Famille (§4.11) | les deux | payante | gratuite, sauf péage < 10 €/h gagnée | gratuite, sauf péage < 5 €/h gagnée |
| Plafond de durée | — | `t < 0,75` | 2 × Rapide + 15 min ; carte si ≥ 5 €/h | 1,8 × Rapide + 15 min |
| Allure (§4.10) | vitesse pratiquée, légale | palier ≥ 20 €/h | palier ≥ 10 €/h, planchers 100 / 90 / 70 | palier ≥ 5 €/h, planchers 90 / 70 |
| Rue résidentielle | +40 s/km | 0,30 €/km | 0,30 €/km | 0,30 €/km |
| `unclassified` lente | +15 s/km | 0,10 €/km | 0,10 €/km | 0,05 €/km si fluide, sinon 0,15 |
| Village | délais réels | 0,20 € | 0,20 € | 0,40 € |
| Stop, feu | délais réels | 0,05 € | 0,05 € | 0,15 € |
| Sortie d'autoroute | temps des bretelles | 0,30 € | 0,30 € | 0,30 € |
| Sorties intermédiaires max | — | 2 (3 si > 300 km) | — | — |

---

## 6. Les variables

### 6.1 Données de carte (RD5, `lookups.dat` vérifié)

| Variable | Dispo | Utilisée aujourd'hui | Rôle proposé |
|---|---|---|---|
| `highway` (classe) | oui | oui | classe, désagrément, vitesse pratiquée |
| `maxspeed`, `maxspeed:forward/backward`, `zone:maxspeed` | oui | oui | vitesse légale, détection d'agglomération |
| `lanes` | oui | oui (voie étroite) | vitesse pratiquée, axe structurant |
| `oneway`, `junction` | oui | oui | légalité, giratoires |
| `access`, `motorcar`, `motor_vehicle`, `vehicle` (+ `destination`) | oui | oui | légalité |
| `toll`, `motorroad` | oui | oui | péage, voie rapide |
| `surface`, `smoothness`, `tracktype` | oui | oui | vitesse, désagrément |
| `estimated_town_class` (1-6) | oui | **non** (sauf option `consider_town` désactivée) | villages, vitesse pratiquée |
| `estimated_traffic_class` (1-7) | oui | **non** | vitesse pratiquée, choix Extremiling |
| `traffic_calming` (voie et nœud) | oui | **non** | ralentisseurs |
| `noexit` | oui | **non** | éviter les impasses en transit |
| `lit`, `sidewalk` | oui | **non** | indices d'agglomération |
| `bus`, `psv`, `busway` | oui | partiel | légalité des voies réservées |
| `construction` | oui | indirect | légalité |
| `bridge`, `tunnel` | oui | diagnostic | tunnel : guidage |
| Nœud : `traffic_signals`, `stop`, `give_way` (+ `direction`) | oui | feux et stops ; **pas** `give_way` ni le sens | délais aux nœuds |
| Nœud : `crossing`, `railway=level_crossing`, `barrier`, `toll_booth` | oui | oui | délais, légalité, péage |
| Altitude | oui | oui | pente, énergie |
| Géométrie (courbure) | oui | oui | vitesse en courbe |
| `ref` (numéro de route), `width`, `*:conditional` | **non** | — | manque : noms de route, rues étroites, sens unique horaire |

### 6.2 Données hors carte

| Variable | Source | Rôle |
|---|---|---|
| Prix du litre | réglage | `p` |
| Véhicule : masse, conso à 75, carburant | réglage | modèle énergétique |
| Conso en ville (nouveau) | réglage | calibration du régime (§4.4) |
| Péages | `toll-data.js` (matrices, barrières, système ouvert/fermé) | graphe des échangeurs, prix exact |
| Trafic | TomTom facultatif, observations partielles | correctif de `T` |
| Heure de départ | horloge | facteur de trafic (plus tard) |
| Zones radar | `danger-data.js` | affichage ; peut alourdir `q_village` |
| Traces GPS réelles | export de l'app | calibrer la vitesse pratiquée et les délais |
| Pleins | journal (PLAN étape G) | calibrer la consommation |

### 6.3 Réglages de l'utilisateur

Sans péage, sans autoroute, forcer les gros axes (inchangés et indépendants). Proposition à décider :
un réglage caché « Mon temps vaut … €/h » qui déplace `v_E` et désigne le compromis « Conseillé ».

### 6.4 Attributs calculés par itinéraire (affichables et testables)

Durée, carburant, péages, coût complet, km par classe de route, km de petites routes hors extrémités,
nombre de villages, d'arrêts, de manœuvres, de sorties d'autoroute, de demi-tours, mètres à contre-sens
(doit valoir 0), D+ / D−, taux de change vs Rapide (€/h), sections payantes (entrée, sortie, prix,
minutes gagnées).

---

## 7. Cahier des charges

Exigences numérotées, chacune vérifiable par le banc ou le corpus.

### Légalité et tracé

- **EX-01** Aucun mètre à contre-sens ni sur un accès interdit, tous modes, tous trajets du corpus.
- **EX-02** Aucun demi-tour hors des 300 premiers mètres.
- **EX-03** Tout tracé passe le test d'optimalité locale (`ε` = 10 %).
- **EX-04** Hors 500 m des extrémités, petites routes ≤ 300 m ou ≤ 2 % de la longueur, sauf absence
  d'alternative démontrée par le test local.
- **EX-05** Départ et arrivée restent accessibles même par une petite rue (cahier §2, inchangé).

### Modes

- **EX-10** Rapide : ETA à ±10 % des durées réelles sur les traces disponibles.
- **EX-11** Éco : gain par heure perdue ≥ `v_E` et durée ≤ plafond.
- **EX-12** Compromis : présent d'office quand la frontière a un milieu qualifié ; sections payées
  listées avec leur rendement ; sorties intermédiaires ≤ borne.
- **EX-13** Extremiling : carburant ≤ Éco ; chaque pas au-delà d'Éco rapporte ≥ 5 €/h ; villages et
  arrêts ≤ Éco sauf gain démontré.
- **EX-16** Allure : chaque mode roule à la vitesse qui rapporte son seuil avec la voiture de
  l'utilisateur, sans descendre sous les planchers ; elle est affichée dans la carte.
- **EX-17** Chaque résultat montre la meilleure option sans péage, même quand une carte payante est
  choisie (sauf réglage « Sans péage », où il n'y a que celle-là).
- **EX-14** Variante : non dominée, distincte (< 70 % de recouvrement), localement optimale,
  `J ≤ 1,15 × J` de référence.
- **EX-15** Aucune carte en double (tracés identiques à la tolérance actuelle).

### Péages et chiffres

- **EX-20** Prix final = matrice exacte du tracé rejoué ; le tarif moyen par km ne sert qu'à la
  découverte.
- **EX-21** Un coût inconnu reste inconnu (cahier §2, inchangé).
- **EX-22** Chaque carte affiche son taux de change vs Rapide quand les deux coûts sont connus.

### Temps de calcul

- **EX-30** Première carte (Rapide) < 3 s sur téléphone pour un trajet de 300 km.
- **EX-31** Toutes les cartes < 15 s sur téléphone pour 300 km, < 30 s pour 800 km.
- **EX-32** Nombre de jobs moteur ≤ 12 pour un trajet normal (aujourd'hui 25 à 42).
- **EX-33** Résultat identique sur deux passes (déterminisme).

### Explicabilité

- **EX-40** Chaque carte a une phrase qui dit ce qui la distingue, calculée à partir des attributs §6.4.

---

## 8. Plan de tests et de simulations

### 8.1 Étape 0 : la radiographie d'itinéraire

Un outil (`tools/xray/`) qui prend un itinéraire rejoué et sort, segment par segment : classe, limite,
sens unique et sens parcouru, accès, classe d'agglomération et de trafic, vitesse simulée, nœuds
(feux, stops, cédez), angles de virage. Puis les attributs §6.4 et les drapeaux :

- contre-sens, accès interdit, demi-tour, boucle ;
- détours locaux (fenêtre comparée au meilleur chemin local) ;
- petites routes hors extrémités ;
- villages, arrêts, manœuvres, sorties d'autoroute ;
- taux de change vs Rapide.

Sortie : un JSON par trajet et un tableau, plus une **carte HTML** par trajet avec les points
problématiques en couleur, pour que Théo voie les défauts sans lire de chiffres. Pas de changement de
comportement dans cette étape : c'est l'état zéro mesuré.

### 8.2 Corpus de trajets

Les cartes du banc couvrent latitude 40-45, longitude −5 à 5 (Sud-Ouest, Occitanie, Bordeaux,
Montpellier). Corpus proposé, environ 40 trajets **dans les deux sens** :

| Famille | Exemples | Ce qu'on teste |
|---|---|---|
| Urbain | Pau centre ↔ quartiers, traversée de Toulouse, Bayonne | sens uniques, rues étroites, manœuvres |
| Périurbain, 10-30 km | Pau → Orthez, Pau → Nay, Tarbes → Lourdes | rocades contre départementales, villages |
| Rural | Gers (Auch → Condom), Lot-et-Garonne | Extremiling, routes fluides, villages |
| Montagne | Pau → Gourette, Pau → Luchon | pentes, freinage, courbes |
| Autoroute moyenne | Pau → Biarritz, Pau → Toulouse, Tarbes → Toulouse | Compromis A64, barrières |
| Péage cher | Pau → Bordeaux (A65 contre gratuit), Bayonne → Bordeaux | sortie avant barrière, rendement |
| Long | Pau → Valdurenque, Pau → Montpellier, Bordeaux → Montpellier | graphe des échangeurs, temps de calcul |
| Cas terrain | Orthez petite route, A64 Tarbes Est → Tournay gratuite, cas de Théo | non-régression |

Chaque trajet est passé avec les réglages par défaut, puis sans péage, puis gros axes forcés.

### 8.3 Métriques et seuils

Pour chaque trajet et chaque mode : les attributs §6.4, le temps de calcul, le nombre de jobs, la
conformité à chaque exigence EX. Le tableau compare **avant / après** sur les mêmes cartes et la même
grille de tarifs (règle de PLAN §2.1).

### 8.4 Simulations de sensibilité

- **Balayage de la valeur du temps** : pour 10 trajets, tracer la frontière temps/argent obtenue avec
  `v` de 0 à 60 €/h. Vérifie que les modes tombent là où on les attend et révèle les « sauts » (deux
  tracés très différents pour des `v` voisins).
- **Prix du litre** de 1,50 à 2,20 € : les cartes doivent changer de façon continue et explicable.
- **Véhicule** : conso à 75 de 3,5 à 7 L/100, masse 1100 à 1800 kg.
- **Poids de désagrément** ×0,5 et ×2 : mesurer combien de km de petites routes et de villages on
  gagne, et combien de minutes ou d'euros on perd. Choisir le point où la courbe se coude.

### 8.5 Calibrage sur des trajets réels

Avec les traces exportées par Théo (`npm run replay`) :

- vitesse moyenne pratiquée par classe, limite, agglomération → facteurs `f_classe` ;
- délais réels aux feux, stops, giratoires, villages ;
- écart ETA simulée / durée réelle, par mode.

Avec les pleins (plus tard) : écart entre litres estimés et litres réels.

### 8.6 Le jugement de Théo

Les poids de désagrément sont des préférences, pas de la physique. Méthode : présenter à Théo 20 à 30
**paires** d'itinéraires sur un même trajet (deux tracés, leurs chiffres, leur carte), il choisit celui
qu'il prendrait. Un modèle de choix (logit) ajuste les poids `a`, `b`, `q` et `v` pour reproduire ses
choix. Ses préférences deviennent les valeurs par défaut, chiffrées et reproductibles.

### 8.7 Performance

Temps jusqu'à la première carte, jusqu'à la dernière, nombre de jobs, mémoire, sur PC et sur
l'émulateur (PLAN §0, environ 4 fois plus lent que le PC).

---

## 9. Architecture cible

```text
 Cartes RD5 ─┐
 Péages ─────┤
 Réglages ───┼─► Profil de coût (arête, nœud, mouvement) ─► Recherches (4 à 6) ─┐
 Véhicule ───┘        hypercruise-306-thermal.brf + KinematicPath              │
                                                                                ▼
                         Graphe des échangeurs ◄── Recherches locales courtes  Ensemble unique
                         (frontière exacte)                                    de candidats
                                  │                                              │
                                  └──────────────► Rejeu physique ◄──────────────┘
                                                       │
                                     Filtres universels (§4.8) ─► Rôles (Rapide, Compromis,
                                                                  Éco, Extremiling, Variante)
                                                       │
                                                 Explication (phrase, attributs)
```

Nouveaux modules proposés (noms provisoires) :

| Module | Rôle |
|---|---|
| `tools/xray/` | Radiographie et corpus (étape 0), hors application |
| `app/assets/mode-objectives.js` | **Source unique** des paramètres de chaque mode (§5.6) |
| `app/assets/corridor-graph.js` | Graphe des échangeurs et frontière exacte |
| `app/assets/route-quality.js` | Filtres universels et attributs §6.4 |
| Profil BRF + `KinematicPath.java` | Coûts de mouvement, événements, vitesse pratiquée, modèle de régime |

Ce qui disparaît à terme : la découverte par cercles interdits et points de passage, les recherches
« au cas où », l'appel séparé d'Extremiling, les poids dispersés dans 5 fichiers.

Ce qui reste : BRouter, le rejeu physique exact, la matrice de péage exacte, la promotion d'un compromis
en arrière-plan, l'annulation.

---

## 10. Feuille de route

Dans l'ordre. Chaque étape : tests verts, tableau du corpus avant/après, rien de supprimé avant que le
corpus montre égal ou mieux partout.

| Étape | Contenu | Critère de réussite | Touche le modèle physique ? |
|---|---|---|---|
| **0** | Radiographie + corpus de 40 trajets + carte HTML des défauts | État zéro chiffré ; les défauts que Théo voit sont reproduits | non |
| **1** | Légalité et tracé : vérification du sens sur le tracé rejoué, demi-tours, points de passage revus, test d'optimalité locale en filtre | EX-01 à EX-04 sur tout le corpus | non |
| **2** | Désagréments en euros : petites routes, villages, manœuvres, cédez-le-passage, ralentisseurs (profil + coût de mouvement) | Petites routes et villages en baisse mesurée, pour un coût ou un temps borné | coût de recherche seulement |
| **2 bis** | Durées réalistes : vitesse pratiquée et délais aux nœuds (§4.3), d'abord avec des valeurs de référence par classe de route, en attendant les traces | Pau → Biarritz gratuit proche de la durée réelle connue ; écarts par classe documentés | oui (temps) |
| **3** | Seuils de rendement et allure par mode (`mode-objectives.js`, §4.9-4.10), deux familles avec et sans péage (§4.11), ensemble unique de candidats (PLAN B) | EX-11, EX-13, EX-16, EX-17, EX-32 | non |
| **4** | Graphe des échangeurs pour le Compromis | EX-12 ; milieux Pau ↔ Valdurenque retrouvés d'office | non |
| **5** | Variantes honnêtes | EX-14, EX-15 | non |
| **6** | Modèle énergétique avec régime, calibration à deux valeurs | Écart au relevé réel quand Théo aura des pleins | **oui, `HC.VERSION` 14** |
| **7** | Vitesse pratiquée recalibrée sur les traces de Théo (Rapide « Waze ») | EX-10 | oui (temps) |

Pourquoi les durées avant les seuils : la règle du rendement compare des euros à des minutes. Avec des
minutes fausses (2 h 31 au lieu d'environ 1 h 50 sur Pau → Biarritz gratuit), elle prend des
décisions fausses (§4.9, leçon 3).

Le temps de calcul (EX-30 à EX-33) s'améliore surtout aux étapes 3 et 4, quand les recherches de
découverte disparaissent.

### État au 2026-11-19 au matin (0.8.90, nuit de travail autonome)

| Étape | État | Ce qui est fait |
|---|---|---|
| 0 | **Fait** | `tools/xray/` (radiographie, 46 trajets, cartes HTML), état zéro dans `docs/bench/xray-0.8.89.*` |
| 1 | **En partie** | `route-quality.js` : demi-tours, boucles et contournements locaux dominés écartés des rôles. Le contre-sens n'a été trouvé sur aucun tracé du corpus (0 m sur 147 tracés) : le défaut terrain vient d'ailleurs (guidage, recalcul, ou cas hors corpus) |
| 2 | **En partie** | Profil `.brf` : petites routes 5 fois plus pénalisées, traversées d'agglomération pénalisées. Pas encore de coût de manœuvre (Java) |
| 2 bis | À faire | Les durées restent pessimistes sur petites routes : la règle de rendement en tient compte par un garde-fou large |
| 3 | **En partie** | `mode-objectives.js` : seuils Éco 10 €/h (carte dès 5 €/h), Compromis, Extremiling 5 €/h. Pas encore l'allure par rendement ni les deux familles affichées |
| 4 à 7 | À faire | — |

Correctifs trouvés en mesurant : un trajet vers un centre-ville piéton (Montpellier) échouait
entièrement ; les profils `.brf` corrigés n'arrivaient jamais sur un téléphone déjà installé.
Détail et chiffres : `docs/notes/0.8.90.md`.

---

## 11. Décisions pour Théo

Tranché par Théo le 2026-11-19 (voir « Règles fixées par Théo ») : familles avec et sans péage
séparées, route et allure décidées à part, Éco pour le conducteur du quotidien, rendement de chaque
minute perdue, Extremiling au rendement. Reste à confirmer :

| # | Question | Ma proposition |
|---|---|---|
| D1 | Seuil d'Éco | 10 €/h pour choisir, carte montrée dès 5 €/h, garde-fou 2 × Rapide + 15 min (appliqué en 0.8.90) |
| D1b | Seuils de Compromis et d'Extremiling | 20 €/h et 5 €/h au-delà d'Éco |
| D1c | Planchers d'allure acceptables | Éco : 100 autoroute, 90 voie rapide, 70 route. Extremiling : 90 autoroute, 70 route |
| D2 | Éco doit-il passer ailleurs que Rapide ? (question ouverte de l'AUDIT) | Non : Éco est le meilleur pour son objectif ; s'il coïncide avec Rapide, une seule carte « Rapide = Éco » |
| D3 | Changer le modèle de consommation (`HC.VERSION` 14) ? | Oui, à l'étape 6, après les étapes sans risque |
| D4 | Combien de sorties d'autoroute au plus dans un Compromis ? | 2 (3 au-delà de 300 km) |
| D5 | Extremiling : garde-fou de durée en plus du rendement | 1,8 × Rapide + 15 min |
| D6 | Un réglage « Mon temps vaut … €/h » ? | Oui, caché dans les réglages, défaut 10 €/h |
| D7 | Les cas réels de sens interdit et de mini rues | Une trace exportée ou une capture de chacun : c'est la donnée qui manque le plus |
