//! Décodage des micro-caches RD5 (`btools/codec`). Seule la lecture est portée : l'écriture des
//! RD5 (outils de BRouter, `Rd5DiffTool`, `MicroCache2`) n'est pas utilisée par Hypercruise.

pub mod stat;
pub mod tag_value;

pub use stat::NoisyDiffCoder;
pub use tag_value::{TagValueCoder, TagValueValidator, TagValueWrapper};
