# Prochaine session — quoi faire, dans l'ordre

Pour le modèle qui reprend (Opus 5.5). Contexte et raisons : [PLAN.md](PLAN.md). Défauts connus :
[AUDIT.md](AUDIT.md). Ce fichier ne répète pas le pourquoi : il donne les gestes.

**Objectif de la session** : remettre la base au vert, construire le banc de mesure, livrer à Théo un
APK où le guidage continue écran éteint. **Pas** de réécriture du planificateur cette fois (étapes B
et C du plan) : elle exige le banc, qui n'existe pas encore.

Règle de session : commencer par dire à Théo en 5 lignes ce que tu vas faire et attendre son accord.
Un bloc = un ou plusieurs commits sur la branche `test`, `npm test` vert avant chaque commit.
Si un bloc bloque plus de 30 minutes, l'écrire dans le compte rendu et passer au suivant.

## Bloc 1 — Vérifier l'état de départ (15 min)

```bash
git checkout test && git status          # doit être propre
make setup
npm test                                  # attendu : 33/33
python3 tests/corridors-0849/build.py --maps-dir "$PWD/data/maps/benchmark-data"
node tests/run.cjs --native               # attendu : 5/5, ~5 min, ne rien lancer en parallèle
node tests/run.cjs --ui                   # attendu : 6/6
```

- Après chaque passe : `git status`. Si des fichiers de `tests/` apparaissent modifiés, c'est un test
  qui écrit dans le dépôt : `git checkout -- <fichier>` (jamais `git checkout -- tests` en bloc, cela
  efface le travail non validé).
- **Si `--native` échoue** : la passe n'a jamais été rejouée après le commit `e7ff10e`. Tester en
  annulant un à un, dans `app/assets/local-planner.js` : (1) le filtre `offFast` d'Extremiling,
  (2) le `try/catch` autour de `nativeRequest('localJob')`, puis dans `route-selector.js` et
  `compromise-options.js` (3) la tolérance `EPS`. Garder ce qui est innocent, corriger ou retirer le
  coupable, écrire lequel dans AUDIT.md.
- Mettre à jour le tableau « Ce qui est vérifié » d'AUDIT.md avec les trois résultats réels.

Fini quand : les trois passes sont vertes, ou l'échec est expliqué et consigné.

## Bloc 2 — Tests autonomes (30 min)

Les suites lisent `evidence/`, qui est hors git : un clone neuf échoue.

```bash
grep -lE "evidence/" $(node -e "const s=require('./tests/suites.json');console.log(Object.values(s).flat().map(e=>'tests/'+(e.file||e)).join(' '))")
grep -ohE "evidence/[A-Za-z0-9_./-]+" tests/*.cjs | sort -u
```

- Copier **seulement** les fichiers lus par les suites de `suites.json` vers `tests/fixtures/` (même
  sous-arborescence), remplacer les chemins dans les tests, `git add`.
- Les tests qui **écrivent** dans `evidence/` (captures d'écran des suites navigateur) : les faire
  écrire dans `build/test-output/`.
- Ne pas copier `evidence/` en entier (306 Mo).

Fini quand : `mv evidence evidence.off && npm test && node tests/run.cjs --ui ; mv evidence.off evidence`
donne 33/33 et 6/6.

## Bloc 3 — Banc de planification et tableau de référence (1 h 30)

Créer `tools/bench/plan.cjs`. Partir du harnais de `tests/native-missing-middle-0871.cjs` : il lance
le vrai moteur JVM (`build/session-0849`) derrière `HCLocalPlanner.create(native)`.

Trajets (coordonnées à reprendre des fixtures et tests existants, ne pas en inventer) :

| Nom | Variantes |
|---|---|
| Pau (rue Ronsard) → Biarritz | normal, sans péage |
| Pau → Valdurenque | normal, gros axes forcés |
| Valdurenque → Pau | normal |
| Pau → Brive-la-Gaillarde | normal (vérifier que les dalles RD5 présentes couvrent Brive ; sinon l'écarter et le noter) |
| Orthez, trajet court passant par la petite route du cahier §6 | gros axes oui / non |
| Un trajet urbain de ~5 km dans Pau | normal |

Chaque trajet deux fois : mode normal et `extreme: true`.

Sortie : `docs/bench/<version>.json` et un `docs/bench/<version>.md` lisible. Par trajet :

- par carte affichée : rôle, coût total, péages, litres, durée, km ; `null` si inconnu, jamais 0 ;
- nombre de jobs natifs, de candidats découverts, rejoués, retenus ; liste `errors` du plan ;
- temps jusqu'à la référence Rapide, temps total ;
- **anomalies** calculées par le banc : Extremiling plus cher ou plus gourmand qu'Éco (comparer les
  deux passes) ; deux cartes non distinctes (`HCSelector.distinct`) ; Compromis hors de l'intervalle
  Éco–Rapide en coût ou en durée ; badge recommandé sans milieu qualifié.

Deux passes complètes pour mesurer la **stabilité** : noter les trajets dont les cartes changent d'une
passe à l'autre (c'est la mesure du non-déterminisme, critique 1.1 du plan).

Ne rien corriger dans ce bloc : il produit la photo de la 0.8.72. Ajouter `npm run bench`.
Ne pas mettre le banc dans `npm test` (trop long, dépend des cartes).

Fini quand : `docs/bench/0.8.72.md` existe, validé dans git, avec la liste des anomalies réelles.

## Bloc 4 — Guidage écran éteint (2 h)

Conception volontairement minimale : un service de premier plan qui **maintient le processus et le
droit à la localisation** ; `MainActivity` garde le `LocationListener` et la WebView.

1. `app/src/fr/hypercruise/NavigationService.java` : `Service` qui appelle `startForeground` avec une
   notification permanente (« Guidage en cours », canal de faible importance, clic = retour à l'app)
   et le type `ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION`. `onStartCommand` renvoie `START_NOT_STICKY`.
2. `app/AndroidManifest.xml` : permissions `FOREGROUND_SERVICE`, `FOREGROUND_SERVICE_LOCATION`,
   `POST_NOTIFICATIONS` ; `<service android:name="fr.hypercruise.NavigationService"
   android:foregroundServiceType="location" android:exported="false"/>` ; ajouter
   `uiMode|screenLayout|smallestScreenSize|locale|layoutDirection|density` à `configChanges`.
3. Pont : nouvelle méthode `@JavascriptInterface setNavigating(boolean)` dans `MainActivity.Bridge`,
   qui démarre ou arrête le service et mémorise l'état. Demander `POST_NOTIFICATIONS` à l'exécution
   sur Android 13+ ; si refusée, le service démarre quand même.
4. `MainActivity.onPause` : si un guidage est actif, **ne pas** retirer les mises à jour GPS, ne pas
   couper l'audio, ne pas envoyer `onBackground`. `onDestroy` arrête le service.
5. JS : dans `startNavigation` et `stopNavigation` (lire `app.js` **et** `chrome.js`), appeler
   `N.setNavigating?.(true/false)` hors mode démo. Le `?.` est obligatoire : les faux ponts des tests
   n'ont pas cette méthode. L'ajouter à `tools/preview/serve.cjs`.
6. `security/r8-rules.pro` : `-keep class fr.hypercruise.NavigationService { *; }` (le build release
   n'a pas de règles générées depuis le manifest).
7. Point à vérifier et à écrire : en arrière-plan, `requestAnimationFrame` s'arrête. Le suivi doit
   continuer par `onPosition` (appelé depuis Java) : confirmer en lisant `positionForNav` que
   progression, annonces vocales et recalcul ne dépendent pas de la boucle d'animation.

Vérifications possibles ici : `./build.sh dev` compile ; `aapt dump permissions` et
`aapt dump xmltree … AndroidManifest.xml` montrent le service ; `npm test` et `--ui` verts ;
`python3 security/verify-release-config.py` tout en PASS. **Impossible ici** : le comportement réel.

Fini quand : `output/Hypercruise-<version>-dev.apk` est produit et la liste d'essais ci-dessous est
remise à Théo. Monter la version (`node tools/set-version.cjs 0.8.73 82`).

## Bloc 5 — S'il reste du temps

Dans l'ordre, s'arrêter proprement entre deux :

1. Rejeu de traces (instrument 2.2 du plan) : `tools/replay/drive.cjs`, d'abord avec une trace
   synthétique, prêt à recevoir les exports de Théo.
2. Typage (instrument 2.3) : `// @ts-check` + `@typedef` sur `nav-motion.js`, `reroute.js`,
   `reroute-policy.js` uniquement, `npx tsc --noEmit --allowJs --checkJs`.

Ne pas commencer les étapes B et C du plan dans cette session.

## Ce que Théo doit faire de son côté

1. Installer `output/Hypercruise-…-dev.apk` (il s'installe à côté de l'app officielle ; y réinstaller
   les cartes depuis les réglages).
2. Essai écran éteint : lancer un guidage, verrouiller le téléphone 2 minutes en roulant ou en
   marchant. Attendu : la voix continue, la notification reste, au déverrouillage la position est à jour.
3. Essai changement d'app : passer sur une autre application 1 minute, revenir. Attendu : le trajet
   est toujours là.
4. Essai mode sombre : basculer le thème du téléphone pendant un guidage. Attendu : pas de retour à l'accueil.
5. Exporter 5 à 10 trajets réels depuis « Traces et exports », dont si possible un où le demi-tour
   absurde est apparu, et les déposer dans `tests/fixtures/traces/`.
6. Trancher : Éco doit-il rester sur un tracé différent de Rapide ? (AUDIT §3 n° 5, bloque l'étape B.)

## Compte rendu de fin de session

À écrire à Théo, court, sans jargon : ce qui est fait, ce qui est **vérifié et comment**, ce qui ne
l'est pas, ce qu'il doit essayer sur son téléphone, les anomalies du banc en clair. Mettre à jour
AUDIT.md (lignes passées de « non corrigé » à « corrigé, non essayé sur téléphone ») et remplacer ce
fichier par le plan de la session suivante.
