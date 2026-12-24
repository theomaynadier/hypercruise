# Audit Hypercruise 0.8.71 et refonte 0.8.72–0.8.75 (branche `test`)

Audit mené sur la base 0.8.71 importée, lu contre le [cahier des charges](CAHIER-DES-CHARGES.md).
Chaque point a été vérifié dans le code. **Corrigé** = modifié sur cette branche et couvert par les
suites `npm test`. Rien de ce document n'a été validé sur téléphone.

## 1. Constat d'ensemble

| Sujet | État trouvé en 0.8.71 | État sur la branche `test` |
|---|---|---|
| Lisibilité | Sources écrites comme du code minifié : `app.js` 66 Ko sur 249 lignes, `MainActivity.java` sur 86 lignes | Formaté (Prettier) : 17 800 lignes JS/CSS/HTML, 3 400 lignes Java. Équivalence prouvée (sortie Terser identique, bytecode identique) |
| Racine du dépôt | ~230 logs et 30 README de version en vrac | Rangés dans `docs/historique/` et `evidence/logs-racine/` |
| Build | Un seul mode, qui exige la clé de production ; `make build` « de dev » ne pouvait pas marcher | `./build.sh dev` (paquet `.dev`, clé jetable, installable à côté de l'app) et `./build.sh release` |
| Sources écrasées par le build | `BuildIntegrity.java` (700 lignes de hachages) régénéré dans `app/src` à chaque build | Généré dans `build/generated/` ; `app/src` garde une version de dev de 25 lignes |
| Version | 15 emplacements à la main, dont 9 périmés (0.8.25, 0.8.29, 0.8.38, 0.8.57…) | `node tools/set-version.cjs <version> <code>` + contrôle `--check` au build |
| Tests | `make test` lançait 9 tests de la 0.8.25, dont 7 en échec ; 105 fichiers de test sans liste de ceux qui valent | `npm test` : 33 suites valides listées dans `tests/suites.json` ; `--ui` et `--native` séparés |
| CI GitHub | Publiait `Hypercruise-0.8.25.apk`, qui n'existe plus : toujours en échec | Alignée sur `build.sh release` et `tests/run.cjs` (non exécutée ici) |
| Aperçu sans téléphone | Aucun | `npm run preview` : interface complète dans un navigateur, pont natif simulé |

## 2. Défauts corrigés

### Demi-tour absurde au recalcul (bug terrain n° 1)

Quatre causes s'enchaînaient :

1. **Cap perdu à l'arrêt.** Le cap de déplacement expirait après 15 s. Après un feu ou un bouchon, le
   recalcul partait sans direction : le moteur accrochait la chaussée la plus proche, parfois celle d'en
   face. *Corrigé* : le cap est conservé tant que la voiture n'a pas bougé (20 m, 3 min au plus).
2. **Saut de chaussée pris pour un virage.** Un fix décalé de 20–30 m devenait le cap, puis était envoyé
   au moteur. *Corrigé* : un déplacement qui contredit un cap GPS précis (> 45°) ou la vitesse mesurée
   est ignoré.
3. **Positions Wi-Fi/antennes mêlées au GPS.** `MainActivity` écoutait les deux fournisseurs sans les
   distinguer. *Corrigé* : le réseau est ignoré tant que le GPS a répondu dans les 10 s ; les positions
   de plus de 10 s sont écartées.
4. **Exclusions de découverte rejouées.** Pour Éco et Rapide, les zones d'exclusion (`nogo`) posées pour
   *découvrir* le trajet initial étaient renvoyées au moteur à chaque recalcul. La 0.8.67 ne l'avait
   corrigé que pour Compromis. *Corrigé* pour tous les modes.

Aussi : quand la voiture a déjà dépassé le départ du nouveau tracé, la tentative suivante part après
1,5 s au lieu de 10 s. Test : `tests/reroute-heading.cjs` (17 contrôles, en échec sur l'ancien code).

### Règles produit violées dans l'interface

- **Péage inconnu affiché 0,00 €** dans le tiroir Compromis → « à confirmer ».
- **Variante grise vendue comme gain** (« gain total estimé », et créditée dans Mon bilan) →
  « écart estimé · variante », non créditée.
- **« Équilibré » par défaut** sur un compromis sans milieu qualifié → « Compromis ».
- **Avertissements masqués** : `chrome.js` remplaçait « Données incomplètes · classement suspendu » ou
  l'erreur du dernier calcul par « Gains estimés · carburant + péages » → le résumé garde les alertes.
- **Doublon Extremiling** : le tracé de Rapide roulé à 70 km/h pouvait devenir l'itinéraire Extremiling
  alors qu'Éco passe ailleurs → écarté.

### Guidage écran éteint (0.8.73)

Le guidage s'arrêtait dès que l'écran s'éteignait ou qu'une autre app passait devant : `onPause`
coupait le GPS et la voix. *Corrigé* : service Android de premier plan (`NavigationService`, type
localisation, notification « guidage en cours ») démarré au début d'un guidage réel et arrêté à la
fin ; `configChanges` élargi pour qu'un changement de thème système ne détruise plus la WebView.
**Vérifié sur émulateur Android 14** (voir §5), pas sur téléphone.

### Écran de choix d'itinéraire (0.8.74)

- **Variantes inutiles** : les cartes « Variante » plus lentes et pas moins chères que Rapide ne sont
  plus montrées (banc : Orthez et Pau urbain, 2 anomalies → 0, autres trajets identiques).
- **Attente** : la carte Rapide s'affiche dès qu'elle est connue (0,5 à 5 s au banc), avec « C'est
  parti » actif, pendant la recherche des itinéraires économes.
- **Bulles radar sous le menu** : le placement teste maintenant toute la bulle (balayage dans l'aperçu :
  8 bulles sous le menu par position avant, 0 après).

### Calcul annulable et Extremiling plus rapide (0.8.75)

- **Calcul annulable** : ouvrir une session arrête le moteur BRouter de l'ancienne ; l'ouverture et
  l'annulation ne passent plus par le fil unique des calculs. Côté JS, `planner.cancel()` est appelé au
  départ en guidage pendant le calcul et au changement de lieux ; un plan annulé finit en « Calcul
  annulé », jamais affiché. Test natif `native-cancel-0875` : nouveau calcul servi en 0,17 s (pont
  d'avant : 4,9 s, et l'ancien job n'était même pas arrêté). Émulateur : partir en guidage sur Rapide
  arrête la recherche des économes en 2,5 s (0.8.74 : elle continuait 77 s).
- **Extremiling sans seconde découverte** : il reprend les candidats du dernier plan normal (même
  départ, arrivée, règles et véhicule, moins de 10 min ; le moteur garde leurs tracés bruts) et ne lance
  que ses propres rejeux et recherches. Banc : cartes identiques sur 8 trajets, Extremiling 93,5 → 47 s
  (Pau→Valdurenque), 30 → 12 s (Pau-Biarritz), 3,8 → 1,1 s (Pau urbain). Sans plan normal en mémoire,
  découverte complète comme avant (test `native-extremiling-reuse-0875`).

### États bloqués et robustesse

- « Comparer » restait bloqué sur « Attends la position GPS » après un refus de permission.
- Un plan enregistré illisible laissait les champs vides avec des lieux par défaut invisibles.
- Une seule recherche facultative en échec (délai, mémoire) faisait perdre tous les trajets déjà trouvés.
- Valider les Réglages pendant le guidage (même pour le nom du véhicule) arrêtait le trajet ; le geste
  Retour aussi, sans confirmation.
- Une destination dont le calcul avait échoué entrait dans l'historique.
- Les erreurs d'export ou de sauvegarde s'affichaient comme des erreurs GPS.
- Un écart d'exactement 0,25 € pouvait être refusé par arrondi flottant.

### Moteur des modes (0.8.90, nuit du 2026-11-19, mesuré sur 46 trajets)

- **Destination en zone piétonne** : le centre de Montpellier tombe sur un « îlot » sans accès voiture ;
  la parade cherchait un accès à 80-120 m avec 4 s de calcul, trop peu pour 480 km : **calcul en
  échec complet**. Accès cherché jusqu'à 500 m, budget normal du Rapide. Pau → Montpellier calcule.
- **Relance du Rapide** : le message « killed by thread-priority-watchdog » n'était pas reconnu
  comme un dépassement de délai ; budget du Rapide croissant avec la distance (6,5 à 20 s).
- **Profils `.brf` jamais mis à jour sur le téléphone** (ancien n° 10) : comparés au contenu de l'APK à
  chaque démarrage du moteur, remplacés s'ils diffèrent.
- **Petites routes et villages** : pénalités de recherche 5 fois plus fortes (résidentielle ≈ 0,30 €/km,
  service ≈ 1 €/km), traversées d'agglomération pénalisées ; demi-tours, boucles et contournements
  locaux dominés écartés des rôles (`route-quality.js`).
- **Règles de rendement de Théo** (`mode-objectives.js`) : Éco choisi à 10 €/h et montré dès 5 €/h ;
  Compromis à 20 €/h au plus (ou mieux que le Rapide) ; Extremiling refusé sous 5 €/h au-delà d'Éco.

## 3. Défauts confirmés, non corrigés (par priorité)

| # | Défaut | Pourquoi pas maintenant |
|---|---|---|
| 2 | **Clé TomTom en clair dans l'APK** (`TrafficTomTom.java`), active par défaut | Décision à prendre : serveur relais, ou clé restreinte ; la retirer coupe le trafic |
| 4 | Éco et Extremiling partagent maintenant les candidats **quand Extremiling suit un Comparer** (0.8.75) ; lancé seul, Extremiling refait sa propre découverte | Étape B du plan : un seul ensemble de candidats pour tous les rôles |
| 5 | Éco doit emprunter un tracé différent de Rapide, Extremiling non : Extremiling peut battre Éco « par construction » | Règle produit à trancher avant de coder |
| 6 | Recalcul hors route trop sensible : **mesuré** avec `npm run replay -- --synthetic` (`JUMP_METERS=30 JUMP_SECONDS=6`) : 6 s de positions sur la chaussée voisine déclenchent un recalcul. Le cap envoyé est juste (pas de demi-tour), mais le recalcul est inutile | À régler avec des traces GPS réelles, pas à l'aveugle |
| 7 | « Forcer les gros axes » n'est pas appliqué au choix final lors d'un recalcul | Dépend du profil natif ; à vérifier sur banc |
| 8 | Trafic : une section sans observation compte comme fluide dans les comparaisons de durée | Demande une notion de couverture dans `traffic-engine.js` |
| 9 | Annonces vocales : une annonce coupe la précédente, pas de file | Java + JS, à écouter sur téléphone |
| 11 | Performance en guidage : mesures de mise en page à chaque image, `currentRoadAt` et `roadMatch` à chaque fix, trace GPS entière re-sérialisée toutes les 15 s | À mesurer sur téléphone avant d'optimiser |
| 12 | Téléchargement des cartes sans reprise : une dalle de 450 Mo repart de zéro | Fonctionnalité à part |
| 13 | Trajets courts : masquer les variantes dominées fait faire un peu plus de recherches au planificateur (Pau urbain 16 → 25 jobs, 2,9 → 4,3 s sur PC) sans trouver mieux | Coût faible ; à revoir avec l'étape B du plan |
| 14 | Pas de carte Compromis d'office sur Pau↔Valdurenque (banc) : il faut ouvrir « Chercher un compromis » | Étape C du plan |
| 15 | Voix écran éteint non entendue (émulateur lancé sans audio) | À écouter sur téléphone |
| 16 | Bulles radar : deux bulles voisines peuvent se chevaucher et cacher le marqueur d'arrivée (vu sur émulateur, Pau → Bayonne) | Le placement n'évite que les panneaux, pas les autres bulles ni les marqueurs |
| 17 | Le moteur garde les tracés bruts du dernier plan normal 10 min (quelques Mo) pour Extremiling | Mémoire à surveiller sur téléphone à petit tas |
| 18 | Extremiling reste long sur les longs trajets (47 s PC, ≈ 60 s émulateur) : ses recherches propres (sans péage, hybrides) tournent jusqu'à leur plafond | Étape B : les borner par le gain attendu |
| 19 | **Gourette → Pau échoue** : le Rapide est trouvé mais ses deux rejeux (110 et 130) renvoient « Reference replay unavailable » (`RoutingEngine.java:1803`) ; l'aller fonctionne | Débogage Java du rejeu au départ de la station ; cas réel à reproduire seul. **Corrigé dans la version Rust** (2026-12-24) : le rejeu repart des vraies extrémités du tracé ; Gourette → Pau rend Éco et Rapide |
| 20 | Arrivée voiture jusqu'à 600 m d'une destination piétonne : l'écart (`snapping`) n'est pas affiché à l'utilisateur | Texte d'interface à passer par le labo |
| 21 | En ville, plus de variantes : celles d'avant venaient des cercles interdits (crochets de 1 à 3 km) et sont écartées ; il manque une vraie méthode de variantes (pénalité sur les tracés déjà choisis) | MOTEUR-MODES étape 5 |
| 22 | Durées simulées pessimistes sur petites routes (Pau → Biarritz gratuit : 2 h 31 simulées, plutôt 1 h 50 en vrai) | MOTEUR-MODES étape 2 bis, puis traces de Théo |
| 23 | Le contre-sens signalé par Théo n'apparaît sur aucun des 147 tracés du corpus : il vient d'un cas hors corpus, du recalcul ou du guidage | Trace exportée ou adresse du cas réel |

## 4. Dette de structure

- **`chrome.js` réécrit 7 fonctions d'`app.js`** (`render`, `calculate`, `select`, `startNavigation`,
  `stopNavigation`, `invalidateRoutes`, `showDiagnostic`) et `handleBack` deux fois. L'état est une
  dizaine de variables globales partagées. C'est la première chose à défaire : un module d'état, des
  modules de vue, plus de réécriture à chaud.
- **Code mort** : `planner.js` n'est chargé par aucune page ; dans `core.js`, l'ancien calcul de
  consommation en JS (≈ 600 lignes) ne sert plus qu'à lui ; dans `local-planner.js`, la branche
  `else if (p.extreme)` (≈ 150 lignes) est inatteignable ; `route-selector.js` contient l'ancien
  sélecteur à côté du nouveau. Non supprimé ici : ces fichiers sont comptés par la chaîne de
  protection et référencés par d'anciens tests ; à retirer dans un changement dédié.
- **CSS** : 179 des 301 sélecteurs de `style.css` sont redéfinis dans `design.css`.
- **Tests** : les essais d'anciennes versions sont rangés dans `tests/archive/` ; les suites qui font foi
  sont dans `tests/suites.json`, leurs données dans `tests/fixtures/evidence/`.

## 5. Ce qui est vérifié, et ce qui ne l'est pas

| Vérification | Résultat |
|---|---|
| Formatage sans changement de comportement | Sortie Terser identique (34 JS), bytecode `javac` identique |
| `npm test` (suites unitaires) | 34/34 |
| Chaîne de protection release sur les sources formatées (Terser, obfuscation, export du cœur) | Passe, 34/34 fichiers |
| Moteur BRouter réel sur cartes RD5 (`--native` : annulation, reprise Extremiling, recalcul, gros axes, Pau↔Valdurenque dans les deux sens) | 7/7 |
| Suites navigateur des dernières versions (`--ui`, Chrome) | 7/7 |
| Suites sans le dossier local `evidence/` (clone neuf) | 33/33 unitaires, 6/6 navigateur |
| Banc de planification (`npm run bench`) | `docs/bench/0.8.73.md`, `0.8.74.md`, `0.8.75.md` (2 passes, stable) |
| Affichage progressif (`progressive-browser`) et bulles radar (balayage dans l'aperçu) | Vérifiés en navigateur ; affichage progressif aussi sur émulateur (Rapide à 5 s, « C'est parti » actif) |
| `./build.sh dev` | APK `fr.hypercruise.app.dev` 0.8.75 (code 84) produit, signé, débogable |
| Émulateur avec les cartes du banc (W5_N40, E0_N40 copiées dans `files/segments`, reconnues par leurs empreintes), WebView pilotée par le débogage Chrome (`adb forward` vers `webview_devtools_remote_*`) | Vrais calculs Pau → Bayonne : normal 90 s (≈ 4× le PC), Extremiling repris 63 s sans nouvelle recherche Rapide ; départ en guidage sur Rapide : calcul arrêté en 2,5 s (0.8.74 : 77 s) |
| Émulateur Android 14 (`hc34`), trajet Pau → Biarritz injecté | Service au premier plan et notification au départ ; écran éteint 60 s : 21 positions livrées et traitées (trace à jour) ; passage sur l'accueil puis retour, deux bascules jour/nuit : guidage conservé ; à l'arrêt, service, notification et GPS libérés |
| Aperçu navigateur : calcul, cartes, guidage en démonstration | Fonctionne, aucune erreur console |
| `./build.sh release` | **Non exécuté** (clé de production non manipulée) |
| Téléphone | **Aucun essai** : GPS réel, voix, recalcul sur route, installation. L'émulateur n'a pas d'audio ; il n'a de cartes que si on y copie celles du banc |
