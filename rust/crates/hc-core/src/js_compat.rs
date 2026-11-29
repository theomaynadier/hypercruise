//! Conversion des objets JS (tels qu'enregistrés par `rust/oracle/js/record.cjs`) vers les
//! structures Rust : sert aux tests de parité, et au pont avec l'interface JS tant qu'elle existe.

use crate::geo::Geometry;
use crate::route::*;
use crate::speed_limit::SpeedSegment;
use serde_json::Value;

/// Nombre JS, avec le codage {"$num": "NaN" | "Infinity" | "-Infinity"} ; `undefined`/`null` → NaN.
pub fn num(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Object(o) => match o.get("$num").and_then(Value::as_str) {
            Some("Infinity") => f64::INFINITY,
            Some("-Infinity") => f64::NEG_INFINITY,
            _ => f64::NAN,
        },
        _ => f64::NAN,
    }
}

pub fn opt_num(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::Object(o) if o.contains_key("$undef") => None,
        other => Some(num(other)),
    }
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}

fn latlons(v: &Value) -> Vec<[f64; 2]> {
    v.as_array().map(|a| a.iter().map(|p| [num(&p[0]), num(&p[1])]).collect()).unwrap_or_default()
}

pub fn segment_from(v: &Value) -> RoadSegment {
    RoadSegment {
        base_seconds: num(&v["baseSeconds"]),
        base_liters: num(&v["baseLiters"]),
        from: num(&v["from"]),
        to: num(&v["to"]),
        km: num(&v["km"]),
        road_class: s(&v["roadClass"]),
        road_ref: s(&v["roadRef"]),
        through: b(&v["through"]),
        toll_tag: v["tollTag"].as_str().map(str::to_string),
        urban: b(&v["urban"]),
        toll: b(&v["toll"]),
        expressway: b(&v["expressway"]),
        rough: b(&v["rough"]),
        narrow: b(&v["narrow"]),
        limit: num(&v["limit"]),
    }
}

fn speed_from(v: &Value) -> SpeedSegment {
    let st = |k: &str| -> &'static str {
        match v[k].as_str() {
            Some("forward") => "forward",
            Some("backward") => "backward",
            Some("osm-rd5") => "osm-rd5",
            Some(x) => Box::leak(x.to_string().into_boxed_str()),
            None => "",
        }
    };
    SpeedSegment {
        from: num(&v["from"]),
        to: num(&v["to"]),
        value: v["value"].as_i64(),
        source: st("source"),
        direction: st("direction"),
        rule: v["rule"].as_str().map(str::to_string),
        reason: v["reason"].as_str().map(|r| &*Box::leak(r.to_string().into_boxed_str())),
        tunnel: b(&v["tunnel"]),
        comfort_cap: v["comfortCap"].as_f64(),
    }
}

/// Objet `route` du JS → `Route` (les champs ajoutés plus tard par d'autres modules sont ignorés).
pub fn route_from(v: &Value) -> Route {
    let coords = latlons(&v["coordinates"]);
    let cumulative: Vec<f64> = v["cumulative"].as_array().map(|a| a.iter().map(num).collect()).unwrap_or_default();
    let roads = &v["roads"];
    let el = &v["elevation"];
    let plan = &v["plan"];
    Route {
        toll_events: v["tollEvents"]
            .as_array()
            .map(|a| {
                a.iter().map(|e| TollEvent { distance: num(&e["distance"]), point: [num(&e["point"][0]), num(&e["point"][1])] }).collect()
            })
            .unwrap_or_default(),
        speed_limits: v["speedLimits"].as_array().map(|a| a.iter().map(speed_from).collect()).unwrap_or_default(),
        label: s(&v["label"]),
        mode: s(&v["mode"]),
        geom: Geometry::with_cumulative(coords, cumulative),
        km: num(&v["km"]),
        seconds: num(&v["seconds"]),
        original_seconds: num(&v["originalSeconds"]),
        steps: v["steps"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|st| Step {
                        begin: st["begin"].as_u64().unwrap_or(0) as usize,
                        end: st["end"].as_u64().unwrap_or(0) as usize,
                        kind: st["type"].as_i64().unwrap_or(0) as i32,
                        instruction: s(&st["instruction"]),
                        length: opt_num(&st["length"]),
                        turn_angle: st["turnAngle"].as_f64(),
                        exit: st["exit"].as_i64(),
                        source_type: st["sourceType"].as_i64().map(|x| x as i32),
                        source_instruction: st["sourceInstruction"].as_str().map(str::to_string),
                        guidance_angle: opt_num(&st["guidanceAngle"]),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        toll: b(&v["toll"]),
        highway: b(&v["highway"]),
        ferry: b(&v["ferry"]),
        model_version: v["modelVersion"].as_i64().unwrap_or(0) as i32,
        plan: Plan {
            extreme: b(&plan["extreme"]),
            no_highways: b(&plan["noHighways"]),
            no_tolls: b(&plan["noTolls"]),
            force_main_axes: b(&plan["forceMainAxes"]),
            cruise: num(&plan["cruise"]),
            key: s(&plan["key"]),
            habitual: b(&plan["habitual"]),
        },
        roads: Roads {
            status: s(&roads["status"]),
            version: roads["version"].as_i64().unwrap_or(0) as i32,
            segments: roads["segments"].as_array().map(|a| a.iter().map(segment_from).collect()).unwrap_or_default(),
            km: num(&roads["km"]),
            urban_km: num(&roads["urbanKm"]),
            small_km: num(&roads["smallKm"]),
            rough_km: num(&roads["roughKm"]),
            toll: b(&roads["toll"]),
            expressway: b(&roads["expressway"]),
            urban_known: b(&roads["urbanKnown"]),
        },
        elevation: Elevation {
            status: s(&el["status"]),
            interpolated_samples: el["interpolatedSamples"].as_u64().unwrap_or(0) as usize,
            version: el["version"].as_i64().unwrap_or(0) as i32,
            samples: el["samples"]
                .as_array()
                .map(|a| a.iter().map(|x| ElevationSample { distance: num(&x["distance"]), height: num(&x["height"]) }).collect())
                .unwrap_or_default(),
            ascent: num(&el["ascent"]),
            descent: num(&el["descent"]),
            min: num(&el["min"]),
            max: num(&el["max"]),
            source: s(&el["source"]),
        },
        native_fuel: NativeFuel {
            liters: num(&v["nativeFuel"]["liters"]),
            physical_key: s(&v["nativeFuel"]["physicalKey"]),
            version: v["nativeFuel"]["version"].as_i64().unwrap_or(0) as i32,
        },
        diagnostic: Diagnostic {
            classes: v["diagnostic"]["classes"]
                .as_object()
                .map(|o| o.iter().map(|(k, x)| (k.clone(), num(x))).collect())
                .unwrap_or_default(),
            signals: v["diagnostic"]["signals"].as_u64().unwrap_or(0) as u32,
            stops: v["diagnostic"]["stops"].as_u64().unwrap_or(0) as u32,
            modeled_ascent: num(&v["diagnostic"]["modeledAscent"]),
            displayed_ascent: num(&v["diagnostic"]["displayedAscent"]),
        },
        toll_quote: None,
        guidance_policy: v["guidancePolicy"].as_i64().unwrap_or(0) as i32,
    }
}
