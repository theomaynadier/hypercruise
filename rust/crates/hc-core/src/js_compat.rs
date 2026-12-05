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
        toll_quote: quote_from(&v["tollQuote"]),
        guidance_policy: v["guidancePolicy"].as_i64().unwrap_or(0) as i32,
        traffic: v["traffic"].is_object().then(|| crate::route::TrafficEffect {
            extra_liters: opt_num(&v["traffic"]["extraLiters"]),
            closed_ahead: b(&v["traffic"]["closedAhead"]),
            delay_seconds: opt_num(&v["traffic"]["delaySeconds"]),
            base_seconds: opt_num(&v["traffic"]["baseSeconds"]),
            ..Default::default()
        }),
    }
}

/// Profil JS (`{...HC.defaults, ...options}`) → `Profile`.
pub fn profile_from(v: &Value) -> crate::profile::Profile {
    let d = crate::profile::Profile::default();
    let f = |k: &str, dv: f64| opt_num(&v[k]).unwrap_or(dv);
    let bo = |k: &str, dv: bool| v[k].as_bool().unwrap_or(dv);
    crate::profile::Profile {
        name: v["name"].as_str().map_or(d.name.clone(), str::to_string),
        base: f("base", d.base),
        price: f("price", d.price),
        toll_class: f("tollClass", d.toll_class),
        voice: bo("voice", d.voice),
        no_tolls: bo("noTolls", d.no_tolls),
        mass: f("mass", d.mass),
        calibration_mass: f("calibrationMass", d.calibration_mass),
        fuel_energy: f("fuelEnergy", d.fuel_energy),
        crr: f("crr", d.crr),
        cd_a: f("cdA", d.cd_a),
        air_density: f("airDensity", d.air_density),
        aux_power: f("auxPower", d.aux_power),
        idle_rate: f("idleRate", d.idle_rate),
        urban_stops: f("urbanStops", d.urban_stops),
        low_speed_loss: f("lowSpeedLoss", d.low_speed_loss),
        engine_power: f("enginePower", d.engine_power),
        drive_efficiency: f("driveEfficiency", d.drive_efficiency),
        high_load_loss: f("highLoadLoss", d.high_load_loss),
        heading_up: bo("headingUp", d.heading_up),
        no_highways: bo("noHighways", d.no_highways),
        force_main_axes: bo("forceMainAxes", d.force_main_axes),
        extreme: bo("extreme", d.extreme),
        flat_priority: f("flatPriority", d.flat_priority),
        urban_priority: f("urbanPriority", d.urban_priority),
        small_priority: f("smallPriority", d.small_priority),
    }
}

/// `route.tollQuote` (champs lus par le métier : statut, complétude, montant, raison).
pub fn quote_from(v: &Value) -> Option<crate::tolls::TollQuote> {
    if !v.is_object() || v.get("$undef").is_some() {
        return None;
    }
    let status: &'static str = match v["status"].as_str() {
        Some("priced") => "priced",
        Some("no-mapped-toll") => "no-mapped-toll",
        _ => "unknown",
    };
    Some(crate::tolls::TollQuote {
        status,
        complete: b(&v["complete"]),
        euros: v["euros"].as_f64(),
        cents: v["cents"].as_f64(),
        reason: v["reason"].as_str().map(str::to_string),
        version: s(&v["version"]),
        vehicle_class: v["vehicleClass"].as_i64().unwrap_or(1) as i32,
        source: s(&v["source"]),
        time_dependent: b(&v["timeDependent"]),
        estimate: b(&v["estimate"]),
        ..crate::tolls::TollQuote::default()
    })
}
