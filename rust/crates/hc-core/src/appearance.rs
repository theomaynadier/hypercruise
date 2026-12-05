//! Cycle solaire local pour le thème jour / nuit (port de `appearance.js`) : présentation seulement,
//! aucune incidence sur le calcul d'itinéraire ou de consommation.

/// Altitude du soleil en degrés pour un instant (ms depuis l'époque Unix) et un lieu ; `None` si invalide.
pub fn sun_altitude(time_ms: f64, lat: f64, lon: f64) -> Option<f64> {
    if !time_ms.is_finite() || !lat.is_finite() || !lon.is_finite() || lat.abs() > 90.0 || lon.abs() > 180.0 {
        return None;
    }
    let rad = std::f64::consts::PI / 180.0;
    let d = time_ms / 864e5 + 2440587.5 - 2451545.0;
    let l = (280.46 + 0.9856474 * d) * rad;
    let g = (357.528 + 0.9856003 * d) * rad;
    let lambda = l + (1.915 * g.sin() + 0.02 * (2.0 * g).sin()) * rad;
    let eps = (23.439 - 0.0000004 * d) * rad;
    let ra = (eps.cos() * lambda.sin()).atan2(lambda.cos());
    let dec = (eps.sin() * lambda.sin()).asin();
    let hour = (280.46061837 + 360.98564736629 * d + lon) * rad - ra;
    Some(((lat * rad).sin() * dec.sin() + (lat * rad).cos() * dec.cos() * hour.cos()).asin() / rad)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Day,
    Night,
}

/// Vrai si l'interface doit être de nuit : mode forcé, tunnel (si activé), sinon soleil sous l'horizon (−0,833°).
/// Position ou heure inconnues en mode automatique : jour.
pub fn is_night(mode: Mode, time_ms: f64, lat: f64, lon: f64, tunnel: bool, tunnel_enabled: bool) -> bool {
    let solar_night = sun_altitude(time_ms, lat, lon).map(|a| a < -0.833);
    mode == Mode::Night || (tunnel_enabled && tunnel) || (mode != Mode::Day && solar_night == Some(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paris_noon_and_midnight() {
        // 2026-06-21 12:00 UTC et 00:00 UTC à Paris.
        let noon = 1_782_043_200_000.0;
        assert!(sun_altitude(noon, 48.85, 2.35).unwrap() > 50.0);
        assert!(sun_altitude(noon - 12.0 * 3.6e6, 48.85, 2.35).unwrap() < -10.0);
        assert!(!is_night(Mode::Auto, noon, 48.85, 2.35, false, true));
        assert!(is_night(Mode::Auto, noon - 12.0 * 3.6e6, 48.85, 2.35, false, true));
        assert!(is_night(Mode::Day, noon, 48.85, 2.35, true, true));
        assert!(!is_night(Mode::Day, noon, 48.85, 2.35, true, false));
    }
}
