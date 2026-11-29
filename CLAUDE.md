# Hypercruise — repères pour un agent

Lire d'abord `docs/CAHIER-DES-CHARGES.md` (règles produit et modèle de calcul) et `docs/AUDIT.md`
(défauts connus, ce qui est vérifié ou non). Ne pas recopier ces documents ici.

- Tests : `npm test` avant et après tout changement ; `npm run test:ui` (navigateur, 2 suites en parallèle, ≈ 130 s) si l’interface change ;
  `--native` si la recherche d'itinéraire ou le recalcul change. Les suites sont dans `tests/suites.json`.
- Captures des écrans (jour/nuit, ≈ 25 s) : `npm run screens` → `build/test-output/screens/`.
- Voir l'interface : `npm run preview` (pont natif simulé, trajets de fixture — pas un calcul routier).
- Build : `./build.sh dev`. Ne jamais lancer `./build.sh release` ni lire `signing/` sans demande explicite.
- Format : `npm run format` (Prettier, largeur 110). Le code doit rester lisible : pas de lignes denses.
- Version : `node tools/set-version.cjs`. Ne pas incrémenter `HC.VERSION` (modèle physique) pour de l'UI.
- `chrome.js` réécrit des fonctions d'`app.js` : lire les deux avant de modifier l'un.
- Un coût inconnu (péage, limitation, trafic) reste inconnu : jamais 0, jamais un chiffre assuré.
- Dire ce qui a été vérifié et comment. « Les tests passent » ne vaut pas « ça marche sur la route » :
  aucun essai téléphone n'est possible depuis cette machine.
- Feuille de route et méthode : `docs/PLAN.md` (par où continuer, dans quel ordre, comment mesurer).
- **Avant de toucher au moteur des modes : `docs/MOTEUR-PROCHAINE-SESSION.md`** (exigences de Théo du 2026-11-19 :
  3 modes au minimum, Compromis qui esquive les péages, temps de calcul ensuite). Elles priment sur la théorie.
- Théorie des modes (Rapide, Éco, Compromis, Extremiling, Variante), cahier des charges du moteur : `docs/MOTEUR-MODES.md`.
- Radiographie des itinéraires (défauts mesurés sur 46 trajets, cartes HTML) : `node tools/xray/xray.cjs`, puis
  `node tools/xray/compare.cjs avant.json après.json`. À lancer avant/après tout changement du choix des itinéraires.
- Prochaine session, gestes dans l’ordre : `docs/DEMAIN.md`.
- Refonte visuelle : `docs/DESIGN.md`. **Toute évolution de D.A. passe par le labo** (`npm run lab`, `lab/README.md`) et la validation explicite de Théo avant de toucher `app/assets/`.

## Notes temporaires — réécriture Rust (branche `rust-rewrite`, à retirer une fois stabilisé)

- Plan : `rust/README.md`, `rust/oracle/README.md`. Workspace `rust/` : `hc-brouter` (moteur BRouter porté), `hc-core` (métier JS porté).
- **hc-brouter : terminé et à parité.** Rejeu des bandes Java (`build/oracle-tape/*.jsonl`, hors git, via `XRAY_TAPE=…` dans
  `tools/xray/xray.cjs`) : `cargo run -p hc-brouter --release --example replay_tape -- build/oracle-tape/*.jsonl` →
  1527 réponses identiques, 31 différentes = uniquement des **délais dépassés sur les longs trajets** (Montpellier, Valdurenque).
- **En cours : performance** du moteur Rust sur longues recherches (≈ 1,6× plus lent que le Java ; ex. Montpellier→Pau
  hc-freeFast 16 s contre 10 s). Fait : décodeur à tampons plats réutilisés, géométrie des liens dans `Graph::geom`, FxHash,
  tables de décodage `const`. Le décodeur seul est plus rapide que Java (`examples/decode_bench.rs`).
  Prochaine étape : comparer le nombre de liens explorés. Java (`rust/oracle/java/JobStats.java`) sur hc-balance
  Montpellier : `linksProcessed=69726` ; compter côté Rust (`RoutingEngine::links_processed`) et comparer. Si égal, profiler
  `create_path` (clone des `Path`, `KinematicModel::clone`, allocations) et l'évaluation des expressions des nœuds.
  Profilage : `valgrind --tool=callgrind` sur un extrait de bande (gdb ne peut pas s'attacher, ptrace bloqué).
- **hc-core (phase 2) à parité JS** : géométrie, speed-limit, péages (toll-rules/toll-cost), coûts, construction des trajets
  (`build.rs` = HCLocalPlanner.route + nav-policy.apply), main-axes, mix-seeds, route-quality, extreme-optimizer (écrit, pas
  encore testé). Reste : compromise-options, route-selector, local-planner (1595 lignes), trafic, navigation.
- Oracles métier : `node rust/oracle/js/record.cjs --only pau-nay,pau-biarritz,…` et `node rust/oracle/js/routes.cjs 400`
  → `build/oracle-js/*.jsonl.gz` ; tests `cargo test -p hc-core --release --test js_parity`.
- Pièges : sin/cos de V8 ≠ glibc ≠ fdlibm au dernier bit (atan2 = fdlibm) → comparaisons à 1e-9 (`hc-core/src/compare.rs`) ;
  serde_json doit avoir `float_roundtrip` ; disque presque plein (garder les oracles compressés).
