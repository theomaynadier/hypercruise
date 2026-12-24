# Hypercruise en Rust

Réécriture de l'app (WebView + BRouter Java) en Rust : egui/eframe, même pile que Cydera.
Plan et phases : `~/.claude/plans/` (voir la description de la branche `rust-rewrite`), `oracle/README.md`.

| Crate | Rôle | État |
|---|---|---|
| `crates/hc-brouter` | Port de BRouter (RD5, profils `.brf`, A*, modèle thermique, sessions `local*`) | à parité avec le Java (perf : ≈ 1,6× plus lent sur longues recherches) |
| `crates/hc-core` | Métier : coûts, péages, sélecteur Rapide/Éco/Compromis, planificateur, Extremiling, recalcul | + détours d'échangeurs (`interchanges.rs`), progression de l'éclair (`rewards.rs`) ; voir `docs/PARITE-RUST.md` |
| `crates/hc-map` | Carte vectorielle (tuiles MVT OpenFreeMap, cache disque, style jour) peinte avec egui | MVP : 2D, étiquettes de lieux, tracés ; pas de rotation/3D/nuit |
| `crates/hc-ui` | Écran principal egui : lieux, véhicule, options, cartes de modes, carte, guidage simulé | tous les écrans de l'app d'origine, guidage GPS ou démo, garage |
| `apps/desktop` | Binaire `hypercruise` (eframe) | MVP |

## Lancer le MVP bureau

```sh
cd rust && cargo run -p hypercruise --release      # depuis le dépôt : trouve data/maps/benchmark-data
HC_SEGMENTS=/chemin/vers/rd5 cargo run -p hypercruise --release
HC_SIZE=390x844 cargo run -p hypercruise --release               # taille d'un téléphone
HC_AUTOPLAN="Toulouse|Pau" cargo run -p hypercruise --release   # remplit et calcule (essais)
```

Les tuiles de routage `.rd5` ne couvrent pour l'instant que le Sud-Ouest (`W5_N40`, `E0_N40`).
Le géocodage (Géoplateforme) et les tuiles de carte demandent le réseau.

## Tests

```sh
cargo test --workspace --release            # parité JS (build/oracle-js) et rejeu des bandes (build/oracle-tape), ≈ 3 min
```
