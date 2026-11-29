//! Comportements de JavaScript à reproduire exactement.

/// `Math.round` : arrondi vers +∞ pour les demi-entiers (`floor(x + 0.5)`, sauf cas limites).
pub fn round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `Number.prototype.toString()` (et donc `JSON.stringify` d'un nombre fini).
pub fn number_to_string(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if (1e-6..1e21).contains(&a) {
        let s = format!("{v}");
        return s;
    }
    // Notation exponentielle JS : « 1e+21 », « 1.5e-7 ».
    let s = format!("{v:e}");
    let (mant, exp) = s.split_once('e').expect("format {:e}");
    let e: i32 = exp.parse().expect("exposant");
    format!("{mant}e{}{}", if e >= 0 { "+" } else { "-" }, e.abs())
}

/// Comparateur JS enchaîné `a || b || c` : la première différence non nulle et non NaN décide.
pub fn chain(diffs: &[f64]) -> std::cmp::Ordering {
    for &d in diffs {
        if d != 0.0 && !d.is_nan() {
            return if d < 0.0 { std::cmp::Ordering::Less } else { std::cmp::Ordering::Greater };
        }
    }
    std::cmp::Ordering::Equal
}

/// Clé de tri des chaînes JS (`<` sur des chaînes compare les unités UTF-16).
pub fn utf16_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nombres_comme_js() {
        assert_eq!(number_to_string(1300.0), "1300");
        assert_eq!(number_to_string(3.5), "3.5");
        assert_eq!(number_to_string(0.1 + 0.2), "0.30000000000000004");
        assert_eq!(number_to_string(1e21), "1e+21");
        assert_eq!(number_to_string(1.5e-7), "1.5e-7");
        assert_eq!(number_to_string(-0.0), "0");
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(-0.4), -0.0);
    }
}
