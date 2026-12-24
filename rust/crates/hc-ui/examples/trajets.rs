//! Banc des modes sur de vraies cartes : lance le planificateur de production et imprime les cartes proposées.
//!
//! `cargo run --release -p hc-ui --example trajets -- pau-valdurenque valdurenque-pau --sans-peage`
//! Sans nom de trajet : tout le corpus de `tools/xray/corpus.cjs`. `--json f` ajoute une ligne JSON par trajet.

use hc_core::planner::{PlannedRoute, Planner};
use hc_core::profile::Profile;
use hc_core::reroute::RerouteContext;
use hc_ui::engine::{Backend, EngineNative, default_parallelism, segments_dir};
use serde_json::{Value, json};
use std::io::Write;
use std::sync::{Arc, atomic::AtomicBool};

const PLACES: &[(&str, f64, f64)] = &[
    ("pau", 43.318236, -0.356401),
    ("paucentre", 43.294503, -0.37087),
    ("biarritz", 43.483364, -1.558755),
    ("valdurenque", 43.569791, 2.308997),
    ("orthezest", 43.463016, -0.700294),
    ("orthezouest", 43.506944, -0.859081),
    ("bordeaux", 44.8378, -0.5792),
    ("toulouse", 43.6045, 1.444),
    ("rangueil", 43.565, 1.46),
    ("minimes", 43.6205, 1.4365),
    ("tarbes", 43.2328, 0.0781),
    ("lourdes", 43.0947, -0.0458),
    ("bayonne", 43.4929, -1.4748),
    ("anglet", 43.485, -1.515),
    ("nay", 43.1798, -0.2522),
    ("oloron", 43.1942, -0.6067),
    ("auch", 43.6465, 0.5855),
    ("condom", 43.958, 0.3722),
    ("gourette", 42.9603, -0.3369),
    ("luchon", 42.7904, 0.5935),
    ("montpellier", 43.6108, 3.8767),
    ("montdemarsan", 43.8902, -0.499),
    ("agen", 44.2033, 0.6163),
    ("dax", 43.7102, -1.0536),
    ("carcassonne", 43.213, 2.3491),
];

const CORPUS: &[&str] = &[
    "pau-valdurenque",
    "pau-toulouse",
    "tarbes-toulouse",
    "pau-biarritz",
    "pau-bordeaux",
    "bayonne-bordeaux",
    "orthezest-orthezouest",
    "pau-paucentre",
    "pau-nay",
    "pau-oloron",
    "tarbes-lourdes",
    "auch-condom",
    "pau-gourette",
    "tarbes-luchon",
    "minimes-rangueil",
    "bayonne-anglet",
    "pau-montpellier",
    "montdemarsan-pau",
    "agen-toulouse",
    "dax-pau",
    "carcassonne-toulouse",
];

fn place(name: &str) -> Value {
    let p = PLACES.iter().find(|p| p.0 == name).unwrap_or_else(|| panic!("lieu inconnu : {name}"));
    json!({ "lat": p.1, "lon": p.2, "label": name })
}

/// Sections d'autoroute sans péage à payer (km), d'après le devis exact du trajet.
fn free_motorway(r: &PlannedRoute) -> f64 {
    let paid: Vec<(f64, f64)> = r
        .route
        .toll_quote
        .as_ref()
        .and_then(|q| q.charges.as_ref())
        .map(|c| c.iter().filter(|c| c.cents > 0.0).map(|c| (c.from, c.to)).collect())
        .unwrap_or_default();
    r.route
        .roads
        .segments
        .iter()
        .filter(|s| s.road_class == "motorway" && !paid.iter().any(|(a, b)| s.from >= a - 700.0 && s.to <= b + 700.0))
        .map(|s| s.km)
        .sum()
}

fn row(r: &PlannedRoute, p: &Profile) -> Value {
    let c = hc_core::costs::cost_breakdown(&r.route, p);
    let charges: Vec<String> = r
        .route
        .toll_quote
        .as_ref()
        .and_then(|q| q.charges.as_ref())
        .map(|c| c.iter().map(|c| format!("{} {:.2}", c.label, c.cents / 100.0)).collect())
        .unwrap_or_default();
    json!({
        "role": r.selection_role, "name": r.selection_name, "min": (r.route.seconds / 6.0).round() / 10.0, "km": (r.route.km * 10.0).round() / 10.0,
        "total": c.total_euros, "toll": c.toll_euros, "litres": r.route.native_fuel.liters,
        "motorwayKm": r.routing_mix.motorway_km, "freeMotorwayKm": free_motorway(r), "charges": charges,
        "reasons": r.selection_reasons,
    })
}

fn toll(r: &hc_core::route::Route, p: &Profile) -> f64 {
    hc_core::costs::cost_breakdown(r, p).toll_euros.unwrap_or(f64::NAN)
}

/// Recalcule chaque carte après 10 % du trajet, comme en guidage, et compare à ce qui restait de la route suivie.
fn reroutes(backend: &mut Backend, cards: &[PlannedRoute], to: &Value, p: &Profile) {
    backend.planner.anytime = false;
    // Chaque carte dans son mode, puis le passage à l'Éco demandé en roulant sur le Rapide.
    let switch = cards.iter().find(|r| r.selection_role == "fast").map(|r| (r, "economy", false));
    for (r, role, keep) in cards.iter().map(|r| (r, r.selection_role.as_str(), true)).chain(switch) {
        let total = r.route.cumulative().last().copied().unwrap_or(0.0);
        let progress = total * 0.1;
        let (a, b) = (r.route.geom.point_at(progress), r.route.geom.point_at(progress + 30.0));
        let heading = ((b[1] - a[1]) * a[0].to_radians().cos()).atan2(b[0] - a[0]).to_degrees().rem_euclid(360.0);
        let from = json!({ "lat": a[0], "lon": a[1], "label": "Position" });
        let context = RerouteContext { route: &r.route, progress, keep, compromise_choice: None };
        let mode = if role == "compromise" { "compromise" } else { "eco" };
        let t = std::time::Instant::now();
        let out = backend.planner.reroute(
            &mut backend.native,
            None,
            &from,
            to,
            p,
            role == "fast",
            Some(heading),
            mode,
            r.routing_strategy.as_ref().filter(|_| keep),
            Some(&context),
        );
        let secs = t.elapsed().as_secs_f64();
        let left = (r.route.seconds * 0.9 / 60.0, r.route.km * 0.9, toll(&r.route, p));
        match out {
            Err(e) => println!("  {} {role:<10} {secs:>5.1} s · ÉCHEC {}", if keep { "recalcul" } else { "bascule " }, e.message),
            Ok(n) => println!(
                "  {} {role:<10} {secs:>5.1} s · restait ≈ {:.0} min {:.0} km, péage ≤ {:.2} € · devient {:.0} min {:.0} km, péage {:.2} €{}",
                if keep { "recalcul" } else { "bascule " },
                left.0,
                left.1,
                left.2,
                n.route.seconds / 60.0,
                n.route.km,
                toll(&n.route, p),
                n.fallback_reason.map(|f| format!(" (repli : {f})")).unwrap_or_default()
            ),
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut profile = Profile::default();
    let mut json_out: Option<std::fs::File> = None;
    let mut encore = 0usize;
    let mut recalcul = false;
    let mut trips: Vec<String> = Vec::new();
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--sans-peage" => profile.no_tolls = true,
            "--sans-autoroute" => profile.no_highways = true,
            "--recalcul" => recalcul = true,
            "--gros-axes" => profile.force_main_axes = true,
            "--encore" => encore = it.next().and_then(|n| n.parse().ok()).expect("nombre de relances"),
            "--json" => json_out = Some(std::fs::File::create(it.next().expect("fichier")).expect("création")),
            _ => trips.push(a),
        }
    }
    if trips.is_empty() {
        for t in CORPUS {
            let (a, b) = t.split_once('-').unwrap();
            trips.extend([t.to_string(), format!("{b}-{a}")]);
        }
    }
    let mut backend =
        Backend { native: EngineNative::new(segments_dir()), planner: Planner { parallel: default_parallelism(), ..Planner::default() } };
    for trip in trips {
        let (a, b) = trip.split_once('-').expect("départ-arrivée");
        backend.planner.anytime = true;
        backend.planner.last_normal = None;
        let first = Arc::new(std::sync::Mutex::new(None::<f64>));
        let t0 = std::time::Instant::now();
        let f2 = first.clone();
        backend.planner.on_snapshot = Some(Box::new(move |_| {
            f2.lock().unwrap().get_or_insert(t0.elapsed().as_secs_f64());
        }));
        let killed = Arc::new(AtomicBool::new(false));
        let r = backend.planner.plan(&mut backend.native, None, &place(a), &place(b), &profile, None, killed, &mut |_| {}, None);
        let secs = t0.elapsed().as_secs_f64();
        match r {
            Err(e) => println!("\n== {trip} : ÉCHEC {} ({secs:.1} s)", e.message),
            Ok(plan) => {
                let shown = first.lock().unwrap().unwrap_or(secs);
                println!("\n== {trip} · {secs:.1} s (1re carte {shown:.1} s) · {} candidats · {} jobs", plan.candidates, plan.jobs.len());
                let rows: Vec<Value> = plan.routes.iter().map(|r| row(r, &profile)).collect();
                for r in &rows {
                    println!(
                        "  {:<11}{:>6.1} min {:>6.1} km  total {:>6} €  péage {:>6} €  autoroute {:>5.0} km dont gratuite {:>4.0}  [{}] {} {}",
                        r["role"].as_str().unwrap_or(""),
                        r["min"].as_f64().unwrap_or(0.0),
                        r["km"].as_f64().unwrap_or(0.0),
                        r["total"].as_f64().map_or("?".into(), |v| format!("{v:.2}")),
                        r["toll"].as_f64().map_or("?".into(), |v| format!("{v:.2}")),
                        r["motorwayKm"].as_f64().unwrap_or(0.0),
                        r["freeMotorwayKm"].as_f64().unwrap_or(0.0),
                        r["name"].as_str().unwrap_or(""),
                        r["reasons"][0].as_str().unwrap_or(""),
                        r["charges"]
                            .as_array()
                            .map(|c| c.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" ; "))
                            .unwrap_or_default(),
                    );
                }
                if std::env::var_os("HC_JOBS").is_some() {
                    for j in &plan.jobs {
                        println!(
                            "     {:<28}{:<8}{:<9}{:>7.0} ms {}",
                            j.tag,
                            j.op,
                            j.status,
                            j.ms,
                            j.duplicate_of.as_deref().unwrap_or("")
                        );
                    }
                }
                // « Chercher d'autres compromis », autant de fois que demandé.
                let mut others: Vec<(f64, f64)> =
                    plan.compromise_options.iter().map(|o| (o.route.seconds / 60.0, toll(&o.route, &profile))).collect();
                println!("  autres compromis : {others:.1?}");
                for round in 0..encore {
                    backend.planner.anytime = true;
                    backend.planner.more = Some(round);
                    let t = std::time::Instant::now();
                    let killed = Arc::new(AtomicBool::new(false));
                    match backend.planner.plan(&mut backend.native, None, &place(a), &place(b), &profile, None, killed, &mut |_| {}, None) {
                        Err(e) => println!("  relance {round} : ÉCHEC {}", e.message),
                        Ok(more) => {
                            others = more.compromise_options.iter().map(|o| (o.route.seconds / 60.0, toll(&o.route, &profile))).collect();
                            let cards: Vec<String> = more
                                .routes
                                .iter()
                                .map(|r| {
                                    format!("{} {:.0} min {:.2} €", r.selection_role, r.route.seconds / 60.0, toll(&r.route, &profile))
                                })
                                .collect();
                            println!(
                                "  relance {round} : {:.1} s, {} candidats, {} jobs · {} · options {others:.1?}",
                                t.elapsed().as_secs_f64(),
                                more.candidates,
                                more.jobs.len(),
                                cards.join(" | ")
                            );
                        }
                    }
                }
                if recalcul {
                    reroutes(&mut backend, &plan.routes, &place(b), &profile);
                }
                if let Some(f) = &mut json_out {
                    let _ = writeln!(f, "{}", json!({ "trip": trip, "seconds": secs, "first": shown, "cards": rows }));
                }
            }
        }
    }
}
