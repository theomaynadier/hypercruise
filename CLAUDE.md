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
- **Performance du moteur (fait en grande partie)** : voir `docs/bench/engine-perf.md` (mesures, décisions, expériences écartées). Banc :
  `cargo run -p hc-brouter --release --example bench_jobs -- build/oracle-tape/montpellier-pau.jsonl [--only tag]` (ns/lien, allocations, répartition par phase).
  Fait : cache de cases décodées partagé (`FileCache.cells`), tampons réutilisés dans la boucle chaude, modèle partagé, `LocalEngine::job_many`
  (fils), planificateur parallèle (`Planner.parallel`, `HC_THREADS` dans l'app : Toulouse→Pau 41 s → 13,6 s). Rejeu complet : **1539 identiques**
  (avant : 1527), 19 différents = uniquement des délais dépassés. Le mode `parallel` ≤ 1 reste l'ordre exact du JS (tests `planner_tape`).
  **Anytime** (moteur `lab_anytime` + planificateur `Planner.anytime`/`on_snapshot`, UI progressive) et ramasse-miettes de l'arène des chemins (`compact_paths`) : voir `docs/bench/engine-perf.md`.
  Écarté (qualité) : poids d'heuristique plus fort, corridor autour d'un tracé grossier. Reste : graphe persistant, arène des éléments `elems`, `Path` compact.
- **hc-core (phase 2) à parité JS** : géométrie, speed-limit, péages (toll-rules/toll-cost), coûts, construction des trajets
  (`build.rs` = HCLocalPlanner.route + nav-policy.apply), main-axes, mix-seeds, route-quality, extreme-optimizer (écrit, pas
  encore testé), **selector.rs = route-selector (select, distinct, localShare, selectJoint, branche extreme) + compromise-options (choices, apply)
  à parité sur les 30 cas de `HCSelector.select`** (test en flux : l'oracle fait 740 Mo décompressé). **planner.rs = local-planner `plan`** (policy, windows, choose-parent, découverte,
  îlots/snapping, Extremiling, réutilisation `lastNormal`) : `cargo test -p hc-core --release --test planner_tape` rejoue les 45 bandes `build/oracle-tape`
  (+ leurs Extremiling) avec une horloge virtuelle et vérifie que la suite des requêtes moteur est celle du JS (hors `maxMs` à ±25 %, nombres au dernier bit près).
  `TAPE=<fragment>` limite aux bandes choisies. Pas encore comparé : les routes finales du plan (carte par carte) face à l'oracle xray.
  `reroute.rs` = reroute-policy + `reroute` (non testé : pas d'oracle). Reste : `search` de compromise-options (relance de Compromis), trafic (le trait `Traffic` est prêt, `None` = sans trafic), navigation (GPS, HUD, voix).
- **MVP bureau fait** : `apps/desktop` (binaire `hypercruise`) + `hc-ui` (écran unique : départ/arrivée géocodés, options, cartes Éco/Compromis/Rapide + autres compromis, carte) + `hc-map` (MVT OpenFreeMap en egui, sans wgpu maison).
  Essai sous xvfb : `unset WAYLAND_DISPLAY; XDG_SESSION_TYPE=x11 WINIT_UNIX_BACKEND=x11 HC_AUTOPLAN="Toulouse|Pau" xvfb-run … hypercruise` puis `import -window root` (Toulouse→Pau : 6 cartes en ≈ 90 s).
- **Navigation (simulée) faite** : `hc-core::nav` (calage GPS `Matcher` = Motion.match, `guidance` : manœuvres, reste, limitation ; test `nav_follows_a_route`), `hc-ui::navigation` (bouton « Démarrer le guidage » : véhicule simulé sur le trajet à la vitesse moyenne ×1/4/10/30, carte cap en haut via `MapView::rotation/follow`, bandeau de manœuvre, barre vitesse/limite/reste, « Sortir de la route » → détection d'écart 4 s → `Planner::reroute` → nouveau trajet, arrivée). `HC_AUTONAV=1` lance le guidage après `HC_AUTOPLAN`. Vérifié sous xvfb (Pau→Nay).
- **Guidage, bloc 1 fait** : `hc-core::nav` = `speed_target`/`speed_advice` (conseil Éco/Compromis/Rapide, port de `HCNavPolicy.target`, tests de la table JS), `demo_speed` (la démo roule au conseil du tronçon), `live_cost` (carburant restant + péages à venir via `toll_quote.charges`, inconnu = « à confirmer », jamais 0), `step_rows`/`road_rows`. `hc-ui::navigation` : anneau de vitesse vert/orange/rouge + pastille « Éco N », coût en direct dans la carte du bas, panneau « Le trajet » (Étapes / Routes à venir, clic = caméra libre sur le point), caméra libre (glisser = nord en haut, zoom manuel) + bouton recentrer. Extremiling `adaptive-70` porté (plafond Éco sur voie rapide). Essais : `HC_AUTONAV=eco HC_NAVPANEL=1|2` (Toulouse|Pau : Pau→Nay n'a pas d'Éco distinct).
- **Capteurs, bloc 2 (lancé sur émulateur Android le 2026-12-05, jamais sur téléphone)** : `hc-core::voice` (port de `guidance-voice.js` : `cue`, `valid`, test croisé avec le JS), `hc-ui::platform` (traits `LocationSource`/`AudioSink` installés par l'app, clips OGG embarqués via `include_dir`), `NavSession` en mode GPS réel (calage, perte/retour du signal, recalcul, annonces, arrivée) ou démo (bouton « Essayer en démo » quand une source existe). Bureau : `apps/desktop/src/{audio,gps}.rs` (rodio ; `gpsd` si présent ; rejeu `HC_GPS_GPX=trace.gpx HC_GPS_SPEED=90` + `HC_AUTONAV=gps`, `HC_AUTOEXPORT=1` exporte la route en GPX pour l'obtenir). Android : `apps/android/java/…/Bridge.java` (LocationListener, MediaPlayer, écran allumé, permissions) compilé par `build-apk.sh` (javac+d8, `hasCode=true`), appelé en JNI par `src/bridge.rs` via le chargeur de classes de l'activité. APK debug arm64 construit (classes.dex + permissions vérifiés) ; installé sur l'émulateur x86_64 (GPS simulé + « Ma position » OK). Reste à tester sur téléphone : fixes réels, son MediaPlayer. Pas fait : reprise après mise en arrière-plan.
- **Interface refaite à l'image du projet de base** (variante hc-2027) : `hc-ui/src/theme.rs` (jetons de `hc-params.js`, Plus Jakarta Sans 500/700/800 instanciée depuis `app/assets/fonts` dans `hc-ui/assets`, boutons à relief, pastilles), `icons.rs` (icônes au trait), cartes flottantes sur la carte (planification → « Choisis ta route » → HUD de guidage encre/menthe, carte du bas, vitesse/limite). Carte aux couleurs « routes classées » (`hc-map/src/style.rs`).
- **2026-12-24** : `docs/PLAN-RUST.md` (cases cochées = vérifiées, avec la preuve) et `docs/bench/modes-rust.md` (36 trajets) font foi.
  Compromis par échangeurs `hc-core::interchanges` (seulement en mode `anytime`/parallèle, la parité JS n'y touche pas), gamification
  `hc-core::rewards` + `app/garage.rs`, interface éclatée dans `hc-ui/src/app/{shell,home,choice,pick,screens,garage}.rs` et `navigation/hud.rs`.
  Banc : `cargo run --release -p hc-ui --example trajets -- pau-valdurenque [--sans-peage]` (`HC_LINKS=1` = pourquoi un candidat est écarté).
  Captures : `HC_SIZE=390x844 HC_SCREEN=menu|settings|bilan|trips|history|garage`, `HC_NAVPANEL=1|2|3`.
  Mise en page téléphone sur PC : `HC_SIZE=411x731 HC_INSETS=24,49` (fausses barres système). Tout panneau se cale sur `ctx.content_rect()`,
  son fond va au bord avec `theme::edge_painter`. Recalcul : banc `trajets --recalcul`. APK de test : artefact `hypercruise-rs-debug` de la CI ;
  émulateur en Vulkan obligatoire (`-gpu swiftshader_indirect`, sans `-feature -Vulkan`), ≈ 4 Go de RAM.
  Cartes sur émulateur : passer par « Télécharger et comparer » ; un `adb push` crée un dossier au nom de `shell`, parfois illisible par l'app.
- **Les tests de parité s'ignorent en silence** sans `build/oracle-tape` et `build/oracle-js` (un test à 0,00 s n'a rien vérifié). Les oracles dépendent
  des cartes RD5 locales : si les cartes changent, les régénérer avec le Java (`rust/oracle/README.md`) avant de croire à une régression.
- **PC de Théo souvent chargé** : une seule tâche lourde à la fois, peu de cœurs (`-j 3`), priorité basse. Des bancs en parallèle l'ont déjà fait planter.
- **Perf** : les tuiles sont pré-tessellées par lots (routes = bandes centre+normale, largeur appliquée à l'image), le rendu est mis en cache tant que vue + tuiles ne changent pas (`MapView::cache`, `TileStore::generation`) ; `HC_PERF=1` affiche le coût de `ui()` (≈ 1,3 ms au repos/guidage, 6-10 ms en panoramique à l'échelle de l'Europe).
  Pas fait : voir `docs/PARITE-RUST.md` (liste à jour). Écart connu : `localeCompare` → ordre UTF-16 pour les départages de noms. La branche Extremiling de `select` n'a pas de cas d'oracle.
- Oracles métier : `node rust/oracle/js/record.cjs --only pau-nay,pau-biarritz,…` et `node rust/oracle/js/routes.cjs 400`
  → `build/oracle-js/*.jsonl.gz` ; tests `cargo test -p hc-core --release --test js_parity`.
- Pièges : sin/cos de V8 ≠ glibc ≠ fdlibm au dernier bit (atan2 = fdlibm) → comparaisons à 1e-9 (`hc-core/src/compare.rs`) ;
  serde_json doit avoir `float_roundtrip` ; disque presque plein (garder les oracles compressés).
- **Android (phase 5) amorcé** : `rust/apps/android` (cdylib NativeActivity `hypercruise_android`, package `fr.hypercruise.rs`, `hasCode=false`), `apps/android/build-apk.sh [debug|release]` (ABI par défaut arm64 seul : `HC_ABIS`, chaque ABI coûte plusieurs Go ; release = `~/hypercruise-rs.jks` + `HC_KS_PASS`, clé pas encore créée). L'APK debug arm64 se construit (124 Mo, 1 min 16 s) ; lancé sur l'AVD `cydera_test` (x86_64 → `HC_ABIS=x86_64`), jamais sur téléphone. TLS Android : `hc-map::net::client_builder` (webpki-roots, comme Cydera). Dossiers : `HOME` = données internes (cache des tuiles), `HC_SEGMENTS` = `<externe>/segments` → `adb push data/maps/benchmark-data/*.rd5 /sdcard/Android/data/fr.hypercruise.rs/files/segments/`. Fait : insets JNI, GPS (LocationListener). Reste : presse-papiers, icône, service de premier plan, essai téléphone. Disque à ~98 % (3 Go libres) : supprimer `target/*-linux-android`, `target/apk` après essais.
- **Parité fonctionnelle (2026-12-05)** : `docs/PARITE-RUST.md` fait foi. Ajouts : thème jour/nuit (`theme::set_dark`, palette en fonctions `SURFACE()`…, carte via `hc_map::style::night`, soleil dans `hc-core::appearance`), cartes RD5 (`hc-ui::maps` : téléchargement, ZIP, reçus), trafic (`hc-core::traffic` = `traffic-engine.js`, client TomTom `hc-ui::traffic`, singleton `traffic::shared()` utilisé par plan et recalcul ; **clé TomTom à saisir dans Réglages**, le `BUILTIN_KEY` du Java n'a PAS été repris : il est en clair dans le dépôt, à révoquer), zones radar (`hc-core::danger`, données `crates/hc-core/data/danger-data.json`), enregistreur GPX (`hc-ui::recorder`), caméra 3D (`MapView::tilt`, perspective sur les sommets), arrêt dur du moteur (`AbortHandle`), insets Android (`bridge::system_insets`). Oracles JS : `node rust/oracle/js/{traffic,danger}.cjs` → `crates/hc-core/tests/data/*-oracle.json`. Émulateur Android : `HC_ABIS=x86_64 apps/android/build-apk.sh debug`, cartes à pousser dans `/sdcard/Android/data/fr.hypercruise.rs/files/segments/`, `adb emu geo fix <lon> <lat>`, permission via `pm grant`. Essai xvfb : `HC_NAVSPEED=30` accélère le guidage simulé, `HC_DATA=<dossier>` isole `store.json`.
- **Mise à jour (2026-12-05)** : `hc-ui::update` (`Updater`, `pick`), crochet hôte `platform::set_installer` (Android : `apps/android/src/maj.rs`, copie adaptée de Cydera). Assets attendus : `hypercruise-rs.apk`. Pré-versions proposées seulement aux builds en pré-version. Test : `adb shell setprop debug.hc.update_from 0.1.0-alpha.1` (Android) ou `HC_UPDATE_FROM=…` (bureau) puis relancer. Permission `REQUEST_INSTALL_PACKAGES` ; l'utilisateur doit autoriser « sources inconnues » une fois. Même clé de signature obligatoire, sinon Android refuse.
