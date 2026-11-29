//! Objectifs des modes (`mode-objectives.js`, docs/MOTEUR-MODES.md §4.9 et §5.6).

pub mod eco {
    /// Valeur du temps du tracé Éco (€/h).
    pub const VALUE_OF_TIME: f64 = 10.0;
    /// Rendement minimal face au Rapide pour montrer la carte Éco (€/h).
    pub const MIN_RENDEMENT: f64 = 5.0;
    /// Garde-fou de durée : 2 × Rapide + 15 min.
    pub fn duration_cap(fast_seconds: f64) -> f64 {
        2.0 * fast_seconds + 900.0
    }
}

pub mod compromise {
    /// Le Compromis paie au plus 20 € par heure gagnée face à Éco.
    pub const MAX_PRICE_PER_HOUR_SAVED: f64 = 20.0;
}

pub mod extremiling {
    pub const VALUE_OF_TIME: f64 = 5.0;
}

/// `rendement` : euros gagnés par heure perdue face à une référence (`None` si pas plus lent).
pub fn rendement(ref_euros: f64, ref_seconds: f64, euros: f64, seconds: f64) -> Option<f64> {
    let hours = (seconds - ref_seconds) / 3600.0;
    if !(hours > 1.0 / 60.0) || !ref_euros.is_finite() || !euros.is_finite() {
        return None;
    }
    Some((ref_euros - euros) / hours)
}

/// `generalized` : argent + valeur du temps × heures.
pub fn generalized(euros: f64, seconds: f64, value_of_time: f64) -> f64 {
    euros + value_of_time * seconds / 3600.0
}
