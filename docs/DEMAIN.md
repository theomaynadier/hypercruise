# Prochaine session — quoi faire, dans l'ordre

Pour le modèle qui reprend. Contexte et raisons : [PLAN.md](PLAN.md). Défauts connus et ce qui est
vérifié : [AUDIT.md](AUDIT.md). Mesure de référence : [bench/0.8.73.md](bench/0.8.73.md).

## Où en est le projet (fin de session du 2026-11-17, version 0.8.73)

Fait et vérifié dans la session précédente :

- [x] Les trois passes de tests sont vertes : unitaires 33/33, navigateur 6/6, moteur réel 5/5.
- [x] Les tests ne dépendent plus du dossier local `evidence/` (vérifié en le masquant).
- [x] Banc de planification `npm run bench` : photo de la 0.8.73 dans `docs/bench/0.8.73.md`.
- [x] Guidage écran éteint (service Android de premier plan), vérifié sur émulateur Android 14.
- [x] Outil de rejeu de traces `npm run replay` ; les traces enregistrent maintenant le cap GPS.

Ce que le banc a appris (à garder en tête) :

- Cartes identiques d'une passe à l'autre sur PC ; Extremiling moins cher qu'Éco partout.
- **Pas de carte Compromis d'office sur Pau↔Valdurenque.**
- **Trajets courts (Orthez, Pau urbain) : deux « Variantes » plus lentes et pas moins chères que Rapide.**
- Rapide est connu en 0,5 à 5 s ; le calcul complet prend jusqu'à 48 s (95 s avec Extremiling) sur PC.

## Objectif de cette session

Rendre l'écran de choix d'itinéraire **utile et rapide** : ne plus montrer de cartes inutiles, afficher
Rapide tout de suite. Ce sont les deux défauts que le banc mesure ; le banc dira si c'est mieux.

Règle de session : commencer par dire à Théo en 5 lignes ce que tu vas faire et attendre son accord.
Un bloc = un ou plusieurs commits sur `test`, `npm test` vert avant chaque commit, banc avant/après
pour tout changement du planificateur. Si un bloc bloque plus de 30 minutes, le noter et passer au suivant.

## Bloc 1 — État de départ (15 min)

- [ ] `git checkout test && git status` propre ; `make setup` ; `npm test` (33/33).
- [ ] `python3 tests/corridors-0849/build.py --maps-dir "$PWD/data/maps/benchmark-data"` puis
      `node tests/run.cjs --native` (5/5). Ne rien lancer en parallèle.
- [ ] Demander à Théo : a-t-il essayé l'APK 0.8.73 sur son téléphone (écran éteint, voix) ? A-t-il
      exporté des traces ? A-t-il tranché « Éco doit-il rester sur un tracé différent de Rapide » ?
      Noter ses réponses dans AUDIT.md.

## Bloc 2 — Ne plus montrer de cartes dominées (1 h)

Une carte non Rapide **plus lente et pas moins chère** que Rapide n'apporte rien (AUDIT §3 n° 13).

- [ ] Écrire d'abord un test unitaire qui échoue : sélection avec un Rapide et une Variante dominée →
      la Variante ne doit pas être une carte. Partir des fixtures de `tests/compromise-0871.cjs`.
- [ ] Trouver où les « Variantes » grises sont ajoutées dans `app/assets/route-selector.js` (second
      bloc, celui qui s'applique) et les écarter si `cost >= fast.cost && time > fast.time`. Coût
      inconnu → la carte reste (on ne sait pas qu'elle est dominée), conformément au cahier.
- [ ] Ne pas toucher aux cartes Éco, Compromis, Extremiling : leurs règles sont dans le cahier §4.3.
- [ ] `npm test`, `node tests/run.cjs --ui`, `node tests/run.cjs --native`, puis `npm run bench`.
      Attendu : Orthez et Pau urbain sans anomalie « dominée », les autres trajets inchangés.
      Comparer `docs/bench/0.8.74.md` à `0.8.73.md` et l'écrire dans le commit.

## Bloc 3 — Afficher Rapide tout de suite (2 h)

Étape D du plan, première moitié seulement : affichage progressif, pas d'annulation native.

- [ ] Dans `local-planner.js`, ajouter à `plan()` un rappel facultatif `onPartial(routes, reference)`
      appelé dès que la référence Rapide est rejouée et évaluée (avant les recherches Éco).
- [ ] Dans `app.js` (lire aussi `chrome.js`, qui réécrit `calculate` et `render`) : à réception,
      afficher la carte Rapide avec un statut « Recherche des itinéraires économes… » ; le bouton
      « C'est parti » reste actif sur Rapide. Le résultat final remplace l'affichage partiel, sauf si
      l'utilisateur a déjà lancé le guidage. Le jeton `calculationSerial` protège déjà contre les
      réponses périmées : l'utiliser aussi pour `onPartial`.
- [ ] Aucun montant de gain sur l'affichage partiel (pas encore d'Éco pour comparer).
- [ ] Test navigateur : copier le harnais de `tests/compromise-browser-0871.cjs`, retarder les jobs Éco
      du faux pont, vérifier que la carte Rapide apparaît avant, puis que la liste finale la remplace.
      L'ajouter à `tests/suites.json` (groupe `ui`).
- [ ] Ajouter au banc la colonne « première carte affichée » (temps d'`onPartial`).
- [ ] Vérifier dans l'aperçu (`npm run preview`) et sur l'émulateur (recette dans PLAN.md §0).

## Bloc 4 — S'il reste du temps

- [ ] Bulle « Zone radar » sous le bouton menu (AUDIT §3 n° 14) : la décaler sous l'en-tête.
- [ ] Si Théo a fourni des traces : les rejouer (`npm run replay -- tests/fixtures/traces/*.json`),
      consigner le nombre de recalculs par trajet dans AUDIT.md. Ne pas encore changer les seuils.

Ne pas commencer les étapes B et C du plan dans cette session.

## Ce que Théo doit faire de son côté

- [ ] Installer `output/Hypercruise-0.8.73-dev.apk` (s'installe à côté de l'app officielle ; y installer
      les cartes depuis les réglages).
- [ ] Guidage, téléphone verrouillé 2 minutes : la voix continue ? la notification reste ? au
      déverrouillage la position est à jour ?
- [ ] Guidage, passer sur une autre app 1 minute puis revenir : le trajet est toujours là ?
- [ ] Exporter 5 à 10 trajets réels depuis « Traces et exports » (ceux faits avec la 0.8.73 contiennent
      le cap GPS, plus utiles), dont un avec le demi-tour absurde si possible.
- [ ] Trancher : Éco doit-il rester sur un tracé différent de Rapide ?
- [ ] Trancher : la clé TomTom en clair dans l'APK (la garder, la restreindre, passer par un serveur).

## Compte rendu de fin de session

Court, sans jargon : fait, **vérifié et comment**, non vérifié, à essayer sur le téléphone, et le
tableau du banc avant/après. Mettre à jour AUDIT.md et PLAN.md, puis remplacer ce fichier par le plan
de la session suivante, en gardant le format à cases à cocher.
