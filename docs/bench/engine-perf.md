# Performance du moteur Rust (hc-brouter) — mesures et décisions

Banc : `cargo run -p hc-brouter --release --example bench_jobs -- build/oracle-tape/montpellier-pau.jsonl [--only tag] [--h-scale x] [--corridor km]`
(temps par job, liens, ns/lien, allocations, répartition par phase échantillonnée toutes les 200 µs, écart de qualité face à la bande).
Fichiers bruts : `engine-perf-baseline-0.txt` (avant), `engine-perf-3a.txt` (cache de cases), `engine-perf-2a.txt` (tampons réutilisés).

## Constat de départ (plan du 2026-11-30)

Le moteur Rust était un portage ligne à ligne : même nombre de liens explorés que le Java, mais 1,6 à 2× plus lent sur les longs trajets.

| Job (Montpellier→Pau) | Java | Rust avant | Rust après |
|---|---|---|---|
| `hc-freeFast` (2,2 M liens) | 9,99 s | 16,1 s | 15,6 s |
| `hc-sectionMix0` (1,25 M liens) | 4,76 s | 10,3 s | 10,3 s |
| `hc-balance` | 0,69 s | 1,18 s | 1,13 s |
| rejeux `fixed` v110/v130 (`hc-balance-v110`) | 0,26 s | 0,66 s | 0,34 s |
| bande entière | — | 45,6 s | 40,3 s |

Répartition de `hc-freeFast` (échantillonneur) : `create_path` 32 %, décodage des cases 23 %, boucle A* 18 %,
`create_pre_path` 6 %, tas 5 %, tissage 5 %, ménage mémoire 4 %, dominance 2 %.

## Ce qui a été fait (résultats identiques : mêmes tracés sur les bandes)

- **Cache de cases décodées** partagé (`FileCache.cells`, `mapaccess/nodes_cache.rs`) : clé = empreinte du profil
  (`ExpressionContext::signature`), indices de case, transferts, mode détaillé. Un job faisait jusqu'à 5 recherches et
  redécodait tout à chaque fois. Gain : rejeux `fixed` −35 à −50 %.
- **Allocations de la boucle chaude** : tampons réutilisés (`PathScratch` : géométrie des liens, vitesses de sommet),
  liste des liens d'un nœud, modèle cinématique partagé (`Arc`) au lieu d'une copie par lien : 29 M → 5,9 M allocations
  sur `hc-freeFast`, mais seulement −8 % de temps : **les allocations n'étaient pas le facteur dominant**.
- LTO fat + `codegen-units=1` : aucun gain (annulé).

## Expériences écartées (qualité)

- **Poids de l'heuristique** (`--h-scale`) : ×1,5 → −46 % de temps mais +1 % de coût/durée ; ×2 → 1,3 s mais +11,7 %.
  Falaise nette : pas un réglage sûr pour le Rapide.
- **Corridor autour d'un tracé grossier** (`corridorKm`, `corridorCoarse`, désactivé par défaut) : même avec ±20 km, +3,8 % de durée
  sur `hc-freeFast` (le tracé grossier prend une autre route que l'optimum). Code gardé, hors production.

## Parallélisme (planificateur)

`LocalEngine::job_many` (fils, cache de cases partagé) + `Native::request_many` + `Planner.parallel` (≥ 2 : première vague
`economy/balance/freeFast/sectionMix0/lowerCostBalance` + `sectionMix1/2/priceFrontier` si ≥ 3 cœurs, rejeux 110/130 en un lot,
fenêtres de contournement par groupes de 3). Mode séquentiel (`parallel` ≤ 1) conservé tel quel : c'est celui des tests de rejeu.
Toulouse→Pau (app, `HC_THREADS=n`) : **41 s → 13,6 s** ; mêmes cartes Éco et Rapide, Compromis voisin (9241 s / 30,56 € contre 9409 s / 29,77 €).

## Anytime (2026-11-30)

**Moteur** (`router/engine.rs`, `search_routed_track`) : paramètre `lab_anytime` (niveaux de poids d'heuristique, ex. « 2,1.5 » × le poids normal, puis 1).
Chaque niveau donne un tracé complet ; le suivant s'appuie sur lui (coupe de coût). **Au délai, le meilleur tracé est rendu** (avant : erreur, rien).
Payload d'un job `single` scout : `anytime: true`, `anytimeLevels`, `anytimeTight` ; réponse : `routes[0].anytime = {levels, reached, complete}`.
Le délai « doux » du moteur rend le tracé ; le chien de garde dur frappe 6 s plus tard (remise en forme du tracé).
Mesure sur `hc-freeFast` (Montpellier→Pau, cible exacte en ≈ 16 s) : niveau poids ×3 → 0,9 s (+12 % de coût) ; niveau ×2,25 → ≈ 8 s (+1 %) ; exact → 16 s.
Le coût total d'un enchaînement complet dépasse la recherche seule (≈ 1,6×) : le gain est la latence du premier résultat et la robustesse aux délais.
Tests : `crates/hc-brouter/tests/anytime.rs` (proche de la recherche normale à ≤ 3 % ; meilleur tracé rendu à 4 s là où la recherche normale échoue).

**Planificateur** (`Planner.anytime`, `on_snapshot`) :
- Rapide approché (`fastQuick`, heuristique ×2) lancé **pendant** la vraie recherche du Rapide : première route affichée en ≈ 1-2 s.
- `on_snapshot` : à chaque jeu de cartes nouveau (les recherches longues `freeFast`/`sectionMix*` partent en arrière-plan : `Native::spawn_many`/`collect_many`,
  les courtes sont évaluées et affichées sans les attendre).
- Variantes ≥ 150 km : niveaux « 2,1.5 », plafond 10 s au lieu de 18 s.
- Interface : les cartes apparaissent au fil de l'eau, bandeau « Je cherche de meilleures routes… » avec « Arrêter » ; « Démarrer » arrête la recherche.

| Trajet (4 fils) | 1ʳᵉ route | cartes Éco+Compromis+Rapide | plan terminé |
|---|---|---|---|
| Toulouse→Pau | 1,2 s | 10,1 s | 12,6 s (séquentiel : 41 s) |
| Montpellier→Pau | 2,1 s | 9,0 s | 20,6 s (séquentiel : ≈ 66 s) |

Cartes finales identiques (Éco/Rapide ; Compromis voisin sur Toulouse→Pau).

## Mémoire

L'arène des chemins ne se vidait jamais : pic de 1,5 Go (1 fil) / 3,1 Go (4 fils) sur Montpellier→Pau. `compact_paths` (engine.rs) ramasse les chemins morts
(file ouverte, bordure, détenteurs des liens encore utilisés) tous les ≈ 400 k chemins, sans changer l'ordre d'exploration (`SortedHeap::map_values`).
Plafond du cache de cases réglable (`HC_CELL_CACHE_MB`, 256 Mo par défaut).

## Allocateur (2026-11-30)

mimalloc comme allocateur global des binaires (`apps/desktop`, `apps/android`) et du banc : `hc-freeFast` 16,7 s → 15,6-16,0 s (≈ −5 % en un fil ; le moteur fait
5,9 M allocations). Compile pour Android (cargo-ndk) ; attendu plus net face à scudo, à mesurer sur téléphone. Profil callgrind (balance, froid) : plat — décodage des cases 40-50 %
(dont ≈ 25 % = évaluation du profil par description : `access_type` ×2, avant/arrière), `create_path` 27 %, `add_additional_penalty` 6,6 % en propre. Piste restante peu chère :
évaluer l'arrière paresseusement (≈ −3 %).

## Reste à faire (par ordre de gain attendu)

1. Graphe persistant (base immuable + état de recherche) : supprime le tissage répété (≈ 120 ms par job `fixed`).
2. Arène des éléments de tracé (`RoutingEngine.elems`, ≈ 100 Mo sur `freeFast`) : même ramasse-miettes que pour les chemins.
3. `Path` compact (≈ 190 o), cache des évaluations du contexte des nœuds, décodage (`decode_var_bits`).
4. Heuristique de découverte plus fine (repères ALT) si le Rapide long reste trop lent.
