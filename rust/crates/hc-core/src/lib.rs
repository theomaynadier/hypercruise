//! Métier Hypercruise porté du JS (`app/assets/*.js`) : géométrie, trajets, coûts, péages,
//! choix des modes, planificateur. Chaque module cite le fichier JS dont il est le portage ;
//! les tests de parité rejouent les exemples enregistrés par `rust/oracle/js/record.cjs`.

pub mod clock;
pub mod geo;
pub mod js;
pub mod js_compat;
pub mod route;
pub mod speed_limit;
pub mod tolls;
