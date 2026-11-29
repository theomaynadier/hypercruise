//! Rejoue une bande du moteur Java (`XRAY_TAPE`) sur le moteur Rust et compare les réponses.
//!
//!   cargo run -p hc-brouter --release --example replay_tape -- build/oracle-tape/pau-nay.jsonl [...]
//!
//! Les jobs que le Java n'a pas menés à terme (budget, délai, annulation) sont rejoués pour garder
//! l'état de la session, mais pas comparés.

use hc_brouter::router::local::{EngineFiles, LocalEngine};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn files() -> EngineFiles {
    let routing = root().join("app/assets/routing");
    let read = |n: &str| std::fs::read_to_string(routing.join(n)).unwrap();
    let mut profiles = HashMap::new();
    for p in ["hypercruise-306-thermal", "hypercruise-reference-temps"] {
        profiles.insert(p.to_string(), read(&format!("{p}.brf")));
    }
    EngineFiles { segments: root().join("data/maps/benchmark-data"), lookups: read("lookups.dat"), profiles, memory: 96 }
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok()))
}

/// Première différence entre deux GeoJSON BRouter (None si identiques).
fn diff_route(a: &Value, b: &Value) -> Option<String> {
    let pa = &a["features"][0]["properties"];
    let pb = &b["features"][0]["properties"];
    for k in ["track-length", "filtered ascend", "plain-ascend", "total-time", "total-energy", "cost", "thermal-curve-plan-points"] {
        if pa[k] != pb[k] {
            return Some(format!("{k}: java={} rust={}", pa[k], pb[k]));
        }
    }
    if let (Some(x), Some(y)) = (num(&pa["modeled-ascent"]), num(&pb["modeled-ascent"]))
        && (x - y).abs() > 1e-6 * x.abs().max(1.0)
    {
        return Some(format!("modeled-ascent: java={x} rust={y}"));
    }
    let (ca, cb) = (&a["features"][0]["geometry"]["coordinates"], &b["features"][0]["geometry"]["coordinates"]);
    let (la, lb) = (ca.as_array().map_or(0, Vec::len), cb.as_array().map_or(0, Vec::len));
    if la != lb {
        return Some(format!("points: java={la} rust={lb}"));
    }
    let same_nums = |x: &Value, y: &Value| match (x.as_array(), y.as_array()) {
        (Some(x), Some(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| num(p) == num(q)),
        _ => x == y,
    };
    for i in 0..la {
        if !same_nums(&ca[i], &cb[i]) {
            return Some(format!("point {i}: java={} rust={}", ca[i], cb[i]));
        }
    }
    let vh_same = match (pa["voicehints"].as_array(), pb["voicehints"].as_array()) {
        (Some(x), Some(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_nums(p, q)),
        _ => pa["voicehints"] == pb["voicehints"],
    };
    if !vh_same {
        return Some(format!(
            "voicehints: java={} rust={}",
            pa["voicehints"].to_string().chars().take(300).collect::<String>(),
            pb["voicehints"].to_string().chars().take(300).collect::<String>()
        ));
    }
    let (ma, mb) = (pa["messages"].as_array(), pb["messages"].as_array());
    if let (Some(ma), Some(mb)) = (ma, mb) {
        if ma.len() != mb.len() {
            return Some(format!("messages: java={} rust={}", ma.len(), mb.len()));
        }
        for i in 0..ma.len() {
            if ma[i] != mb[i] {
                return Some(format!("message {i}: java={} rust={}", ma[i], mb[i]));
            }
        }
    }
    if !same_nums(&pa["times"], &pb["times"]) {
        let (ta, tb) = (pa["times"].as_array(), pb["times"].as_array());
        if let (Some(ta), Some(tb)) = (ta, tb) {
            for i in 0..ta.len().min(tb.len()) {
                if num(&ta[i]) != num(&tb[i]) {
                    return Some(format!("time {i}: java={} rust={}", ta[i], tb[i]));
                }
            }
        }
        return Some("times".into());
    }
    let acc_same = match (pa["thermal-accounting"].as_object(), pb["thermal-accounting"].as_object()) {
        (Some(x), Some(y)) => x.len() == y.len() && x.iter().all(|(k, v)| num(v) == y.get(k).and_then(num)),
        (x, y) => x == y,
    };
    if !acc_same {
        return Some(format!("thermal-accounting: java={} rust={}", pa["thermal-accounting"], pb["thermal-accounting"]));
    }
    None
}

fn main() {
    let mut total = (0, 0, 0);
    // « trajet-extreme » réutilise les tracés gardés par « trajet » (begin avec `reuse`) : comme
    // l'outil xray, on rejoue les deux dans le même moteur, le plan normal d'abord.
    let mut paths: Vec<String> = std::env::args().skip(1).collect();
    paths.sort_by_key(|p| (p.replace("-extreme.jsonl", ".jsonl"), p.ends_with("-extreme.jsonl")));
    let mut engine = LocalEngine::new(files());
    engine.session_budget = false;
    for path in paths {
        if !path.ends_with("-extreme.jsonl") {
            engine = LocalEngine::new(files());
            engine.session_budget = false;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let (mut same, mut differ, mut skipped) = (0, 0, 0);
        for (n, line) in text.lines().enumerate() {
            let v: Value = serde_json::from_str(line).unwrap();
            let (kind, payload, expected) = (v["kind"].as_str().unwrap(), &v["payload"], &v["result"]);
            match kind {
                "localBegin" => {
                    engine.next_session_id = expected["session"].as_str().map(str::to_string);
                    engine.begin(payload).unwrap();
                }
                "localEnd" => {
                    let _ = engine.end(payload);
                }
                "localJob" => {
                    let t0 = std::time::Instant::now();
                    let got = engine.job(payload);
                    let ms = t0.elapsed().as_millis();
                    let tag = payload["tag"].as_str().unwrap_or("?");
                    let op = payload["op"].as_str().unwrap_or("?");
                    if expected["status"] != "ok" {
                        skipped += 1;
                        let names: Vec<String> = match &got {
                            Ok(g) => g["routes"]
                                .as_array()
                                .map(|r| r.iter().filter_map(|x| x["name"].as_str().map(str::to_string)).collect())
                                .unwrap_or_default(),
                            Err(_) => vec![],
                        };
                        engine.forget_routes(&names);
                        println!("  #{n} {op} {tag}: java={} (non comparé)", expected["status"]);
                        continue;
                    }
                    let got = match got {
                        Ok(g) => g,
                        Err(e) => {
                            differ += 1;
                            println!("  #{n} {op} {tag}: ERREUR rust {e}");
                            continue;
                        }
                    };
                    let mut problem = None;
                    if got["status"] != expected["status"] {
                        problem = Some(format!("status java={} rust={} ({})", expected["status"], got["status"], got["error"]));
                    } else {
                        let (ra, rb) = (expected["routes"].as_array().unwrap(), got["routes"].as_array().unwrap());
                        if ra.len() != rb.len() {
                            problem = Some(format!("routes java={} rust={}", ra.len(), rb.len()));
                        } else {
                            for (a, b) in ra.iter().zip(rb) {
                                if a["name"] != b["name"] {
                                    problem = Some(format!("nom java={} rust={}", a["name"], b["name"]));
                                    break;
                                }
                                if let Some(d) = diff_route(&a["data"], &b["data"]) {
                                    problem = Some(format!("{}: {d}", a["name"]));
                                    break;
                                }
                            }
                        }
                    }
                    match problem {
                        None => {
                            same += 1;
                            println!("  #{n} {op} {tag}: identique ({ms} ms, java {} ms)", expected["ms"]);
                        }
                        Some(p) => {
                            differ += 1;
                            println!("  #{n} {op} {tag}: DIFFÉRENT — {p}");
                        }
                    }
                }
                _ => {}
            }
        }
        println!("{path}: {same} identiques, {differ} différents, {skipped} non comparés");
        total.0 += same;
        total.1 += differ;
        total.2 += skipped;
    }
    println!("TOTAL : {} identiques, {} différents, {} non comparés", total.0, total.1, total.2);
}
