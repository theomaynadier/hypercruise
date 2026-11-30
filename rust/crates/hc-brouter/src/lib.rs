//! Port Rust du moteur BRouter embarqué dans Hypercruise (`app/engine-src/btools`).
//!
//! Objectif de la phase 1 : parité stricte avec le moteur Java 0.8.90, vérifiée en rejouant les
//! bandes enregistrées par `tools/xray/xray.cjs` (`XRAY_TAPE=…`).

// Les tests `!(x > 0.)` de Java traitent NaN comme faux : on les garde tels quels.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod codec;
pub mod expressions;
pub mod mapaccess;
pub mod router;
pub mod stats;
pub mod util;
