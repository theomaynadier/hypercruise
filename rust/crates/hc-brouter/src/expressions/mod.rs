//! Langage des profils BRouter `.brf` (`btools/expressions`).
//!
//! Non porté : le commentaire `noStartWay` (aucun profil Hypercruise ne l'utilise), l'ajout de
//! valeurs de tags brutes (`addLookupValue` avec données, réservé à la fabrication des RD5).

pub mod context;
pub mod lookup;

pub use context::{ContextKind, ExpressionContext, ParseError, StartWayChecker, way_var};
pub use lookup::{LookupMeta, LookupTable};

/// Charge `lookups.dat` et un profil, comme `ProfileCache.parseProfile` : contexte des voies (avec
/// cache des résultats) puis contexte des nœuds (sans cache, lit les sorties des voies).
pub fn load_profile(
    lookups: &str,
    profile: &str,
    key_values: &[(String, String)],
) -> Result<(ExpressionContext, ExpressionContext), ParseError> {
    let meta = LookupMeta::parse(lookups).map_err(ParseError)?;
    let mut way = ExpressionContext::new(ContextKind::Way, &meta, true);
    let mut node = ExpressionContext::new(ContextKind::Node, &meta, false);
    way.parse_profile(profile, key_values, None)?;
    node.parse_profile(profile, key_values, Some(&mut way))?;
    Ok((way, node))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(p: &str) -> String {
        std::fs::read_to_string(format!("{}/../../../app/assets/{p}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    #[test]
    fn profils_de_l_app_se_chargent() {
        let lookups = asset("routing/lookups.dat");
        for p in ["routing/hypercruise-306-thermal.brf", "routing/hypercruise-reference-temps.brf"] {
            let (way, node) = load_profile(&lookups, &asset(p), &[]).unwrap_or_else(|e| panic!("{p}: {e}"));
            assert_eq!(way.model_class.as_deref(), Some("btools.router.KinematicModel"), "{p}");
            assert_eq!(way.variable_value("totalweight", 0.0), 1300.0);
            assert!(node.build_in_count() >= 1);
        }
    }

    #[test]
    fn valeur_injectee_prioritaire_sur_le_profil() {
        let lookups = asset("routing/lookups.dat");
        let kv = vec![("vmax".to_string(), "110".to_string())];
        let (way, _) = load_profile(&lookups, &asset("routing/hypercruise-306-thermal.brf"), &kv).unwrap();
        assert_eq!(way.variable_value("vmax", 0.0), 110.0);
    }
}
