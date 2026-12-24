//! Métier Hypercruise porté du JS (`app/assets/*.js`) : géométrie, trajets, coûts, péages,
//! choix des modes, planificateur. Chaque module cite le fichier JS dont il est le portage ;
//! les tests de parité rejouent les exemples enregistrés par `rust/oracle/js/record.cjs`.

// Les tests `!(x > 0)` du JS traitent NaN comme faux : on les garde tels quels.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod appearance;
pub mod build;
pub mod clock;
pub mod compare;
pub mod costs;
pub mod danger;
pub mod extreme;
pub mod geo;
pub mod interchanges;
pub mod js;
pub mod js_compat;
pub mod main_axes;
pub mod mix_seeds;
pub mod nav;
pub mod objectives;
pub mod planner;
pub mod profile;
pub mod quality;
pub mod reroute;
pub mod rewards;
pub mod route;
pub mod selector;
pub mod speed_limit;
pub mod tolls;
pub mod traffic;
pub mod voice;
