//! Horloge (`Date.now()`, `performance.now()`), remplaçable pour les tests et le rejeu.

use std::cell::Cell;

thread_local! {
    static FIXED: Cell<Option<f64>> = const { Cell::new(None) };
}

/// Millisecondes depuis l'époque Unix (`Date.now()`).
pub fn now_ms() -> f64 {
    FIXED
        .with(|f| f.get())
        .unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64))
}

/// Fige l'horloge de ce fil (`None` : horloge système).
pub fn set_fixed(ms: Option<f64>) {
    FIXED.with(|f| f.set(ms));
}

/// Jours depuis 1970-01-01 → (année, mois 1-12, jour 1-31) (algorithme de H. Hinnant).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// (année, mois, jour) → jours depuis 1970-01-01.
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `Date.UTC(y, m - 1, d)` en millisecondes.
pub fn utc_ms(y: i64, m: u32, d: u32) -> f64 {
    days_from_civil(y, m, d) as f64 * 86_400_000.0
}

/// `new Date(ms).toISOString().slice(0, 10)`.
pub fn iso_date(ms: f64) -> String {
    let (y, m, d) = civil_from_days((ms / 86_400_000.0).floor() as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// `Date.parse("YYYY-MM-DDTHH:MM:SSZ")` pour les seules formes utilisées par le JS.
pub fn parse_iso_utc(s: &str) -> Option<f64> {
    let (date, time) = s.split_once('T').unwrap_or((s, "00:00:00Z"));
    let mut it = date.split('-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    let d: u32 = it.next()?.parse().ok()?;
    let t = time.trim_end_matches('Z');
    let mut tt = t.split(':');
    let h: f64 = tt.next().unwrap_or("0").parse().ok()?;
    let mi: f64 = tt.next().unwrap_or("0").parse().ok()?;
    let se: f64 = tt.next().unwrap_or("0").parse().ok()?;
    Some(utc_ms(y, m, d) + ((h * 60.0 + mi) * 60.0 + se) * 1000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendrier() {
        assert_eq!(iso_date(0.0), "1970-01-01");
        assert_eq!(iso_date(utc_ms(2026, 11, 29)), "2026-11-29");
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(parse_iso_utc("2026-06-01T10:00:00Z"), Some(utc_ms(2026, 6, 1) + 36e6));
    }
}
