# Moteur des modes : exigences de Théo pour la prochaine session

Retour de Théo du 2026-11-19 sur la 0.8.90 (branche `moteur-modes-theorie`). **Ces exigences priment** sur
les règles de rendement de [MOTEUR-MODES.md](MOTEUR-MODES.md) §4.9 et sur ce qu'a fait la 0.8.90
([notes/0.8.90.md](notes/0.8.90.md)). Rien n'a été codé depuis ce retour.

## 1. Toujours proposer les modes : 3 au minimum

- Le résultat normal, ce sont **les 3 modes : Éco, Compromis, Rapide**, même quand ils sont moins
  rentables. Dans la France de 2026, prendre la nationale veut dire ronds-points et villages : un Éco par
  la nationale coûte forcément du temps. C'est l'intérêt même de l'application ; si Éco disparaît,
  Hypercruise n'a plus aucun intérêt.
- Les règles en €/h ne doivent **pas supprimer un mode**. Méthode voulue : proposer d'abord les 3
  modes, regarder les valeurs (rendement, euros, minutes), et seulement ensuite décider si on s'en
  contente.
- S'il n'existe pas 3 tracés : **2 au strict minimum**.
- S'il n'existe qu'une route : proposer **le même tracé** une fois en Éco et une fois en Rapide, l'Éco
  roulant un peu moins vite. Cette exigence remplace la règle du cahier « aucun doublon uniquement pour
  une vitesse différente ».
- **Trois modes ne veulent pas dire trois tracés différents** (précision du 2026-11-19). Quand deux modes
  suivent la même route avec des allures différentes, l'utilisateur doit le voir clairement : par
  exemple « même route que Rapide, à 110 au lieu de 130 », avec ce que l'allure fait gagner en euros et
  perdre en minutes. Jamais deux cartes qui ont l'air de deux routes différentes alors que c'est la même.
- « 1 Rapide + 2 Variantes » est **inutile** pour l'utilisateur. Des variantes sans intérêt ne
  remplacent jamais un mode.
- L'ancien système (0.8.89 et avant) avait cherché à contourner ce problème : le relire comme
  référence avant de changer la sélection (Éco = le moins cher parmi les tracés distincts, recherche
  de compromis de la 0.8.71).

## 2. Cas signalés par Théo

- **Pau → Valdurenque avec autoroute** : selon Théo, avec les critères 0.8.90 il n'y a plus de mode Éco,
  seulement Rapide et Variante.
  À vérifier : au banc PC 0.8.90 (`docs/bench/xray-0.8.90.json`), ce trajet affichait Rapide 46,14 € ·
  3 h 04, Éco 23,02 € · 4 h 28 et une Variante, sans Compromis. Si le téléphone montre autre chose,
  chercher pourquoi (budgets de calcul plus courts, découverte différente).
- **Pau → Valdurenque sans péage** : Rapide + 2 Variantes, ce qui est inutile. Il faut aussi un Éco (et un
  Compromis quand l'autoroute gratuite le permet) sans péage. Ce trajet n'est pas dans le corpus de
  `tools/xray/corpus.cjs` : l'ajouter.

## 3. Le Compromis, c'est esquiver les péages

C'est la direction artistique et la philosophie d'Hypercruise, pas une optimisation d'ingénieur. Le
comportement du Compromis dépend du réglage des péages (précision du 2026-11-19) :

- **Péages autorisés** : chercher intelligemment les moyens d'esquiver les péages (sections d'autoroute
  gratuites, sortie juste avant une barrière puis retour sur l'autoroute après, alternance avec la
  nationale), **sans les éviter systématiquement** quand le détour est disproportionné. Le rendement
  (€ économisés par heure perdue, MOTEUR-MODES §4.9) peut servir ici à décider **quels contournements
  entrent dans le Compromis**, jamais à supprimer le mode.
- **Péages désactivés** : interdiction stricte d'emprunter une section payante. Le Compromis doit quand
  même exploiter les **autoroutes et voies rapides gratuites**, et chercher le meilleur équilibre entre
  le temps et l'argent dans ce cadre. Il reste un Compromis distinct d'Éco et de Rapide quand le réseau le
  permet, sinon les règles du §1 s'appliquent (2 modes au minimum, même tracé à deux allures).

Ces précisions ne remettent pas en cause l'obligation de proposer Éco, Compromis et Rapide (§1), dans les
limites du cahier des charges (un coût inconnu reste inconnu, aucun trajet illégal).

Faits vérifiés sur le terrain par Théo, sur Pau → Valdurenque :

- l'**A64 est gratuite entre Tarbes-Est et Capvern, dans les deux sens** ;
- l'**A64 est gratuite entre Saint-Martory et Muret** ;
- **à Muret, il faut sortir de l'autoroute pour esquiver le péage**.

Le moteur doit trouver ces combinaisons de lui-même. Piste : le graphe des échangeurs (MOTEUR-MODES §4.6).
Vérifier aussi que `toll-data.js` et `toll-rules.js` décrivent bien ces sections gratuites et la barrière
de Muret ; le cahier ne mentionne que la gratuité Tarbes-Est → Tournay. Critère de réussite : ces sorties
et sections apparaissent dans un Compromis de Pau → Valdurenque, dans les deux sens.

## 4. Temps de calcul

Sur téléphone, les calculs sont « affreusement longs, inutilisables ». À optimiser **une fois le modèle
d'itinéraire trouvé**, pas avant.

## 5. Ordre proposé pour la prochaine session

1. Garantir les modes (§1) : 3 au minimum, 2 sinon, même tracé à deux allures s'il n'y en a qu'un. Les
   €/h restent affichés pour juger, sans rien éliminer.
2. Ajouter au corpus Pau → Valdurenque sans péage, dans les deux sens, puis mesurer avant / après.
3. Compromis par sections gratuites et sorties avant barrière (§3), vérifié sur Pau → Valdurenque.
4. Seulement ensuite, le temps de calcul sur téléphone (§4).
