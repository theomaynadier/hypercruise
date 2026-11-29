# Hypercruise en Rust

Réécriture de l'app (WebView + BRouter Java) en Rust : egui/eframe + wgpu, même pile que Cydera.
Plan, phases et choix : voir la description de la branche `rust-rewrite` et `oracle/README.md`.

| Crate | Rôle | État |
|---|---|---|
| `crates/hc-brouter` | Port de BRouter (RD5, profils `.brf`, A*, modèle thermique) | util + codec + lecture RD5 |
| `crates/hc-core` | Planificateur, modes, péages, trafic, navigation | à faire |
| `crates/hc-map` | Carte vectorielle wgpu (tuiles OpenFreeMap) | à faire |
| `crates/hc-ui` | Interface egui | à faire |

```sh
cd rust
cargo test --workspace            # tests unitaires
cargo test -p hc-brouter --release --test rd5_decode -- --nocapture   # parité RD5 (tuiles du banc)
```
