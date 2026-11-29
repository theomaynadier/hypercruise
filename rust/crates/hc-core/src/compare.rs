//! Comparaison tolérante d'une valeur Rust sérialisée avec un objet JS enregistré (tests de parité).
//! Les nombres sont comparés à 1e-9 près en relatif (sin/cos de V8 ≠ fdlibm au dernier bit) ;
//! les clés absentes côté Rust sont ignorées, `null` (ou `false`) côté Rust vaut `undefined` côté JS.

use serde_json::Value;

fn js_num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::Object(o) => match o.get("$num")?.as_str()? {
            "NaN" => Some(f64::NAN),
            "Infinity" => Some(f64::INFINITY),
            _ => Some(f64::NEG_INFINITY),
        },
        _ => None,
    }
}

fn close(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan()) || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1e-6)
}

/// Premier écart (chemin, Rust, JS), ou `None`.
pub fn diff(rust: &Value, js: &Value, path: &str) -> Option<String> {
    let undef = |v: &Value| v.is_null() || v.get("$undef").is_some();
    match (rust, js) {
        (Value::Null, j) if undef(j) => None,
        // Booléen optionnel absent en JS (falsy) : faux côté Rust.
        (Value::Bool(false), j) if undef(j) => None,
        (Value::Number(_), _) | (_, Value::Number(_)) | (_, Value::Object(_)) if js_num(rust).is_some() && js_num(js).is_some() => {
            let (a, b) = (js_num(rust).unwrap(), js_num(js).unwrap());
            (!close(a, b)).then(|| format!("{path} : rust={a} js={b}"))
        }
        (Value::Object(r), Value::Object(j)) => {
            for (k, rv) in r {
                let jv = j.get(k).unwrap_or(&Value::Null);
                if let Some(d) = diff(rv, jv, &format!("{path}.{k}")) {
                    return Some(d);
                }
            }
            None
        }
        (Value::Array(r), Value::Array(j)) => {
            if r.len() != j.len() {
                return Some(format!("{path} : longueur rust={} js={}", r.len(), j.len()));
            }
            r.iter().zip(j).enumerate().find_map(|(i, (a, b))| diff(a, b, &format!("{path}[{i}]")))
        }
        (a, b) if a == b => None,
        (a, b) => Some(format!("{path} : rust={} js={}", short(a), short(b))),
    }
}

fn short(v: &Value) -> String {
    v.to_string().chars().take(160).collect()
}
