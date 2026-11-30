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

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() || v.get("$undef").is_some() { None } else { Some(num(v)) }
}

#[test]
fn costs() {
    use hc_core::costs;
    use hc_core::js_compat::{profile_from, route_from};
    let mut n = 0;
    for c in oracle("HC.rules") {
        let p = profile_from(&c["args"][0]);
        let r = costs::rules(&p);
        assert_eq!(r.key, c["result"]["key"].as_str().unwrap());
        assert_eq!(r.cruise, num(&c["result"]["cruise"]));
        n += 1;
    }
    for c in oracle("HC.allowed") {
        let (r, p) = (route_from(&c["args"][0]), profile_from(&c["args"][1]));
        assert_eq!(costs::allowed(&r, &p), c["result"].as_bool().unwrap(), "allowed");
        n += 1;
    }
    for c in oracle("HC.consumption") {
        let (r, p) = (route_from(&c["args"][0]), profile_from(&c["args"][1]));
        let g = costs::consumption(&r, &p);
        let w = &c["result"];
        assert_eq!(g.complete, w["complete"].as_bool().unwrap());
        assert!(same_f64(g.liters, num(&w["liters"])), "litres {} / {}", g.liters, w["liters"]);
        if g.complete {
            assert!(same_f64(g.cost, num(&w["cost"])) && same_f64(g.per100, num(&w["per100"])), "{g:?} / {w}");
        }
        n += 1;
    }
    for name in ["HC.costBreakdown", "HCTolls.total"] {
        for c in oracle(name) {
            hc_core::clock::set_fixed(c["now"].as_f64());
            let (r, p) = (route_from(&c["args"][0]), profile_from(&c["args"][1]));
            let g = costs::cost_breakdown(&r, &p);
            let w = &c["result"];
            assert_eq!(g.complete, w["complete"].as_bool().unwrap(), "{name}");
            assert_eq!(g.total_euros, opt(&w["totalEuros"]), "{name} total");
            assert_eq!(g.fuel_euros, opt(&w["fuelEuros"]), "{name} carburant");
            assert_eq!(g.toll_euros, opt(&w["tollEuros"]), "{name} péage");
            n += 1;
        }
    }
    hc_core::clock::set_fixed(None);
    eprintln!("coûts : {n} cas identiques");
}

#[test]
fn route_build() {
    use hc_core::build::route;
    use hc_core::js_compat::profile_from;
    let cases = oracle("route.build");
    let mut ok = 0;
    for (k, c) in cases.iter().enumerate() {
        hc_core::clock::set_fixed(c["now"].as_f64());
        let a = &c["args"];
        let p = profile_from(&a[2]);
        let got = route(&a[0], a[1].as_str().unwrap(), &p, a[3].as_str().unwrap(), a[4].as_f64());
        let w = &c["result"];
        if let Some(e) = w.get("$error") {
            assert_eq!(got.err().as_deref(), e.as_str(), "cas {k}");
            ok += 1;
            continue;
        }
        let g = serde_json::to_value(got.unwrap_or_else(|e| panic!("cas {k} : {e}"))).unwrap();
        if let Some(d) = hc_core::compare::diff(&g, w, "route") {
            panic!("cas {k} : {d}");
        }
        ok += 1;
    }
    hc_core::clock::set_fixed(None);
    eprintln!("route : {ok} trajets identiques");
}

#[test]
fn main_axes_and_mix_seeds() {
    use hc_core::js_compat::route_from;
    let cases = oracle("route.build");
    let (mut a, mut b) = (0, 0);
    for (k, c) in cases.iter().enumerate() {
        let x = &c["extra"];
        if !x.is_object() {
            continue;
        }
        let r = route_from(&c["result"]);
        let m = serde_json::to_value(hc_core::main_axes::metrics(&r)).unwrap();
        if let Some(d) = hc_core::compare::diff(&m, &x["mainAxes"], "mainAxes") {
            panic!("cas {k} : {d}");
        }
        a += 1;
        let s = serde_json::to_value(hc_core::mix_seeds::seeds(&r, 5)).unwrap();
        if let Some(d) = hc_core::compare::diff(&s, &x["mixSeeds"], "mixSeeds") {
            panic!("cas {k} : {d}");
        }
        b += x["mixSeeds"].as_array().map_or(0, Vec::len);
    }
    eprintln!("main-axes : {a} trajets, mix-seeds : {b} graines identiques");
}

#[test]
fn route_quality() {
    use hc_core::js_compat::route_from;
    use hc_core::quality;
    let mut n = 0;
    for c in oracle("HCRouteQuality.defects") {
        let r = route_from(&c["args"][0]);
        let g = serde_json::to_value(quality::defects(&r)).unwrap();
        if let Some(d) = hc_core::compare::diff(&g, &c["result"], "defects") {
            panic!("{d}");
        }
        n += 1;
    }
    for c in oracle("HCRouteQuality.check") {
        let r = route_from(&c["args"][0]);
        let reference = c["args"].get(1).filter(|v| v.is_object() && v.get("$undef").is_none()).map(route_from);
        let g = serde_json::to_value(quality::check(&r, reference.as_ref())).unwrap();
        if let Some(d) = hc_core::compare::diff(&g, &c["result"], "check") {
            panic!("{d}");
        }
        n += 1;
    }
    for c in oracle("HCRouteQuality.localDetours") {
        let (r, reference) = (route_from(&c["args"][0]), route_from(&c["args"][1]));
        let g = serde_json::to_value(quality::local_detours(&r, &reference)).unwrap();
        if let Some(d) = hc_core::compare::diff(&g, &c["result"], "localDetours") {
            panic!("{d}");
        }
        n += 1;
    }
    // Contrôles des trajets de l'oracle routes.cjs contre le Rapide de la même bande.
    let mut flagged = 0;
    for (k, c) in oracle("route.build").iter().enumerate() {
        let x = &c["extra"];
        if !x.is_object() {
            continue;
        }
        hc_core::clock::set_fixed(c["now"].as_f64());
        let r = route_from(&c["result"]);
        let reference = x["reference"].as_array().map(|a| {
            hc_core::build::route(
                &a[0],
                a[1].as_str().unwrap(),
                &hc_core::js_compat::profile_from(&a[2]),
                a[3].as_str().unwrap(),
                a[4].as_f64(),
            )
            .unwrap()
        });
        let g = serde_json::to_value(quality::check(&r, reference.as_ref())).unwrap();
        if let Some(d) = hc_core::compare::diff(&g, &x["quality"], "check") {
            panic!("trajet {k} : {d}");
        }
        flagged += !x["quality"]["ok"].as_bool().unwrap() as usize;
        n += 1;
    }
    hc_core::clock::set_fixed(None);
    eprintln!("route-quality : {n} cas identiques ({flagged} tracés refusés)");
}

/// Lit un oracle volumineux ligne par ligne (sans tout charger en mémoire).
fn oracle_stream(name: &str) -> Option<impl Iterator<Item = Value>> {
    use std::io::BufRead;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../build/oracle-js");
    let Ok(f) = std::fs::File::open(dir.join(format!("{name}.jsonl.gz"))) else {
        eprintln!("{name} absent : test ignoré");
        return None;
    };
    let lines = std::io::BufReader::new(flate2::read::GzDecoder::new(f)).lines();
    Some(lines.map(|l| serde_json::from_str(&l.unwrap()).unwrap()))
}

fn selection_json(s: &hc_core::selector::Selection, cands: &[hc_core::selector::Candidate]) -> Value {
    use serde_json::json;
    let route = |r: &hc_core::route::Route| {
        json!({"seconds": r.seconds, "mode": r.mode, "plan": {"cruise": r.plan.cruise, "habitual": r.plan.habitual},
               "nativeFuel": {"liters": r.native_fuel.liters}})
    };
    let cost = |c: &hc_core::costs::CostBreakdown| {
        json!({"complete": c.complete, "fuelEuros": c.fuel_euros, "tollEuros": c.toll_euros, "totalEuros": c.total_euros})
    };
    let cards: Vec<Value> = s
        .cards
        .iter()
        .map(|c| {
            json!({"name": cands.get(c.candidate).map(|x| x.name.as_str()), "role": c.role, "L": c.liters, "T": c.seconds,
                   "displayLiters": c.liters, "displaySeconds": c.seconds, "estimateOnly": true, "reason": c.reason,
                   "cost": cost(&c.cost), "active": route(&c.active),
                   "timeTradeoff": null,
                   "savings": {"total": c.savings.total, "driving": c.savings.driving, "routing": c.savings.routing}})
        })
        .collect();
    let options: Vec<Value> = s
        .compromise_options
        .iter()
        .map(|o| {
            let ch = &o.choice;
            let mut v = route(&o.route);
            let m = v.as_object_mut().unwrap();
            m.insert("label".into(), json!(o.route.label));
            m.insert("selectionName".into(), json!(o.selection_name));
            m.insert(
                "compromiseChoice".into(),
                json!({"id": ch.id, "label": ch.label, "recommended": ch.recommended, "targetTollRatio": ch.target_toll_ratio,
                       "actualTollRatio": ch.actual_toll_ratio, "referenceTollEuros": ch.reference_toll_euros}),
            );
            m.insert("routingStrategy".into(), Value::Object(o.routing_strategy.clone()));
            m.insert("routingMix".into(), json!({"motorwayKm": o.motorway_km, "freeFastKm": o.free_fast_km, "mainRoadKm": o.main_road_km}));
            v
        })
        .collect();
    json!({
        "cards": cards,
        "reference": s.reference.map(|i| json!({"name": cands[i].name})),
        "complete": s.complete,
        // Les retours anticipés du JS (aucun candidat) n'ont pas ces champs.
        "hiddenDominatedVariants": s.reference.map(|_| s.hidden_dominated_variants),
        "qualityRejected": s.reference.map(|_| s.quality_rejected.iter().map(|(n, r)| json!({"name": n, "reasons": r})).collect::<Vec<_>>()),
        "reason": s.reason,
        "comfortLimit": s.comfort_limit,
        "jointRegret": s.joint_regret,
        "partialTollCoverage": s.reference.map(|_| s.partial_toll_coverage),
        "compromiseOptions": s.reference.map(|_| options),
    })
}

#[test]
fn selector_select() {
    use hc_core::js_compat::{profile_from, route_from};
    use hc_core::selector::{Candidate, select};
    let Some(cases) = oracle_stream("HCSelector.select") else { return };
    let mut n = 0;
    for (k, c) in cases.enumerate() {
        hc_core::clock::set_fixed(c["now"].as_f64());
        let p = profile_from(&c["args"][1]);
        let cands: Vec<Candidate> = c["args"][0]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| Candidate {
                name: x["name"].as_str().unwrap().to_string(),
                active: route_from(&x["active"]),
                normal: route_from(&x["normal"]),
                balanced: x["balanced"].is_object().then(|| route_from(&x["balanced"])),
                d: num(&x["D"]),
            })
            .collect();
        let got = select(&cands, &p).unwrap_or_else(|e| panic!("cas {k} : {e}"));
        let g = selection_json(&got, &cands);
        if let Some(d) = hc_core::compare::diff(&g, &c["result"], "select") {
            panic!("cas {k} : {d}");
        }
        n += 1;
    }
    hc_core::clock::set_fixed(None);
    eprintln!("select : {n} sélections identiques");
}

#[test]
fn nav_follows_a_route() {
    use hc_core::js_compat::route_from;
    use hc_core::nav::{Fix, Matcher, guidance};
    let cases = oracle("route.build");
    let Some(c) = cases.iter().find(|c| c["result"]["km"].as_f64().is_some_and(|k| k > 5.0)) else { return };
    let r = route_from(&c["result"]);
    let total = *r.cumulative().last().unwrap();
    let mut m = Matcher::default();
    let (mut d, mut t, mut last_next) = (0.0, 1.0e6, f64::INFINITY);
    let mut seen_arrival = false;
    while d < total {
        let p = r.geom.point_at(d);
        let fix = Fix { lat: p[0], lon: p[1], accuracy: 5.0, speed: 50.0, bearing: None, time_ms: t };
        let got = m.match_fix(&r, &fix, None).unwrap_or_else(|| panic!("calage perdu à {d} m"));
        assert!((got.progress - d).abs() < 5.0, "progression {} pour {d}", got.progress);
        let g = guidance(&r, got.progress);
        if let Some(n) = &g.next {
            // La distance à la prochaine manœuvre décroît jusqu'à ce qu'on la franchisse.
            assert!(n.distance <= last_next + 15.0 || last_next < 20.0, "{} après {last_next}", n.distance);
            last_next = n.distance;
        }
        seen_arrival |= g.arrived;
        d += 20.0;
        t += 1000.0;
    }
    // Un point à 300 m du tracé n'est pas sur le trajet.
    let p = r.geom.point_at(total / 2.0);
    let off = Fix { lat: p[0] + 0.003, lon: p[1], accuracy: 5.0, speed: 50.0, bearing: None, time_ms: t + 1000.0 };
    assert!(m.match_fix(&r, &off, None).is_none(), "écart non détecté");
    assert!(seen_arrival || total - d < 30.0);
}
