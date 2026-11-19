# Prochaine session — quoi faire, dans l'ordre

> **À faire bientôt (décision de Théo, 2026-11-18) : refonte de l'interface hors carte, directement en
> l'implémentant dans l'app.** Les maquettes HTML ont atteint leur limite : Théo juge les couleurs encore
> incohérentes et les icônes laides, et préfère juger sur l'app réelle. Ne pas refaire de maquettes ;
> implémenter et itérer sur l'APK. Voir la section « Refonte de l'interface » plus bas. La partie carte
> (0.8.77) est validée et intégrée : ne pas y toucher.

> **Moteur des modes (branche `moteur-modes-theorie`, 0.8.90, nuit du 2026-11-19).** Théorie et règles de
> Théo : [MOTEUR-MODES.md](MOTEUR-MODES.md). Ce qui a été fait cette nuit et mesuré :
> [notes/0.8.90.md](notes/0.8.90.md). Suite dans l'ordre : (1) que Théo essaie l'APK dev sur 3 trajets connus
> et exporte une trace d'un cas de sens interdit ou de mini-rue ; (2) durées réalistes (étape 2 bis,
> calibrage sur ses traces) ; (3) allure par rendement et familles avec / sans péage affichées ;
> (4) graphe des échangeurs pour le Compromis ; (5) vraies variantes ; (6) Gourette → Pau (AUDIT n° 19).
> Toujours mesurer avec `node tools/xray/xray.cjs` avant / après.

Pour le modèle qui reprend. Contexte et raisons : [PLAN.md](PLAN.md). Défauts connus et ce qui est
vérifié : [AUDIT.md](AUDIT.md). Mesures de référence : [bench/0.8.75.md](bench/0.8.75.md).

## Où en est le projet (fin de session du 2026-11-17, version 0.8.75)

Fait et vérifié dans les sessions précédentes :

- [x] Tests : unitaires 34/34, navigateur 7/7, moteur réel 7/7 ; autonomes (sans `evidence/`).
- [x] Banc de planification `npm run bench` ; rejeu de traces `npm run replay`.
- [x] Guidage écran éteint (service Android), vérifié sur émulateur Android 14.
- [x] Variantes dominées masquées ; carte Rapide affichée dès qu'elle est connue.
- [x] Calcul annulable (0.8.75) : nouveau calcul servi en 0,17 s ; départ sur Rapide arrête la
      recherche en 2,5 s sur émulateur (0.8.74 : 77 s).
- [x] Extremiling reprend les candidats du Comparer (0.8.75) : 93,5 → 47 s sur Pau→Valdurenque,
      cartes identiques au banc.
- [x] L'émulateur sait faire de vrais calculs (cartes du banc copiées, WebView pilotée) : recette dans
      PLAN.md §0.

Toujours en attente de Théo (ne pas bloquer dessus, mais demander au début) :

- [ ] Essai de l'APK sur téléphone : écran verrouillé 2 min (voix, notification), changement d'app,
      Comparer puis Extremiling (temps ressenti), départ sur Rapide pendant le calcul.
- [ ] Traces GPS réelles exportées (« Traces et exports »), à déposer dans `tests/fixtures/traces/`.
- [ ] Décision : Éco doit-il rester sur un tracé différent de Rapide ? (bloque l'étape B complète)
- [ ] Décision : clé TomTom en clair dans l'APK.

## Objectif de cette session

Rendre Extremiling **borné** et la carte **lisible** : ses recherches propres tournent jusqu'à leur
plafond même quand elles ne peuvent plus rien gagner (AUDIT §3 n° 18), et les bulles radar se
chevauchent entre elles (n° 16). Puis le typage, s'il reste du temps.

Règle de session : commencer par dire à Théo en 5 lignes ce que tu vas faire et attendre son accord
(s'il dit « continue sans moi », avancer). Un bloc = un ou plusieurs commits sur `test`, `npm test`
vert avant chaque commit, banc avant/après pour tout changement du planificateur.

## Bloc 1 — État de départ (15 min)

- [ ] `git checkout test && git status` propre ; `make setup` ; `npm test` (34/34).
- [ ] `python3 tests/corridors-0849/build.py --maps-dir "$PWD/data/maps/benchmark-data"` puis
      `node tests/run.cjs --native` (7/7), puis `node tests/run.cjs --ui` (7/7). Une passe à la fois.

## Bloc 2 — Borner les recherches propres d'Extremiling (2 h)

- [ ] Lire la branche `if (extremeRequested)` de `local-planner.js` : `extremeSearch`, `extremeFree`,
      `extremeHybrid0/1`, puis les rejeux `replayExtreme`. Mesurer au banc (fichier JSON, champ des jobs)
      combien chacune apporte la carte retenue sur les 8 trajets.
- [ ] Hypothèse à vérifier, pas à supposer : une recherche dont le meilleur résultat possible ne peut
      pas battre la meilleure option connue (borne : carburant au plancher sur la distance à vol
      d'oiseau) peut être sautée. Ne rien couper que le banc ne justifie.
- [ ] Critère : coût Extremiling identique sur les 8 trajets, temps réduit sur les longs trajets.

## Bloc 3 — Bulles radar qui ne se chevauchent plus (1 h)

- [ ] `danger-map.js` : le placement teste les panneaux (0.8.74) mais pas les autres bulles ni les
      marqueurs A/B. Ajouter les rectangles des bulles déjà placées et des marqueurs aux obstacles.
- [ ] Vérifier dans l'aperçu (`npm run preview`, trajet Pau → Bayonne) par balayage, comme en 0.8.74 :
      compter les chevauchements avant/après. Puis capture sur émulateur.

## Bloc 4 — S'il reste du temps

- [ ] Typage (instrument 2.3 du plan) : `// @ts-check` et `@typedef` sur `nav-motion.js`,
      `reroute.js`, `reroute-policy.js`, `route-selector.js` ; `npx tsc --noEmit --allowJs --checkJs`.
- [ ] Si des traces de Théo sont arrivées : `npm run replay -- tests/fixtures/traces/*.json`, consigner
      les recalculs par trajet dans AUDIT.md. Ne pas changer les seuils de recalcul sans ces mesures.

## Compte rendu de fin de session

Court, sans jargon : fait, **vérifié et comment**, non vérifié, à essayer sur le téléphone, et le
tableau du banc avant/après. Mettre à jour AUDIT.md et PLAN.md, puis remplacer ce fichier par le plan
de la session suivante, en gardant le format à cases à cocher.


## Refonte de l'interface (hors carte) — à faire bientôt

État : carte validée et intégrée (0.8.77, `hc-params.js`). Interface hors carte : explorée dans le labo
(`lab/maquettes/hc-2027/`, voir `DECISIONS.md` et les captures `design/captures/hc-2027-*`), **non validée**.
Retours de Théo à corriger dans l'app, pas dans une maquette :

- **Couleurs incohérentes** : la grammaire voulue est violet = marque/action, turquoise = Éco et argent
  gagné, ambre = Compromis, bleu = Rapide. Dans les maquettes elle se brouille (violet, turquoise vif,
  turquoise foncé, menthe de la mascotte, couleurs routières de la carte qui reprennent violet/bleu/
  turquoise). À trancher dès le début : **une palette réduite et testée sur la vraie carte**, au plus deux
  nuances par rôle (aplat / texte), contrastes mesurés au soleil (≥ 4,5:1 sur le texte).
- **Icônes jugées laides** : les essais (caractères, jeu dessiné à la main, Phosphor duotone puis
  regular) n'ont pas convaincu. Repartir d'un jeu professionnel unique et sobre, essayé sur l'app réelle
  (pistes : Phosphor regular/bold, Lucide, Material Symbols Rounded — licences libres, embarquées hors
  ligne via `tools/icons/build-phosphor.cjs` ou équivalent). Une seule graisse partout, sauf flèches de
  manœuvre en gras.
- **Modernité / minimalisme** : ce que Théo a aimé — bandeau de guidage profond, bloc violet des économies,
  montants en très gros, listes à filets, réglages avec carte véhicule, nuit violette, mascotte gardée.
  Ce qu'il n'a pas aimé : trop de pastilles colorées, emojis, dégradés sur les chiffres, maquettes « pas
  assez minimalistes ».

Méthode (Théo veut des décisions argumentées, pas des menus d'options — voir la mémoire du projet) :

1. Créer `app/assets/ui.css` (jetons + composants) et un jeu d'icônes embarqué ; brancher l'écran le plus
   important d'abord : **guidage**, puis **choix d'itinéraire**, accueil, menus/réglages, bilan.
2. À chaque écran : captures avant/après jour et nuit (`npm run screens`), `npm test` et
   `npm run test:ui`, APK dev à essayer sur le téléphone. Les retours de Théo se font sur l'APK.
3. Gérer tous les états réels : calcul long, erreur, vide, coûts inconnus (« à confirmer », jamais 0),
   noms longs, 1 à 3 itinéraires, petit et grand écran.
4. `chrome.js` réécrit des fonctions d'`app.js` : lire les deux avant de modifier (CLAUDE.md).
5. Ne pas ajouter les **fonctions nouvelles** vues dans les maquettes (économie en direct pendant le
   guidage, gains sur Maison/Travail, série, répartition des choix) sans accord de Théo : ce sont du
   calcul et des données nouvelles, pas de la D.A.

### Avancement

- [x] **0.8.78 — palette et icônes, guidage.** Palette réduite dans `hc-params.js` (variante
      `hc-2027-genereux-tirets`, partie `ui`) et replis `:root` de `theme.css` ; icônes Phosphor regular
      (MIT) embarquées dans `icons-ui.js` (`tools/icons/build-app-icons.cjs`, mêmes noms que `HCI`) ;
      guidage repris dans `theme.css` (bandeau violet nuit, flèche sur aplat turquoise, bas sobre, nuit
      violette qui neutralise les anciennes surfaces bleu-gris de `design.css`). Vérifié : `npm test`,
      `npm run test:ui` 7/7, captures jour/nuit. **Pas encore vu sur téléphone.**
- [x] **0.8.79 — toute l'interface hors carte, d'après la maquette.** Nouvelle couche `app/assets/ui.css`
      (chargée en dernier, uniquement des jetons `--hc-*` : un composant sert au jour et à la nuit).
      Accueil (barre « Où va-t-on ? » + anneau d'objectif, bloc violet des économies, liste Maison /
      Travail / Récents), menu en feuille du bas avec bloc bilan, bilan (bloc violet, barre d'objectif,
      tuiles neutres), réglages en page (carte véhicule, interrupteurs, thème Auto/Jour/Nuit), options de
      guidage (tuiles Voix/Recalculer/Radars, « Terminer le trajet », textes repliés), feuille de route
      (flèches, étape en cours en turquoise), choix d'itinéraire (liste à filets, couleur de rôle, gains
      en turquoise), pages plein écran avec retour à gauche. Nuit : les couleurs en dur de `design.css`
      sont passées sur les jetons (`tools/screens/night-tokens.cjs`).
      Vérifié : `npm test` 35/35, `npm run test:ui` 7/7, visite complète `npm run tour` (60 captures
      jour/nuit). **Pas encore vu sur téléphone.**
- [x] **0.8.80 — refonte 2 du layout (retour de Théo : « même racine, refais tout »).** Couleurs de rôle :
      Éco vert, Compromis jaune, Rapide rouge (pousse vers l'Éco), contrastes texte ≥ 4,9:1.
      Accueil : recherche dans la feuille du bas (zone du pouce), raccourcis en tuiles (Maison, Travail,
      3 dernières destinations, Historique), pastille économies + anneau en haut, commandes de carte
      groupées. Choix : comparaison en colonnes dans le panneau replié (≤ 200 px), tracés de comparaison
      aux couleurs de rôle (le tracé de guidage reste celui validé). Guidage : barre basse sur une ligne
      (Arrêter | arrivée + mode + reste → feuille de route | Options), puce de mode colorée. Recherche :
      bloc départ/arrivée relié, inversion à droite. Micro-effets : appui, entrées, feuilles et pages.
      Vérifié : 35/35, navigateur 7/7, visite jour/nuit. **Pas vu sur téléphone.**
- [ ] Retours de Théo sur l'APK 0.8.80 ; ensuite même traitement pour menu, bilan, réglages, pages.
- [ ] À trancher avec Théo : les routes vertes du fond de carte (classe de route) se confondent avec
      le vert Éco ; c'est la carte validée en 0.8.77, donc pas touchée.
- [ ] Non repris (demande de Théo nécessaire, calcul nouveau) : économie en direct pendant le guidage,
      gains sur Maison/Travail, série Éco, répartition des choix. Tracés de la carte aux couleurs de rôle :
      touche la carte validée en 0.8.77, à décider avec Théo.
- [ ] Repéré en passant : « true/10 cartes installées » dans Données routières (état mal formaté).

### 0.8.81 — maquettes validées intégrées dans l'app (2026-11-19)

Maquettes précises au labo (`lab/maquettes/{accueil,recherche,choix,guidage,compte}`, décisions dans
chaque `DECISIONS.md`), puis intégrées :
- [x] **Accueil** (validé) : copilote, salutation avec l'économie du mois, anneau d'objectif, recherche en
      vedette, Maison/Travail en couleur et épinglés sur la carte, récents avec leur gain, trois hauteurs
      (réduit ≈ 78 % de carte, repos, déplié avec le mois en barres).
- [x] **Recherche** (validée) : page plein écran, raccourcis de couleur, récents avec gain, lieu connu en
      tête, options en pastilles, rappel du copilote, un gros bouton Comparer.
- [x] **Choix** (« mieux, perfectible ») : phrase du copilote, colonnes à trois lignes, ligne de détail,
      « Démarrer en … » ; panneau replié ≤ 46 % de l'écran (test ajusté).
- [x] **Guidage** (itération 3) + décisions de Théo : argent gagné en direct (gain estimé × part du
      chemin parcouru, rien si inconnu) ; route à la couleur du mode (rendu vérifié jour/nuit) ; vitesse +
      conseil Éco ; « lève le pied » ; barre d'approche ; bandeau à la couleur du mode à ≤ 80 m ;
      « Terminer » dans les options (plus sous le pouce) et en grand à l'arrivée ; carte d'arrivée.
- [x] **Menu, bilan** : copilote en avatar, « Mon véhicule » ; bilan km/trajets du mois, semaines, derniers
      trajets. Réglages : structure 0.8.79 conservée (déjà proche de la maquette).
- Vérifié : `npm test` 35/35, `npm run test:ui` 7/7, `npm run tour` (70 captures jour/nuit).
  **Pas vu sur téléphone.** Tests modifiés : arrêt du guidage via les options ; recherche plein écran
  (en-tête masqué) ; hauteur du panneau de choix replié (≤ 46 % au lieu de 201 px).
- [ ] Retours de Théo sur l'APK 0.8.81.
- [ ] Reste : choix entre plusieurs compromis et 4ᵉ itinéraire dans les colonnes ; « carburant en moins »
      du bilan (litres non enregistrés par trajet) ; voies conseillées (données de voies) ; bande claire
      sur la carte Travail de nuit.

### 0.8.82 — compromis et animations (retour de Théo : « masterclass », mais compromis moche, interface à animer)

- [x] **Compromis** : entrée « Trouver un compromis » (ligne jaune) ; options en cartes avec une jauge
      « part des péages du Rapide » (Éco à gauche, Rapide à droite) ; « Conseillé » en pastille jaune ;
      « Chercher d'autres compromis » en lien violet, icône qui tourne et carte fantôme pendant la recherche ;
      colonne Compromis choisie → « autres choix » ouvre la liste. Capture `design/captures/app-0882-compromis.png`.
- [x] **Animations** : fermeture des feuilles (redescendent) et des pages (repartent à droite) avant
      `close()` ; ouverture avec léger rebond, contenu en cascade ; accueil : changement de hauteur animé
      (FLIP) et blocs qui apparaissent ; pliage/dépliage du choix réanimé (le correctif « sans animation
      quand le contenu change » l'avait coupé) ; colonnes en cascade ; bandeau de guidage qui descend ;
      carte d'arrivée qui monte, gain qui « pop ». Tout ≤ 0,3 s, coupé si le système réduit les animations.
- [x] Le panneau de choix ne saute plus à la fin du calcul : la phrase du copilote est là dès le début
      (« Je compare les routes… »). C'était aussi la cause d'un test instable (poignée qui bouge).
- Vérifié : 35/35, navigateur 7/7 (deux passes), visite 72 captures. **Pas vu sur téléphone** (fluidité
  des animations à juger sur l'appareil).

### 0.8.83 — couleur de la route en guidage : analyse et décision (2026-11-19)

Question de Théo : route à la couleur du mode, ou une seule couleur ? Comparé sur captures (jour, nuit,
ville, campagne ; `design/captures/guidage-couleurs-analyse.png`) :
- en ville (rues grises) les quatre couleurs se lisent ;
- **en campagne, le jaune (Compromis) se fond dans les routes tertiaires jaunes du fond, le vert (Éco)
  dans les secondaires vertes** ; le rouge (Rapide) ressort mais c'est la couleur des bouchons dessinés
  sur la route et des alertes ;
- seul le bleu validé (0.8.77) reste distinct partout, et va avec la flèche du véhicule.

Décision : **tout ce qui guide est bleu** (route, flèche du virage, barre d'approche, bandeau à
l'approche) ; **la couleur du mode est dans la barre du bas** (liseré, teinte, puce avec son icône,
argent gagné). La décision « route à la couleur du mode si ça rend bien » de Théo : ça ne rend pas bien
hors ville, donc non retenu.

### 0.8.84 – 0.8.85 — retours de Théo sur téléphone (2026-11-19)

- [x] Plein écran bord à bord (S24 Ultra) : barres système transparentes, marges passées à la page
      (`Native.safeArea()` / `onSafeArea`, variables `--safe-*`) ; seul le clavier réduit la WebView.
- [x] Zoom de page désactivé (viewport + `setSupportZoom(false)`), la carte garde son pincement.
- [x] Transition recherche : directement la page (plus d'étape intermédiaire), la barre s'agrandit en page,
      la page se replie dans le panneau départ/arrivée.
- [x] Compromis avant variantes : recherche de compromis lancée seule après un calcul quand une variante
      occupe la 3ᵉ place ; le compromis (conseillé, sinon le moins cher) la remplace.
- [x] Radars : pastilles discrètes posées sur le tracé (icône radar au trait, pas de vitesse) ; pastille
      FIXE au début de la zone, repère « fin de zone » fixe à la fin (plus rien qui suit la flèche) ; radars
      proches regroupés avec un chiffre, séparés au zoom. Test ajusté (badge au début de la zone).
- [x] Maison / Travail : appui long → modifier (remplacer, chercher un autre lieu, supprimer) ; Réglages ›
      Mes lieux.
- [x] Accueil déplié : le dernier bloc (mois) entier au-dessus de la barre de gestes.
- [x] Barre de guidage : km masqués quand l'argent gagné est affiché (plus de texte coupé).
- [x] Flèches sur le tracé : seulement le prochain virage quand il est à l'écran (plus de flèche qui suit
      le conducteur), ruban plus épais (corps 11 px, pointe 16 × 24), contour et ombre. Tests ajustés.
- [ ] À faire ensuite : à-coups d'inclinaison au zoom manuel ; fluidité dans les grands virages ; bouton
      Itinéraires en guidage ; chargement progressif (3 colonnes, texte qui défile) ; passe de bugs.

### 0.8.86 – 0.8.89 — fluidité, itinéraires en route, chargement progressif, passe de bugs (2026-11-19)

- [x] Zoom manuel : inclinaison en une courbe continue (plus de paliers → plus d'accrocs). 32 % à 5 km.
- [x] Grands virages : la caméra vise ≈ 1,8 s de route devant, lissage 320 ms, ≤ 70°/s. Mesure sur 2 km
      de démo (60 i/s) : rotation max 311 → 70°/s, secousses p95 3,78 → 0,77, max 29 → 2,1.
- [x] Itinéraires en guidage (options › Itinéraires) : Éco / Compromis / Rapide, chiffres du départ ;
      bascule immédiate si encore sur le tracé, sinon recalcul depuis la position dans le mode choisi
      (`session.forceFast`, raison `mode_changed` dans la trace). **Recalcul non essayé sur route.**
- [x] Chargement progressif : places Éco et Compromis visibles dès que le Rapide arrive, texte qui défile
      verticalement (compteur qui roule) jusqu'au résultat.
- [x] Passe de bugs : `node tools/screens/scenarios.cjs` (30 cas × jour/nuit, format S24, marges simulées).
      Corrigé : message « Recalcule l'itinéraire… » qui apparaissait après chaque calcul (recherche de
      compromis automatique désormais silencieuse) ; libellés du changement de mode. Aucune erreur JS.
      À surveiller sur téléphone : repli du panneau de choix pendant que la recherche de compromis tourne
      (animation qui peut démarrer en retard si le téléphone est chargé).
