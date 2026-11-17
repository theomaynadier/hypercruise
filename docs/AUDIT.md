# Audit Hypercruise 0.8.71 et refonte 0.8.72–0.8.74 (branche `test`)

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

### États bloqués et robustesse

- « Comparer » restait bloqué sur « Attends la position GPS » après un refus de permission.
- Un plan enregistré illisible laissait les champs vides avec des lieux par défaut invisibles.
- Une seule recherche facultative en échec (délai, mémoire) faisait perdre tous les trajets déjà trouvés.
- Valider les Réglages pendant le guidage (même pour le nom du véhicule) arrêtait le trajet ; le geste
  Retour aussi, sans confirmation.
- Une destination dont le calcul avait échoué entrait dans l'historique.
- Les erreurs d'export ou de sauvegarde s'affichaient comme des erreurs GPS.
- Un écart d'exactement 0,25 € pouvait être refusé par arrondi flottant.

## 3. Défauts confirmés, non corrigés (par priorité)

| # | Défaut | Pourquoi pas maintenant |
|---|---|---|
| 2 | **Clé TomTom en clair dans l'APK** (`TrafficTomTom.java`), active par défaut | Décision à prendre : serveur relais, ou clé restreinte ; la retirer coupe le trafic |
| 3 | **Un calcul lancé ne peut pas être annulé** : relancer « Comparer » attend la fin de l'ancien (jusqu'à 150 s) | Touche `LocalEngine` et le moteur ; à mesurer sur téléphone |
| 4 | Éco et Extremiling viennent de **deux recherches indépendantes** (budgets 110 s / 150 s, non déterministes) : aucune garantie croisée, d'où « Éco plus cher et plus lent » sur Pau–Valdurenque | Refonte du planificateur : partager le même ensemble de candidats ; à faire avec le banc natif comme référence |
| 5 | Éco doit emprunter un tracé différent de Rapide, Extremiling non : Extremiling peut battre Éco « par construction » | Règle produit à trancher avant de coder |
| 6 | Recalcul hors route trop sensible : **mesuré** avec `npm run replay -- --synthetic` (`JUMP_METERS=30 JUMP_SECONDS=6`) : 6 s de positions sur la chaussée voisine déclenchent un recalcul. Le cap envoyé est juste (pas de demi-tour), mais le recalcul est inutile | À régler avec des traces GPS réelles, pas à l'aveugle |
| 7 | « Forcer les gros axes » n'est pas appliqué au choix final lors d'un recalcul | Dépend du profil natif ; à vérifier sur banc |
| 8 | Trafic : une section sans observation compte comme fluide dans les comparaisons de durée | Demande une notion de couverture dans `traffic-engine.js` |
| 9 | Annonces vocales : une annonce coupe la précédente, pas de file | Java + JS, à écouter sur téléphone |
| 10 | Profils de routage copiés une seule fois sur le téléphone (`routing-policy-0868`) : un profil corrigé n'est jamais mis à jour | À traiter au prochain changement réel des `.brf` |
| 11 | Performance en guidage : mesures de mise en page à chaque image, `currentRoadAt` et `roadMatch` à chaque fix, trace GPS entière re-sérialisée toutes les 15 s | À mesurer sur téléphone avant d'optimiser |
| 12 | Téléchargement des cartes sans reprise : une dalle de 450 Mo repart de zéro | Fonctionnalité à part |
| 13 | Trajets courts : masquer les variantes dominées fait faire un peu plus de recherches au planificateur (Pau urbain 16 → 25 jobs, 2,9 → 4,3 s sur PC) sans trouver mieux | Coût faible ; à revoir avec l'étape B du plan |
| 14 | Pas de carte Compromis d'office sur Pau↔Valdurenque (banc) : il faut ouvrir « Chercher un compromis » | Étape C du plan |
| 15 | Voix écran éteint non entendue (émulateur lancé sans audio) | À écouter sur téléphone |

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
| `npm test` (33 suites unitaires) | 33/33 |
| Chaîne de protection release sur les sources formatées (Terser, obfuscation, export du cœur) | Passe, 34/34 fichiers |
| Moteur BRouter réel sur cartes RD5 (`--native`, 5 bancs : recalcul, gros axes, Pau↔Valdurenque dans les deux sens) | 5/5 |
| Suites navigateur des dernières versions (`--ui`, Chrome) | 6/6 |
| Suites sans le dossier local `evidence/` (clone neuf) | 33/33 unitaires, 6/6 navigateur |
| Banc de planification (`npm run bench`) | `docs/bench/0.8.73.md` (2 passes, stable) et `0.8.74.md` |
| Affichage progressif (`progressive-browser`) et bulles radar (balayage dans l'aperçu) | Vérifiés en navigateur, pas sur émulateur |
| `./build.sh dev` | APK `fr.hypercruise.app.dev` 0.8.74 (code 83) produit, signé, débogable |
| Émulateur Android 14 (`hc34`), trajet Pau → Biarritz injecté | Service au premier plan et notification au départ ; écran éteint 60 s : 21 positions livrées et traitées (trace à jour) ; passage sur l'accueil puis retour, deux bascules jour/nuit : guidage conservé ; à l'arrêt, service, notification et GPS libérés |
| Aperçu navigateur : calcul, cartes, guidage en démonstration | Fonctionne, aucune erreur console |
| `./build.sh release` | **Non exécuté** (clé de production non manipulée) |
| Téléphone | **Aucun essai** : GPS réel, voix, recalcul sur route, installation. L'émulateur n'a ni cartes de routage ni audio |
