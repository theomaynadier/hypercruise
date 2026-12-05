//! Construction d'un trajet à partir de la réponse GeoJSON de BRouter
//! (`HCLocalPlanner.route`, `local-planner.js`) et présentation des consignes
//! (`HCNavPolicy.apply`, `nav-policy.js`).

use crate::costs::{VERSION, rules};
use crate::geo::{self, Geometry, LatLon, m};
use crate::profile::Profile;
use crate::route::*;
use crate::speed_limit;
use crate::tolls::{QuoteOptions, quote};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}
re!(HIGHWAY, r"(?:^| )highway=([^ ]+)");
re!(FAST, r"^(motorway|trunk)(?:_link)?$");
re!(MOTORROAD, r"(?:^| )motorroad=yes(?: |$)");
re!(URBAN, r"^(residential|living_street)$");
re!(ROUGH, r"^(track|path|footway|cycleway|steps|bridleway)$");
re!(TOLL_YES, r"(?:^| )toll=yes(?: |$)");
re!(BOOTH, r"barrier=toll_booth|highway=toll_gantry");
re!(SIGNALS, r"highway=traffic_signals|crossing=traffic_signals");
re!(REF, r"(?:^| )ref=([^ ]+)");
re!(LANES_THROUGH, r"(?:^| )lanes=(?:2|3|4|5|6)(?: |$)");
re!(TOLL_TAG, r"(?:^| )toll=([^ ]+)");
re!(LANES_NARROW, r"(?:^| )lanes=(?:1|1\.5)(?: |$)");
re!(ONEWAY, r"(?:^| )oneway=(?:yes|true|1|-1|reversible)(?: |$)");
re!(MAXSPEED, r"(?:^| )maxspeed=(\d+)");

/// `Number(x)` de JS sur une chaîne (vide → 0, invalide → NaN).
pub fn js_number(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.0;
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if t.chars().any(|c| c.is_ascii_alphabetic() && c != 'e' && c != 'E') {
        return f64::NAN;
    }
    t.parse().unwrap_or(f64::NAN)
}

fn vnum(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => js_number(s),
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}

const WORDS: [(i64, &str); 15] = [
    (1, "Continue tout droit"),
    (2, "Tourne à gauche"),
    (3, "Tourne légèrement à gauche"),
    (4, "Tourne franchement à gauche"),
    (5, "Tourne à droite"),
    (6, "Tourne légèrement à droite"),
    (7, "Tourne franchement à droite"),
    (8, "Garde la gauche"),
    (9, "Garde la droite"),
    (10, "Fais demi-tour"),
    (11, "Fais demi-tour"),
    (13, "Prends le rond-point"),
    (14, "Prends le rond-point"),
    (17, "Prends la sortie à gauche"),
    (18, "Prends la sortie à droite"),
];
const TYPES: [(i64, i32); 15] = [
    (1, 8),
    (2, 15),
    (3, 14),
    (4, 16),
    (5, 10),
    (6, 9),
    (7, 11),
    (8, 24),
    (9, 23),
    (10, 12),
    (11, 13),
    (13, 26),
    (14, 27),
    (17, 21),
    (18, 20),
];

fn err<T>(m: &str) -> Result<T, String> {
    Err(m.to_string())
}

/// `route(data, label, p, mode, seconds)`.
pub fn route(data: &Value, label: &str, p: &Profile, mode: &str, seconds: Option<f64>) -> Result<Route, String> {
    let feature = data["features"].as_array().and_then(|f| f.iter().find(|x| x["geometry"]["type"] == "LineString"));
    let prop = feature.map(|f| &f["properties"]);
    let raw_v = feature.and_then(|f| f["geometry"]["coordinates"].as_array());
    let incomplete = "Géométrie ou altitude locale incomplète";
    let Some(raw_v) = raw_v else { return err(incomplete) };
    let prop = prop.unwrap();
    let raw: Vec<[f64; 3]> = raw_v
        .iter()
        .map(|q| {
            let g = |i: usize| q.get(i).map_or(f64::NAN, |x| x.as_f64().unwrap_or(f64::NAN));
            [g(0), g(1), g(2)]
        })
        .collect();
    if raw.len() < 2 || raw.iter().any(|q| !q[0].is_finite() || !q[1].is_finite()) {
        return err(incomplete);
    }
    let missing = raw.iter().filter(|q| !q[2].is_finite()).count();
    let limit = 50usize.min(2usize.max((raw.len() as f64 * 0.02).floor() as usize));
    if missing > limit || missing == raw.len() {
        return err(incomplete);
    }
    let ll = |q: &[f64; 3]| -> LatLon { [q[1], q[0]] };
    let mut heights: Vec<f64> = raw.iter().map(|q| q[2]).collect();
    let mut i = 0;
    while i < raw.len() {
        if heights[i].is_finite() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < raw.len() && !heights[j].is_finite() {
            j += 1;
        }
        let a = i.saturating_sub(1);
        let b = (raw.len() - 1).min(j);
        let mut gap = 0.0;
        for k in a + 1..=b {
            gap += geo::distance(ll(&raw[k - 1]), ll(&raw[k]));
        }
        if gap > 100.0 {
            return err(incomplete);
        }
        let left = if i > 0 { heights[i - 1] } else { heights.get(j).copied().unwrap_or(f64::NAN) };
        let right = if j < raw.len() { heights[j] } else { left };
        let mut d = 0.0;
        for k in i..j {
            if k > a {
                d += geo::distance(ll(&raw[k - 1]), ll(&raw[k]));
            }
            heights[k] = left + (right - left) * if gap != 0.0 { d / gap } else { 0.0 };
        }
        i = j;
    }
    let coordinates: Vec<LatLon> = raw.iter().map(ll).collect();
    let cumulative = geo::cumulative(&coordinates);
    let km = vnum(&prop["track-length"]) / 1000.0;
    let liters = vnum(&prop["total-energy"]) / 36e6;
    if !(km > 0.0) || !(liters >= 0.0) {
        return err("Estimation locale invalide");
    }
    let messages: Vec<Vec<String>> = prop["messages"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| r.as_array().map(|c| c.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect()).unwrap_or_default())
                .collect()
        })
        .unwrap_or_default();
    let header: &[String] = messages.first().map_or(&[], Vec::as_slice);
    let col = |row: &Vec<String>, name: &str| -> Option<String> { header.iter().position(|h| h == name).and_then(|i| row.get(i).cloned()) };
    let (mut distance, mut urban_km, mut small_km, mut rough_km) = (0.0, 0.0, 0.0, 0.0);
    let (mut toll, mut expressway) = (false, false);
    let (mut signals, mut stops) = (0u32, 0u32);
    let mut segments: Vec<RoadSegment> = Vec::new();
    let mut classes: Vec<(String, f64)> = Vec::new();
    let mut toll_events: Vec<TollEvent> = Vec::new();
    let (mut previous_time, mut previous_energy) = (0.0, 0.0);
    for row in messages.iter().skip(1) {
        let tags = col(row, "WayTags").unwrap_or_default();
        let node = col(row, "NodeTags").unwrap_or_default();
        let highway = HIGHWAY.captures(&tags).map_or("unknown".to_string(), |c| c[1].to_string());
        let length = col(row, "Distance").map_or(f64::NAN, |d| js_number(&d)) / 1000.0;
        if !length.is_finite() || length < 0.0 {
            return err("Attributs locaux incomplets");
        }
        let fast = FAST.is_match(&highway) || MOTORROAD.is_match(&tags);
        let urban = URBAN.is_match(&highway);
        let rough = ROUGH.is_match(&highway);
        let booth = BOOTH.is_match(&node);
        let paid = TOLL_YES.is_match(&tags) || booth;
        match classes.iter_mut().find(|(k, _)| *k == highway) {
            Some((_, v)) => *v += length,
            None => classes.push((highway.clone(), 0.0 + length)),
        }
        urban_km += if urban { length } else { 0.0 };
        small_km += if highway == "unclassified" || highway == "service" { length } else { 0.0 };
        rough_km += if rough { length } else { 0.0 };
        expressway |= fast;
        toll |= paid;
        if booth {
            let point = [
                col(row, "Latitude").map_or(f64::NAN, |x| js_number(&x)) / 1e6,
                col(row, "Longitude").map_or(f64::NAN, |x| js_number(&x)) / 1e6,
            ];
            let (mut best, mut idx) = (f64::INFINITY, 0usize);
            for (j, c) in coordinates.iter().enumerate() {
                let d = geo::distance(point, *c);
                if d < best {
                    best = d;
                    idx = j;
                }
            }
            toll_events.push(TollEvent { distance: cumulative[idx], point });
        }
        signals += SIGNALS.is_match(&node) as u32;
        stops += node.contains("highway=stop") as u32;
        let t = col(row, "Time").map_or(f64::NAN, |x| js_number(&x));
        let energy = col(row, "Energy").map_or(f64::NAN, |x| js_number(&x));
        segments.push(RoadSegment {
            base_seconds: if t.is_finite() { (t - previous_time).max(0.0) } else { 0.0 },
            base_liters: if energy.is_finite() { (energy - previous_energy).max(0.0) / 36e6 } else { 0.0 },
            from: distance,
            to: distance + length * 1000.0,
            km: length,
            road_class: highway.strip_suffix("_link").unwrap_or(&highway).to_string(),
            road_ref: REF.captures(&tags).map_or(String::new(), |c| c[1].to_string()),
            through: LANES_THROUGH.is_match(&tags),
            toll_tag: TOLL_TAG.captures(&tags).map(|c| c[1].to_string()),
            urban,
            toll: paid,
            expressway: fast,
            rough,
            narrow: LANES_NARROW.is_match(&tags) && !ONEWAY.is_match(&tags) && !highway.starts_with("motorway"),
            limit: MAXSPEED.captures(&tags).map_or(0.0, |c| {
                let v = js_number(&c[1]);
                if v == 0.0 || v.is_nan() { 0.0 } else { v }
            }),
        });
        distance += length * 1000.0;
        if t.is_finite() {
            previous_time = t;
        }
        if energy.is_finite() {
            previous_energy = energy;
        }
    }
    if (distance / 1000.0 - km).abs() > (0.3f64).max(km * 0.03) {
        return err("Tracé local non vérifié sur toute sa longueur");
    }
    let samples: Vec<ElevationSample> = (0..raw.len()).map(|i| ElevationSample { distance: cumulative[i], height: heights[i] }).collect();
    let mut descent = 0.0;
    for i in 1..raw.len() {
        descent += (heights[i - 1] - heights[i]).max(0.0);
    }
    let mut steps = vec![Step { begin: 0, end: 0, kind: 8, instruction: "Suis le tracé.".into(), ..Step::default() }];
    for h in prop["voicehints"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
        let idx = h[0].as_f64().unwrap_or(-1.0);
        if idx >= 0.0 && (idx as usize) < coordinates.len() {
            let code = h[1].as_i64().unwrap_or(0);
            let mut instruction = WORDS.iter().find(|w| w.0 == code).map_or("Continue sur le tracé", |w| w.1).to_string();
            let exit_v = h[2].as_f64().unwrap_or(0.0);
            let rb = code == 13 || code == 14;
            if rb && exit_v != 0.0 {
                instruction += &format!(", sortie {}", crate::js::number_to_string(exit_v.abs()));
            }
            let angle = h[4].as_f64();
            steps.push(Step {
                begin: idx as usize,
                end: idx as usize,
                kind: TYPES.iter().find(|t| t.0 == code).map_or(8, |t| t.1),
                instruction: instruction + ".",
                length: Some(vnum(&h[3]) / 1000.0),
                turn_angle: angle.filter(|a| a.is_finite()),
                exit: if rb && exit_v.fract() == 0.0 && h[2].is_number() { Some(exit_v.abs() as i64) } else { None },
                ..Step::default()
            });
        }
    }
    steps.push(Step {
        begin: coordinates.len() - 1,
        end: coordinates.len() - 1,
        kind: 4,
        instruction: "Tu es à destination.".into(),
        ..Step::default()
    });
    steps.sort_by_key(|s| s.begin);
    let total_time = vnum(&prop["total-time"]);
    let secs = seconds.filter(|s| *s != 0.0 && !s.is_nan()).unwrap_or(total_time);
    if !secs.is_finite() || secs <= 0.0 {
        return err("Durée du trajet inconnue");
    }
    let mut plan = rules(p);
    plan.extreme = mode == "extreme";
    plan.habitual = mode == "reference";
    plan.cruise = if mode == "compromise" || mode == "reference" {
        130.0
    } else if p.extreme {
        70.0
    } else {
        110.0
    };
    let speed_limits = speed_limit::segments(&raw, &cumulative, &messages);
    let mut r = Route {
        toll_events,
        speed_limits,
        label: label.to_string(),
        mode: mode.to_string(),
        geom: Geometry::with_cumulative(coordinates, cumulative),
        km,
        seconds: secs,
        original_seconds: secs,
        steps,
        toll,
        highway: expressway,
        ferry: false,
        model_version: VERSION,
        plan,
        roads: Roads {
            status: "ready".into(),
            version: VERSION,
            segments,
            km,
            urban_km,
            small_km,
            rough_km,
            toll,
            expressway,
            urban_known: true,
        },
        elevation: Elevation {
            status: "ready".into(),
            interpolated_samples: missing,
            version: VERSION,
            samples,
            ascent: vnum(&prop["filtered ascend"]),
            descent,
            min: heights.iter().fold(f64::INFINITY, |a, b| a.min(*b)),
            max: heights.iter().fold(f64::NEG_INFINITY, |a, b| a.max(*b)),
            source: "Altitudes RD5 · D+ affiché BRouter".into(),
        },
        native_fuel: NativeFuel { liters, physical_key: p.physical_key(), version: VERSION },
        diagnostic: Diagnostic {
            classes,
            signals,
            stops,
            modeled_ascent: vnum(&prop["modeled-ascent"]),
            displayed_ascent: vnum(&prop["filtered ascend"]),
        },
        toll_quote: None,
        guidance_policy: 0,
        traffic: None,
    };
    if mode == "extreme" && ((p.no_highways && r.roads.segments.iter().any(|s| s.road_class == "motorway")) || (p.no_tolls && toll)) {
        return err("Extremiling rejeté : voie rapide ou péage interdit");
    }
    r.toll_quote = Some(quote(&r, &QuoteOptions { vehicle_class: p.vehicle_class(), ..QuoteOptions::default() }));
    apply_guidance(&mut r);
    Ok(r)
}

// ---------------------------------------------------------------- nav-policy

const ORDINARY: [i32; 6] = [9, 10, 11, 14, 15, 16];

/// `classify(angle)`.
pub fn classify(angle: Option<f64>) -> Option<i32> {
    let angle = angle.filter(|a| a.is_finite() && a.abs() <= 180.0)?;
    let a = angle.abs();
    Some(if a < 18.0 {
        8
    } else if a < 45.0 {
        if angle > 0.0 { 9 } else { 14 }
    } else if a < 125.0 {
        if angle > 0.0 { 10 } else { 15 }
    } else if a < 165.0 {
        if angle > 0.0 { 11 } else { 16 }
    } else if angle > 0.0 {
        12
    } else {
        13
    })
}

/// `HC.bearing(a, b)`.
pub fn bearing(a: LatLon, b: LatLon) -> f64 {
    let rad = std::f64::consts::PI / 180.0;
    let (p1, p2, dl) = (a[0] * rad, b[0] * rad, (b[1] - a[1]) * rad);
    (m::atan2(m::sin(dl) * m::cos(p2), m::cos(p1) * m::sin(p2) - m::sin(p1) * m::cos(p2) * m::cos(dl)) / rad + 360.0) % 360.0
}

/// `HC.angleDelta(a, b)`.
pub fn angle_delta(a: f64, b: f64) -> f64 {
    ((b - a + 540.0) % 360.0) - 180.0
}

fn geometry_angle(route: &Route, step: &Step, index: usize) -> Option<f64> {
    let c = &route.geom.cumulative;
    let d = *c.get(step.begin)?;
    let total = *c.last()?;
    if !d.is_finite() || total == 0.0 {
        return None;
    }
    let mut before = (18.0f64).min(d);
    let mut after = (18.0f64).min(total - d);
    for i in (0..index).rev() {
        let gap = d - c[route.steps[i].begin];
        if gap > 1.0 {
            before = before.min(gap * 0.45);
            break;
        }
    }
    for i in index + 1..route.steps.len() {
        let gap = c[route.steps[i].begin] - d;
        if gap > 1.0 {
            after = after.min(gap * 0.45);
            break;
        }
    }
    if before < 2.0 || after < 2.0 {
        return None;
    }
    let (a, b, e) = (route.geom.point_at(d - before), route.geom.point_at(d), route.geom.point_at(d + after));
    if geo::distance(a, b) < 1.0 || geo::distance(b, e) < 1.0 {
        return None;
    }
    Some(angle_delta(bearing(a, b), bearing(b, e)))
}

/// `HCNavPolicy.apply(route)` : consignes reclassées d'après l'angle réel.
pub fn apply_guidance(route: &mut Route) {
    if route.guidance_policy == 1 {
        return;
    }
    let text = |t: i32| match t {
        8 => Some("Continue tout droit"),
        9 => Some("Tourne légèrement à droite"),
        10 => Some("Tourne à droite"),
        11 => Some("Tourne franchement à droite"),
        14 => Some("Tourne légèrement à gauche"),
        15 => Some("Tourne à gauche"),
        16 => Some("Tourne franchement à gauche"),
        _ => None,
    };
    let mut out = Vec::with_capacity(route.steps.len());
    for (index, step) in route.steps.iter().enumerate() {
        let source_type = step.source_type.unwrap_or(step.kind);
        if !ORDINARY.contains(&source_type) {
            out.push(step.clone());
            continue;
        }
        let native = step.turn_angle;
        let angle = match native {
            Some(a) if a.is_finite() && a.abs() <= 180.0 => Some(a),
            _ => geometry_angle(route, step, index),
        };
        let Some(kind) = classify(angle) else {
            out.push(step.clone());
            continue;
        };
        let instruction = text(kind)
            .map_or_else(|| if kind == 12 || kind == 13 { "Fais demi-tour".to_string() } else { step.instruction.clone() }, str::to_string);
        out.push(Step {
            source_type: Some(source_type),
            source_instruction: Some(step.source_instruction.clone().unwrap_or_else(|| step.instruction.clone())),
            kind,
            instruction: instruction + ".",
            guidance_angle: angle,
            ..step.clone()
        });
    }
    route.steps = out;
    route.guidance_policy = 1;
}
