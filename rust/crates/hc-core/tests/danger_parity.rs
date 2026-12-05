//! Zones de danger : mêmes zones et mêmes libellés que `danger-zones.js` sur un trajet qui enfile des radars réels
//! (régénérer avec `node rust/oracle/js/danger.cjs > crates/hc-core/tests/data/danger-oracle.json`).

use hc_core::danger::{self, Notice};
use hc_core::geo::Geometry;
use hc_core::route::{RoadSegment, Route};
use serde_json::Value;

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

#[test]
fn zones_match_js() {
    let o: Value = serde_json::from_str(include_str!("data/danger-oracle.json")).unwrap();
    let coords: Vec<[f64; 2]> = o["coords"].as_array().unwrap().iter().map(|p| [num(&p[0]), num(&p[1])]).collect();
    let mut r = Route { geom: Geometry::new(coords), ..Default::default() };
    r.roads.segments = o["segments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| RoadSegment {
            from: num(&s["from"]),
            to: num(&s["to"]),
            road_class: s["roadClass"].as_str().unwrap().to_string(),
            urban: s["urban"].as_bool().unwrap(),
            ..Default::default()
        })
        .collect();
    let zones = danger::prepare(&r);
    let js = o["zones"].as_array().unwrap();
    assert_eq!(zones.len(), js.len(), "nombre de zones");
    for (z, j) in zones.iter().zip(js) {
        assert!((z.from - num(&j["from"])).abs() < 1e-6, "from {} ≠ {}", z.from, j["from"]);
        assert!((z.to - num(&j["to"])).abs() < 1e-6, "to {} ≠ {}", z.to, j["to"]);
        assert_eq!(z.approximate, j["approximate"].as_bool().unwrap());
        assert_eq!(z.speed, j["speed"].as_i64());
    }
    let labels: Vec<String> = [0.0, 120.0, 480.0, 1150.0, 2000.0, 2010.0]
        .iter()
        .map(|&m| danger::label(&Notice { active: m % 4.0 == 0.0, meters: m, approximate: false }))
        .collect();
    let js_labels: Vec<&str> = o["labels"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(labels, js_labels);
}
