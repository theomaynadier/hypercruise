//! Moteur de trafic : mêmes résultats que `traffic-engine.js` sur un cas synthétique
//! (régénérer avec `node rust/oracle/js/traffic.cjs > crates/hc-core/tests/data/traffic-oracle.json`).

use hc_core::geo::Geometry;
use hc_core::profile::Profile;
use hc_core::route::{RoadSegment, Route};
use hc_core::traffic::{self, Observation};
use serde_json::Value;

fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0), "{what}: rust {a} ≠ js {b}");
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("nombre attendu : {v}"))
}

fn load() -> (Route, Vec<Observation>, Value, f64) {
    let o: Value = serde_json::from_str(include_str!("data/traffic-oracle.json")).unwrap();
    let coords: Vec<[f64; 2]> = o["coords"].as_array().unwrap().iter().map(|p| [num(&p[0]), num(&p[1])]).collect();
    let mut r = Route { geom: Geometry::new(coords), ..Default::default() };
    r.roads.segments = o["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| RoadSegment { from: num(&s["from"]), to: num(&s["to"]), base_seconds: num(&s["baseSeconds"]), ..Default::default() })
        .collect();
    r.seconds = num(&o["seconds"]);
    r.original_seconds = r.seconds;
    let obs = o["feats"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let p = &f["properties"];
            Observation {
                line: f["geometry"]["coordinates"].as_array().unwrap().iter().map(|q| [num(&q[1]), num(&q[0])]).collect(),
                observed_at: num(&p["observedAt"]),
                confidence: num(&p["confidence"]),
                current_speed: p["currentSpeed"].as_f64(),
                free_flow_speed: p["freeFlowSpeed"].as_f64(),
                speed_ratio: p["speedRatio"].as_f64(),
                road_closure: p["roadClosure"].as_bool().unwrap_or(false),
            }
        })
        .collect();
    let now = num(&o["now"]);
    (r, obs, o, now)
}

fn check(t: &hc_core::route::TrafficEffect, js: &Value, what: &str) {
    close(t.delay_seconds.unwrap(), num(&js["delaySeconds"]), &format!("{what} delay"));
    close(t.extra_liters.unwrap(), num(&js["extraLiters"]), &format!("{what} liters"));
    close(t.remaining_seconds, num(&js["remainingSeconds"]), &format!("{what} remaining"));
    close(t.coverage, num(&js["coverage"]), &format!("{what} coverage"));
    close(t.observed_km, num(&js["observedKm"]), &format!("{what} observedKm"));
    close(t.uncertain_km, num(&js["uncertainKm"]), &format!("{what} uncertainKm"));
    assert_eq!(t.closed_ahead, js["closedAhead"].as_bool().unwrap(), "{what} closedAhead");
    let secs = js["sections"].as_array().unwrap();
    assert_eq!(t.sections.len(), secs.len(), "{what} nombre de tronçons");
    for (a, b) in t.sections.iter().zip(secs) {
        close(a.from, num(&b["from"]), "from");
        close(a.to, num(&b["to"]), "to");
        close(a.delay_seconds, num(&b["delaySeconds"]), "section delay");
        close(a.extra_liters, num(&b["extraLiters"]), "section liters");
        close(a.arrival_seconds, num(&b["arrivalSeconds"]), "arrival");
        assert_eq!(a.closed, b["closed"].as_bool().unwrap_or(false));
    }
}

#[test]
fn estimate_matches_js() {
    let (r, obs, o, now) = load();
    let p = Profile::default();
    check(&traffic::estimate(&r, &obs, &p, now, 0.0), &o["estimate"], "départ");
    check(&traffic::estimate(&r, &obs, &p, now, 2500.0), &o["estimate_at_2500"], "à 2500 m");
}

#[test]
fn apply_avoid_sample_match_js() {
    let (mut r, obs, o, now) = load();
    let routes_sample = {
        let (r0, ..) = load();
        traffic::sample(&[&r0], 0.0, 12)
    };
    let js_sample = o["sample"].as_array().unwrap();
    assert_eq!(routes_sample.len(), js_sample.len());
    traffic::apply(&mut r, &obs, &Profile::default(), now);
    close(r.seconds, num(&o["applied_seconds"]), "durée appliquée");
    let avoid = traffic::avoid(&r);
    let js_avoid: Vec<&str> = o["avoid"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(avoid.len(), js_avoid.len());
    for (a, b) in avoid.iter().zip(&js_avoid) {
        let (a, b): (Vec<f64>, Vec<f64>) =
            (a.split(',').map(|x| x.parse().unwrap()).collect(), b.split(',').map(|x| x.parse().unwrap()).collect());
        for k in 0..3 {
            close(a[k], b[k], "point à éviter");
        }
    }
}
