# Plan de reprise — critique et feuille de route

Écrit en fin de session d'audit (branche `test`, 0.8.72) pour le modèle qui reprend le projet.
À lire après [CAHIER-DES-CHARGES.md](CAHIER-DES-CHARGES.md) et [AUDIT.md](AUDIT.md).
Ce document dit **quoi changer, dans quel ordre, et comment savoir que c'est mieux**.

Statut des affirmations : « vérifié » = lu dans le code ou mesuré ; « proposition » = mon analyse,
à confirmer par une mesure avant d'y investir. Rien ici n'a été essayé sur téléphone.

## Décision de cadrage : on continue sur cette base, on ne réécrit pas tout

Question posée par Théo le 2026-11-17 : refaire le projet « dans les grandes lignes » avec un gros
modèle, ou continuer sur cette base et l'affiner ? Réponse retenue : **continuer sur cette base**, en
réécrivant en place deux zones précises. Ne pas rouvrir ce débat sans fait nouveau.

Pourquoi pas une réécriture complète :

- **Le plus dur à refaire fonctionne déjà** : moteur de calcul et modèle physique, grilles de péage,
  radars, rendu de carte. Les bancs sur cartes réelles passaient (5/5 avant les dernières retouches du
  planificateur ; à relancer, voir §0).
- **Le code contient des mois de retours terrain** : chaque version 0.8.x a corrigé un cas concret
  (Orthez, Tarbes Est–Tournay, Pau–Valdurenque). Une réécriture les perdrait et Théo les
  redécouvrirait un par un sur la route.
- **Une réécriture ne se vérifie pas ici** : pas de téléphone branché, donc un code neuf n'a aucune
  référence. En gardant la base, l'ancienne version sert de point de comparaison à chaque étape.
- **Le gros modèle ne sera plus disponible** : une réécriture commencée par un modèle puissant et
  finie par un moins puissant est le pire scénario. Affiner module par module avec des mesures est ce
  qu'un modèle comme Opus 5.5 fait bien.

Ce qui est à réécrire, et ce qui ne l'est pas :

| Zone | Taille | Sort |
|---|---|---|
| Orchestration de la recherche d'itinéraires (`local-planner.js`, sélecteurs) | ~2 500 lignes | À réécrire en place, étapes B et C |
| Colle de l'interface (`app.js` + `chrome.js`) | ~3 100 lignes | À démêler progressivement, étape F |
| Moteur, modèle physique, péages, carte, données | tout le reste | À garder tel quel |

Ces deux zones font environ 15 % du code. L'ancienne version reste en secours tant que le banc ne
montre pas mieux.

Si un gros modèle redevient disponible ponctuellement : le dépenser sur **l'étape C** (recherche
systématique temps contre argent). C'est la seule partie qui demande de la conception ; le reste est
du travail méthodique que cette feuille de route encadre.

## 0. Avant toute chose

1. `npm test` (34/34), `node tests/run.cjs --ui` (7/7), et pour le moteur réel (7/7) :
   `python3 tests/corridors-0849/build.py --maps-dir data/maps/benchmark-data` puis
   `node tests/run.cjs --native` (5/5). Les trois passaient au 2026-11-17 sur 0.8.73.
2. Les tests ne dépendent plus du dossier local `evidence/` : entrées dans `tests/fixtures/evidence/`,
   sorties dans `build/test-output/`.
3. Pièges d'outillage : `build/session-0849` disparaît et doit être reconstruit ; les tests se lancent
   depuis la racine ; ne jamais lancer deux passes moteur en parallèle (budgets en temps d'horloge).
4. **Un émulateur Android existe** (`hc34`, Android 14) : c'est le seul moyen de vérifier du Java ici.
   Recette qui a marché (0.8.73) :
   ```bash
   ~/Android/Sdk/emulator/emulator -avd hc34 -no-window -no-audio -gpu swiftshader_indirect -no-snapshot-save &
   A=~/Android/Sdk/platform-tools/adb; $A wait-for-device
   $A install -r -g output/Hypercruise-<version>-dev.apk
   # Trajet sans cartes : écrire files/last-plan.json (format de save() dans app.js) via
   # $A push … /data/local/tmp puis $A shell run-as fr.hypercruise.app.dev cp …
   $A emu geo fix <lon> <lat>          # une position GPS
   $A shell input tap <x> <y>          # appuis ; $A exec-out screencap -p > s.png pour voir
   $A shell input keyevent KEYCODE_SLEEP
   $A shell dumpsys activity services fr.hypercruise.app.dev   # services actifs
   $A shell run-as fr.hypercruise.app.dev cat files/last-trace.json   # ce que l'app a reçu
   $A emu kill
   ```
   Limites : pas d'audio. **Vrais calculs possibles** (0.8.75) : copier les deux cartes du banc
   (`data/maps/benchmark-data/*.rd5`, sans les `.verified`) dans `files/segments` par
   `$A push` puis `run-as … cp` ; l'app les reconnaît par leurs empreintes. Piloter le WebView :
   `$A forward tcp:9333 localabstract:$(… /proc/net/unix | grep -ao 'webview_devtools_remote_[0-9]*')`,
   puis `Runtime.evaluate` en CDP brut (Playwright `connectOverCDP` refuse le WebView) : `calculate()`,
   `routes`, `profile`, `nav` sont accessibles. L'émulateur calcule ≈ 4× plus lentement que le PC.

## 1. La critique de fond

Le code livré a trois défauts de conception. Tout le reste en découle.

### 1.1 Le planificateur cherche à l'aveugle puis étiquette

Vérifié : `HCLocalPlanner.plan` enchaîne une quinzaine de recherches ad hoc (poids globaux, zones
d'exclusion de 150 m, graines de péage, raccordements locaux), chacune bornée en **temps d'horloge**,
puis rejoue, filtre et nomme ce qui a survécu. Conséquences :

- **Non déterministe en théorie** : budgets en temps d'horloge. *Mesuré au banc 0.8.73 sur PC* :
  cartes identiques sur deux passes, 8 trajets sur 8. Le risque reste plausible sur un téléphone chargé,
  mais ce n'est pas le problème prioritaire.
- **Les modes ne partagent rien** : Extremiling relance un `plan()` entier de son côté. *Au banc 0.8.73*,
  Extremiling est moins cher qu'Éco sur les 6 trajets où les deux existent : le bug « Éco plus cher et
  plus lent qu'Extremiling » n'est pas reproduit sur ces cartes. L'architecture reste fragile.
- **Le « vrai milieu » n'apparaît pas d'office** : *au banc*, aucune carte Compromis sur Pau↔Valdurenque
  (il faut ouvrir « Chercher un compromis »), seulement sur Pau → Biarritz.
- **Les trajets courts sont mal servis** : *au banc*, Orthez et Pau urbain n'ont pas de carte Éco (gain
  < 0,25 €) mais affichent deux « Variantes » plus lentes et pas moins chères que Rapide.
- **Lent sur long trajet** : 2 à 48 s sur PC selon le trajet, Extremiling jusqu'à 95 s ; plus lent sur
  téléphone. Mais la référence Rapide est connue en 0,5 à 5 s : l'affichage progressif (étape D) est
  à portée de main.

### 1.2 Le guidage n'a jamais vu une vraie route

Vérifié : tous les tests de navigation utilisent des positions fabriquées. Les seuils (4 fix en 4 s,
rayon 25–50 m, cap à 105°) ont été réglés à l'intuition. L'app **enregistre pourtant des traces**
(`recorder.js`, schéma `hypercruise-drive-1`, export depuis « Traces et exports ») : personne ne s'en
sert pour tester. Et le guidage s'arrête écran éteint (pas de service de premier plan).

### 1.3 L'interface est un empilement

Vérifié : `chrome.js` réécrit à chaud 7 fonctions d'`app.js`, l'état est une dizaine de `let` globaux,
aucun objet n'a de forme documentée (`route`, `candidate`, `profile`). Un modèle qui modifie `render`
sans lire les deux fichiers casse quelque chose. C'est ce qui rend chaque changement risqué.

## 2. Les trois instruments à construire d'abord

Sans eux, toute amélioration est une opinion. Avec eux, un modèle moins puissant peut avancer sans
se tromper, parce que la mesure décide à sa place.

### 2.1 Banc de planification avec tableau de scores — FAIT (0.8.73) : `npm run bench`, résultats dans `docs/bench/`

`tools/bench/plan.cjs` sur le moteur JVM (même base que `tests/native-missing-middle-0871.cjs`).
Trajets fixes : Pau→Biarritz, Pau↔Valdurenque (deux sens), Pau→Brive, Orthez (petite route), un
trajet urbain de 5 km, chacun avec et sans « gros axes », avec et sans péage.

Pour chaque trajet, écrire dans un JSON : par rôle (Rapide, Éco, Compromis, Extremiling) le coût total,
les péages, la durée, les litres ; le nombre de candidats découverts / rejoués / rejetés **avec la cause
du rejet** ; le temps jusqu'à la première carte et le temps total ; les incohérences (Extremiling plus
cher qu'Éco, deux cartes sur le même tracé, coût inconnu affiché).

Règle : **aucun changement du planificateur sans tableau avant/après** sur les mêmes cartes et la même
grille de tarifs. Garder le tableau de la 0.8.72 comme référence.

### 2.2 Rejeu de traces GPS réelles — FAIT (0.8.73) : `npm run replay`, en attente des traces de Théo

`tools/replay/drive.cjs` : charge une trace exportée, rejoue les fix dans `positionForNav` (harnais de
`tests/navigation-0814.cjs`), et compte les recalculs déclenchés, les demi-tours annoncés, les reculs
de progression, les annonces vocales. Demander à Théo d'exporter 5 à 10 trajets réels, dont ceux où
le bug est apparu. Ces traces deviennent le corpus de non-régression : « 0 recalcul sur un trajet suivi
sans erreur » est un critère qu'aucun test actuel ne vérifie.

C'est le seul moyen de valider le guidage depuis cette machine, qui n'a pas de téléphone.

### 2.3 Formes de données typées

Ajouter `// @ts-check` et des `@typedef` JSDoc pour `Route`, `Candidate`, `Profile`, `Strategy`,
`NavSession` dans un `app/assets/types.d.ts` (non embarqué), puis `npx tsc --noEmit --allowJs`.
Aucun changement d'exécution. Le compilateur attrape alors les `routes[-1]`, les `seconds` à `NaN`
et les champs jamais posés (`e.private`, vérifié mort) qu'un modèle ne voit pas à la lecture.

## 3. Feuille de route

Dans l'ordre. Chaque étape est un ou plusieurs petits commits, tests verts, tableau de scores joint.

### Étape A — Guidage en arrière-plan — FAIT (0.8.73), vérifié sur émulateur, pas sur téléphone

Service Android de premier plan de type `location`, propriétaire du `LocationListener` et de l'audio
pendant la navigation ; notification persistante ; permissions `FOREGROUND_SERVICE` et
`FOREGROUND_SERVICE_LOCATION` ; `onPause` ne coupe plus le GPS si un guidage est actif. Ajouter
`uiMode|locale|…` à `configChanges` pour qu'un passage en mode sombre ne détruise pas la WebView.
Critère : build dev, puis essai de Théo — écran verrouillé 2 min, la voix continue et la trace n'a pas de trou.

### Étape B — Un seul ensemble de candidats, quatre vues — première marche FAITE (0.8.75)

Fait : Extremiling lancé après un Comparer reprend les candidats du plan normal (moteur : tracés bruts
gardés 10 min, `localEnd keep` / `localBegin reuse`). Banc : temps Extremiling divisé par 2 à 3,
cartes identiques. Reste : Extremiling lancé seul refait encore une découverte complète.

Sans changer la recherche : faire que `plan()` produise **un** ensemble de candidats rejoués, et que
Rapide, Éco, Compromis et Extremiling soient quatre fonctions de sélection sur cet ensemble.

- Extremiling = minimum de coût sur (tracé × allure), allures {Rapide, Éco, 70 adaptatif}. Le couple
  (tracé d'Éco, allure Éco) est dans l'ensemble, donc **coût(Extremiling) ≤ coût(Éco) par construction**.
  Supprimer l'appel récursif à `plan()` et la branche morte `else if (p.extreme)`.
- Trancher avec Théo la règle produit : Éco doit-il rester sur un tracé différent de Rapide ? (AUDIT §3 n° 5.)
- Critère : sur le banc, zéro ligne « Extremiling pire qu'Éco », zéro doublon de tracé.

### Étape C — Recherche systématique au lieu de recettes (proposition)

Le problème est bi-objectif : temps contre argent. La méthode propre est de faire varier **un seul
paramètre**, la valeur du temps λ en €/h, et de minimiser `argent + λ × temps` :

- λ = ∞ donne Rapide, λ = 0 donne Éco, et une suite géométrique (2, 5, 10, 20, 40 €/h) donne les
  points intermédiaires. Chaque résultat est optimal pour son λ : ce sont de vrais compromis, pas des
  variantes trouvées par exclusion. Le moteur a déjà le levier (`timeWeight`, en litres équivalents par heure).
- Pour que cela marche, **le péage doit être un coût réel dans le moteur**, pas la préférence
  artificielle actuelle (`tollDisutility` en L/km sur les voies marquées payantes, cahier §4.2).
  Dériver hors ligne, depuis `toll-data.js`, un tarif moyen en €/km par section payante et le fournir
  au profil. C'est une approximation (les systèmes fermés tarifent à l'entrée-sortie) qui ne sert
  **qu'à la découverte** : le classement final garde le rejeu exact et la matrice exacte, comme aujourd'hui.
- Les raccordements locaux (`LocalSplice`) restent, mais comme affinage d'un point trouvé, plus comme
  moyen principal.
- Compromis = le coude de la frontière, avec les formules déjà écrites (cahier §5, .71).

Critère : sur Pau↔Valdurenque, retrouver les milieux à 9,10 € et 7,80 € sans les six raccordements,
en moins de jobs ; à défaut, garder l'ancienne méthode en secours et le noter. Ne pas supprimer
l'ancien chemin avant que le banc montre égal ou mieux sur **tous** les trajets.

### Étape D — Résultats progressifs et annulation — affichage de Rapide FAIT (0.8.74) ; annulation FAITE (0.8.75)

- Afficher Rapide dès qu'il est rejoué (quelques secondes), puis Éco, puis Compromis à mesure. Le
  code sait déjà promouvoir un compromis en arrière-plan sans changer la sélection (.71).
- ~~Vrai signal d'annulation~~ FAIT 0.8.75 : `planner.cancel()`, `localCancel`, et `begin` termine le
  `RoutingEngine` de la session précédente (test `native-cancel-0875`).
- Budgets en nombre de nœuds explorés plutôt qu'en millisecondes là où c'est possible (déterminisme).
- Rejeux Éco/Rapide d'un même candidat en parallèle ; mémoriser `distinct()` et les comparaisons de
  géométrie par empreinte au lieu de `JSON.stringify` répétés.

Critère : temps jusqu'à la première carte < 5 s sur le banc ; relancer « Comparer » n'attend plus l'ancien calcul.

### Étape E — Recalcul fondé sur des traces

Une fois 2.2 en place : remplacer le compteur « 4 fix en 4 s » par un score qui intègre l'écart au
tracé dans le temps et l'accord de cap, avec deux fix pour sortir de l'état hors-route ; rejoindre le
corridor restant en premier pour tous les modes (aujourd'hui Compromis seul) ; appliquer « gros axes »
au choix du recalcul. Régler les seuils sur le corpus, jamais à la main.

### Étape F — Défaire l'empilement de l'interface

Une fonction à la fois, suites `--ui` vertes à chaque pas : fondre chaque réécriture de `chrome.js`
dans la fonction d'origine ; regrouper l'état dans un objet `state` unique ; découper `app.js` en
`state`, `plan-view`, `nav-view`, `settings-view`. Ensuite seulement, supprimer le code mort listé
dans AUDIT §4 (vérifier d'abord la chaîne `security/`, qui compte les fichiers).

### Étape G — Crédibilité des chiffres (proposition, forte valeur produit)

Le modèle de consommation est calibré sur une seule valeur saisie (L/100 à 75 km/h). Ajouter un
**journal des pleins** : litres et kilomètres saisis par l'utilisateur, comparés aux estimations des
trajets enregistrés, pour ajuster la consommation de référence et afficher l'écart réel. « Mon bilan »
repose aujourd'hui sur des estimations jamais confrontées au réservoir ; c'est la promesse centrale de l'app.

À vérifier au passage : en démonstration l'écran affichait une limite « 20 » avec « Limite dépassée ».
Si ce 20 vient d'un plafond de simulation (zone de rencontre) et non d'une limite connue, c'est une
violation du cahier (§6, Vitesse).

### Hors feuille de route, à décider par Théo

Clé TomTom en clair dans l'APK ; récupération de la clé de signature historique ; port iOS.

## 4. Règles de travail pour le modèle qui suit

- **Un défaut, un test qui échoue, un correctif, un commit.** Le test d'abord : s'il passe sur l'ancien
  code, il ne teste pas le défaut.
- **Ne pas réécrire le moteur BRouter ni le modèle physique** (`engine-src`, `HC.VERSION`). Les gains
  sont dans la recherche de candidats et la sélection, pas dans la thermodynamique.
- **Séparer** données, recherche, simulation, classement, présentation. Un commit ne touche qu'un étage.
- **Ne jamais ajuster un attendu de test pour le faire passer.** Si un vieux test contredit le cahier
  des charges, le dire et demander.
- Les nombres du banc dépendent des cartes et des tarifs : toujours comparer avant/après sur les mêmes.
- Un inconnu reste inconnu (péage, limitation, trafic). Vérifier chaque nouvel affichage de montant.
- Ne pas lire `signing/`, ne pas lancer `./build.sh release`, ne pas toucher à `main` sans demande.
- En fin de travail, écrire ce qui est **vérifié et comment**, et ce qui ne l'est pas. Théo dirige le
  produit et ne lit pas le code : il a besoin de savoir ce qu'il doit essayer sur son téléphone.
- Commencer chaque session par un état des lieux court et une proposition, puis attendre son accord.

## 5. Ce que « 10 fois mieux » veut dire ici

| Aujourd'hui | Cible | Étape |
|---|---|---|
| Jusqu'à 110 s avant la première carte | Rapide en < 5 s, le reste à mesure | D |
| Cartes parfois incohérentes entre elles | Cohérence garantie par construction | B |
| Le milieu trouvé par chance | Frontière temps/argent explorée systématiquement | C |
| Guidage coupé écran éteint | Service de premier plan | A |
| Recalcul réglé à l'intuition | Réglé et protégé par des trajets réels | 2.2, E |
| Gains jamais confrontés au réservoir | Calibrage par les pleins | G |
| Chaque changement risque une régression | Banc, traces, types, interface démêlée | 2, F |
