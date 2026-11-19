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
