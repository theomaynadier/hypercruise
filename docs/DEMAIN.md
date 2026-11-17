# Prochaine session — quoi faire, dans l'ordre

Pour le modèle qui reprend. Contexte et raisons : [PLAN.md](PLAN.md). Défauts connus et ce qui est
vérifié : [AUDIT.md](AUDIT.md). Mesures de référence : [bench/0.8.74.md](bench/0.8.74.md).

## Où en est le projet (fin de session du 2026-11-17, version 0.8.74)

Fait et vérifié dans les sessions précédentes :

- [x] Tests : unitaires 34/34, navigateur 7/7, moteur réel 5/5 ; autonomes (sans `evidence/`).
- [x] Banc de planification `npm run bench` ; rejeu de traces `npm run replay`.
- [x] Guidage écran éteint (service Android), vérifié sur émulateur Android 14.
- [x] Variantes dominées masquées (banc : anomalies des trajets courts 2 → 0).
- [x] Carte Rapide affichée dès qu'elle est connue ; on peut partir avec pendant le calcul.
- [x] Bulles radar qui ne passent plus sous le menu.

Toujours en attente de Théo (ne pas bloquer dessus, mais demander au début) :

- [ ] Essai de l'APK sur téléphone : écran verrouillé 2 min (voix, notification), changement d'app.
- [ ] Traces GPS réelles exportées (« Traces et exports »), à déposer dans `tests/fixtures/traces/`.
- [ ] Décision : Éco doit-il rester sur un tracé différent de Rapide ? (bloque l'étape B complète)
- [ ] Décision : clé TomTom en clair dans l'APK.

## Objectif de cette session

Rendre le calcul **annulable** et **moins coûteux** : relancer « Comparer » ne doit plus attendre
l'ancien calcul, et Extremiling ne doit plus relancer une recherche complète (95 s au banc sur
Pau↔Valdurenque). Le banc 0.8.74 sert de référence.

Règle de session : commencer par dire à Théo en 5 lignes ce que tu vas faire et attendre son accord
(s'il dit « continue sans moi », avancer). Un bloc = un ou plusieurs commits sur `test`, `npm test`
vert avant chaque commit, banc avant/après pour tout changement du planificateur.

## Bloc 1 — État de départ (15 min)

- [ ] `git checkout test && git status` propre ; `make setup` ; `npm test` (34/34).
- [ ] `python3 tests/corridors-0849/build.py --maps-dir "$PWD/data/maps/benchmark-data"` puis
      `node tests/run.cjs --native` (5/5), puis `node tests/run.cjs --ui` (7/7). Une passe à la fois.

## Bloc 2 — Annuler un calcul périmé (2 h)

Constat (AUDIT §3 n° 3) : `killed` existe dans `local-planner.js` mais n'est jamais mis à vrai ; côté
Java, `LocalEngine.begin` remplace la session sans arrêter le job BRouter en cours, et `localPool` est
un seul fil : le nouveau calcul attend la fin de l'ancien (jusqu'à 150 s).

- [ ] Lire `LocalEngine.java` (`begin`, `job`, `end`, `session()`) et `LocalRouter.java` (le `Timer`
      qui appelle `terminate()` sur le moteur).
- [ ] Java : garder une référence au `RoutingEngine` actif ; dans `begin`, appeler `terminate()` sur
      l'ancien et marquer l'ancienne session close ; un job d'une session close répond tout de suite
      `{status:'cancelled'}`.
- [ ] JS : `plan()` reçoit un `isCancelled()` (ou s'appuie sur `calculationSerial`) testé dans
      `remaining()` ; un plan annulé lève une erreur ignorée par `calculate` (jeton déjà en place).
- [ ] Test JVM : à partir du harnais `tests/native-missing-middle-0871.cjs`, lancer un plan
      Pau→Valdurenque, ouvrir une nouvelle session au bout de 3 s, mesurer le temps jusqu'à la réponse
      du premier job de la nouvelle session (attendu : quelques secondes, pas des dizaines).
      L'ajouter au groupe `native` de `tests/suites.json`.
- [ ] Vérifier que les 5 suites natives et le banc ne changent pas.

## Bloc 3 — Extremiling sans seconde recherche complète (2 h)

Première marche de l'étape B du plan, sans attendre la décision de Théo.

- [ ] Constat à vérifier dans `local-planner.js` : avec `extreme`, `plan()` relance toute la
      découverte puis rejoue des allures adaptatives (`replayExtreme`, `X.seeds`).
- [ ] Changement : quand l'utilisateur active Extremiling, réutiliser l'ensemble de candidats du
      dernier plan normal pour le même départ, la même arrivée et les mêmes règles (`C.rules(p).key`),
      et ne lancer que les rejeux d'allure. Sans plan normal en mémoire, garder le comportement actuel.
- [ ] Garde-fou du cahier §5 (0.8.69) : Extremiling ne doit jamais coûter plus ni consommer plus
      qu'Éco. Le banc le vérifie déjà (anomalies).
- [ ] Banc avant/après : attendu, temps Extremiling divisé au moins par deux sur les longs trajets,
      coût Extremiling ≤ Éco partout, cartes normales identiques.

## Bloc 4 — S'il reste du temps

- [ ] Typage (instrument 2.3 du plan) : `// @ts-check` et `@typedef` sur `nav-motion.js`,
      `reroute.js`, `reroute-policy.js`, `route-selector.js` ; `npx tsc --noEmit --allowJs --checkJs`.
- [ ] Si des traces de Théo sont arrivées : `npm run replay -- tests/fixtures/traces/*.json`, consigner
      les recalculs par trajet dans AUDIT.md. Ne pas changer les seuils de recalcul sans ces mesures.

## Compte rendu de fin de session

Court, sans jargon : fait, **vérifié et comment**, non vérifié, à essayer sur le téléphone, et le
tableau du banc avant/après. Mettre à jour AUDIT.md et PLAN.md, puis remplacer ce fichier par le plan
de la session suivante, en gardant le format à cases à cocher.
