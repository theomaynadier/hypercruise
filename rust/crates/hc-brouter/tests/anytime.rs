//! Mode « anytime » du moteur : rend le meilleur tracé trouvé quand le délai tombe, et reste proche de la recherche normale.
//! Utilise la bande `build/oracle-tape/montpellier-pau.jsonl` (hors git ; test ignoré si absente).

use hc_brouter::router::local::{EngineFiles, LocalEngine};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn engine() -> LocalEngine {
    let routing = root().join("app/assets/routing");
    let read = |n: &str| std::fs::read_to_string(routing.join(n)).unwrap();
    let mut profiles = HashMap::new();
    for p in ["hypercruise-306-thermal", "hypercruise-reference-temps"] {
        profiles.insert(p.to_string(), read(&format!("{p}.brf")));
    }
    let files = EngineFiles { segments: root().join("data/maps/benchmark-data"), lookups: read("lookups.dat"), profiles, memory: 96 };
    let mut e = LocalEngine::new(files);
    e.session_budget = false;
    e
}

fn tape() -> Option<Vec<Value>> {
    let text = std::fs::read_to_string(root().join("build/oracle-tape/montpellier-pau.jsonl")).ok()?;
    Some(text.lines().map(|l| serde_json::from_str(l).unwrap()).collect())
}

fn cost(r: &Value) -> f64 {
    let p = &r["routes"][0]["data"]["features"][0]["properties"];
    p["cost"].as_f64().or_else(|| p["cost"].as_str().and_then(|s| s.parse().ok())).unwrap()
}

fn job(e: &mut LocalEngine, tape: &[Value], tag: &str, patch: Value) -> Value {
    let entry = tape.iter().find(|v| v["kind"] == "localJob" && v["payload"]["tag"] == tag).expect("job de la bande");
    let mut payload = entry["payload"].clone();
    for (k, v) in patch.as_object().unwrap() {
        payload[k] = v.clone();
    }
    e.job(&payload).expect("job")
}

#[test]
fn anytime_stays_close_to_normal_search() {
    let Some(tape) = tape() else { return };
    let mut e = engine();
    e.next_session_id = tape[0]["result"]["session"].as_str().map(str::to_string);
    e.begin(&tape[0]["payload"]).unwrap();
    let normal = job(&mut e, &tape, "hc-balance", json!({}));
    assert_eq!(normal["status"], "ok");
    let any = job(&mut e, &tape, "hc-balance", json!({"anytime": true, "anytimeLevels": "2,1.5"}));
    assert_eq!(any["status"], "ok", "{any}");
    let (a, b) = (cost(&any), cost(&normal));
    assert!(a <= b * 1.03 + 1.0, "coût anytime {a} contre normal {b}");
    assert!(any["routes"][0]["anytime"]["reached"].as_u64().unwrap() >= 1);
}

#[test]
fn anytime_returns_best_so_far_at_the_deadline() {
    let Some(tape) = tape() else { return };
    let mut e = engine();
    e.next_session_id = tape[0]["result"]["session"].as_str().map(str::to_string);
    e.begin(&tape[0]["payload"]).unwrap();
    // Délai trop court pour la recherche exacte (≈ 16 s) : sans anytime, aucune route ; avec, le premier niveau.
    let short = json!({"maxMs": 4000});
    let plain = job(&mut e, &tape, "hc-freeFast", short.clone());
    assert_ne!(plain["status"], "ok", "la recherche normale ne devrait pas finir en 4 s");
    let any = job(&mut e, &tape, "hc-freeFast", json!({"maxMs": 4000, "anytime": true, "anytimeLevels": "3,2"}));
    assert_eq!(any["status"], "ok", "{any}");
    let a = &any["routes"][0]["anytime"];
    assert_eq!(a["complete"], false);
    assert!(a["reached"].as_u64().unwrap() >= 1);
}
