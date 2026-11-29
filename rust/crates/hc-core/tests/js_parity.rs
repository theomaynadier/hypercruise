//! Parité avec le métier JS : rejoue les appels enregistrés par `rust/oracle/js/record.cjs`
//! (dossier build/oracle-js, hors git ; tests ignorés s'il est absent).

use hc_core::speed_limit;
use serde_json::Value;
use std::path::PathBuf;

fn oracle(name: &str) -> Vec<Value> {
    use std::io::Read;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../build/oracle-js");
    let plain = dir.join(format!("{name}.jsonl"));
    let gz = dir.join(format!("{name}.jsonl.gz"));
    let text = if let Ok(t) = std::fs::read_to_string(&plain) {
        t
    } else if let Ok(f) = std::fs::File::open(&gz) {
        let mut t = String::new();
        flate2::read::GzDecoder::new(f).read_to_string(&mut t).unwrap();
        t
    } else {
        eprintln!("{} absent : test ignoré", plain.display());
        return Vec::new();
    };
    text.lines().map(|l| serde_json::from_str(l).unwrap()).collect()
}

/// Décode le codage de record.cjs ({"$num":"NaN"}, {"$undef":1}).
fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap(),
        Value::Object(o) if o.contains_key("$num") => match o["$num"].as_str().unwrap() {
            "NaN" => f64::NAN,
            "Infinity" => f64::INFINITY,
            _ => f64::NEG_INFINITY,
        },
        _ => f64::NAN,
    }
}

fn same_f64(a: f64, b: f64) -> bool {
    a == b || (a.is_nan() && b.is_nan())
}

#[test]
fn speed_limit_segments() {
    let cases = oracle("HCSpeedLimit.segments");
    for (k, c) in cases.iter().enumerate() {
        let a = &c["args"];
        let raw: Vec<[f64; 3]> = a[0].as_array().unwrap().iter().map(|p| [num(&p[0]), num(&p[1]), num(&p[2])]).collect();
        let cumulative: Vec<f64> = a[1].as_array().unwrap().iter().map(num).collect();
        let messages: Vec<Vec<String>> = a[2]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r.as_array().unwrap().iter().map(|x| x.as_str().unwrap_or("").to_string()).collect())
            .collect();
        let got = speed_limit::segments(&raw, &cumulative, &messages);
        let want = c["result"].as_array().unwrap();
        assert_eq!(got.len(), want.len(), "cas {k} : nombre de tronçons");
        for (g, w) in got.iter().zip(want) {
            assert!(same_f64(g.from, num(&w["from"])) && same_f64(g.to, num(&w["to"])), "cas {k} : bornes");
            assert_eq!(g.value, w["value"].as_i64(), "cas {k} : valeur");
            assert_eq!(g.direction, w["direction"].as_str().unwrap());
            assert_eq!(g.rule.as_deref(), w.get("rule").and_then(Value::as_str));
            assert_eq!(g.reason, w.get("reason").and_then(Value::as_str));
            assert_eq!(g.tunnel, w["tunnel"].as_bool().unwrap());
            assert_eq!(g.comfort_cap, w["comfortCap"].as_f64());
        }
    }
    eprintln!("speed-limit.segments : {} cas identiques", cases.len());
}

#[test]
fn tolls_quote() {
    use hc_core::js_compat::route_from;
    use hc_core::tolls::{QuoteOptions, quote};
    let cases = oracle("HCTolls.quote");
    let mut checked = 0;
    for (k, c) in cases.iter().enumerate() {
        let Some(now) = c.get("now").and_then(Value::as_f64) else { continue };
        hc_core::clock::set_fixed(Some(now));
        let r = route_from(&c["args"][0]);
        let o = &c["args"][1];
        let opts = QuoteOptions {
            as_of: o["asOf"].as_str().map(str::to_string),
            vehicle_class: o["vehicleClass"].as_i64().unwrap_or(1) as i32,
            departure_time: o["departureTime"].as_f64(),
        };
        let got = quote(&r, &opts);
        let w = &c["result"];
        assert_eq!(got.status, w["status"].as_str().unwrap(), "cas {k} : statut ({:?} / {})", got.reason, w["reason"]);
        assert_eq!(got.complete, w["complete"].as_bool().unwrap(), "cas {k}");
        assert_eq!(got.euros, w["euros"].as_f64(), "cas {k} : euros");
        assert_eq!(got.reason.as_deref(), w["reason"].as_str(), "cas {k} : raison");
        let we = w["events"]
            .as_array()
            .map(|a| a.iter().map(|e| (e["key"].as_str().unwrap().to_string(), num(&e["distance"]))).collect::<Vec<_>>());
        let ge = got.events.as_ref().map(|a| a.iter().map(|e| (e.st.key.clone(), e.distance)).collect::<Vec<_>>());
        assert_eq!(ge, we, "cas {k} : gares");
        let wc = w["charges"]
            .as_array()
            .map(|a| a.iter().map(|e| (e["label"].as_str().unwrap().to_string(), num(&e["cents"]))).collect::<Vec<_>>());
        let gc = got.charges.as_ref().map(|a| a.iter().map(|e| (e.label.clone(), e.cents)).collect::<Vec<_>>());
        assert_eq!(gc, wc, "cas {k} : montants");
        checked += 1;
    }
    hc_core::clock::set_fixed(None);
    eprintln!("tolls.quote : {checked} devis identiques");
}
