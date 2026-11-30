//! Banc du moteur : rejoue les jobs d'une bande Java (`XRAY_TAPE`) et affiche, par job, le temps, les liens
//! traités, les ns par lien et la répartition (décodage, tissage, ménage mémoire, passes de recherche).
//!
//!   cargo run -p hc-brouter --release --example bench_jobs -- build/oracle-tape/montpellier-pau.jsonl [--only freeFast] [--repeat 3]
//!
//! Tous les jobs de la bande sont rejoués (les `fixed` ont besoin des tracés des `single`), `--only` ne filtre que l'affichage.
//! Un allocateur compteur donne le nombre d'allocations par job.

use hc_brouter::router::local::{EngineFiles, LocalEngine};
use serde_json::Value;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

struct Counting;
static ALLOCS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size() as u64, Relaxed);
        unsafe { MI.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { MI.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        BYTES.fetch_add(n as u64, Relaxed);
        unsafe { MI.realloc(p, l, n) }
    }
}

static MI: mimalloc::MiMalloc = mimalloc::MiMalloc;
#[global_allocator]
static A: Counting = Counting;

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

fn main() {
    // Échantillonneur : lit la phase du moteur toutes les 200 µs.
    let samples: std::sync::Arc<Vec<AtomicU64>> = std::sync::Arc::new((0..8).map(|_| AtomicU64::new(0)).collect());
    {
        let samples = samples.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(std::time::Duration::from_micros(200));
                let p = hc_brouter::stats::PHASE.load(Relaxed) as usize;
                samples[p.min(7)].fetch_add(1, Relaxed);
            }
        });
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opt = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let only = opt("--only");
    let h_scale: f64 = opt("--h-scale").and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let corridor: f64 = opt("--corridor").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let coarse: f64 = opt("--coarse").and_then(|v| v.parse().ok()).unwrap_or(2.0);
    let anytime: Option<String> = opt("--anytime");
    let tight = args.iter().any(|a| a == "--tight");
    let max_ms: Option<f64> = opt("--max-ms").and_then(|v| v.parse().ok());
    let repeat: usize = opt("--repeat").and_then(|v| v.parse().ok()).unwrap_or(1);
    let tapes: Vec<&String> = args.iter().filter(|a| a.ends_with(".jsonl")).collect();
    let mut total_ms = 0.0;
    let mut total_links = 0i64;
    for path in tapes {
        println!("== {path}");
        for round in 0..repeat {
            let mut engine = LocalEngine::new(files());
            engine.session_budget = false;
            let text = std::fs::read_to_string(path).unwrap();
            for line in text.lines() {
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
                        let tag = payload["tag"].as_str().unwrap_or("?");
                        let mut scaled;
                        let payload = if (h_scale != 1.0 || corridor > 0.0 || anytime.is_some() || max_ms.is_some())
                            && payload["op"] == "single"
                            && payload["heuristic"].is_number()
                        {
                            scaled = payload.clone();
                            scaled["heuristic"] = serde_json::json!(payload["heuristic"].as_f64().unwrap() * h_scale);
                            if let Some(l) = &anytime {
                                scaled["anytime"] = serde_json::json!(true);
                                scaled["anytimeLevels"] = serde_json::json!(l);
                                scaled["anytimeTight"] = serde_json::json!(tight);
                            }
                            if let Some(m) = max_ms {
                                scaled["maxMs"] = serde_json::json!(m);
                            }
                            if corridor > 0.0 {
                                scaled["corridorKm"] = serde_json::json!(corridor);
                                scaled["corridorCoarse"] = serde_json::json!(coarse);
                            }
                            &scaled
                        } else {
                            payload
                        };
                        let (a0, b0) = (ALLOCS.load(Relaxed), BYTES.load(Relaxed));
                        hc_brouter::stats::take();
                        for x in samples.iter() {
                            x.store(0, Relaxed);
                        }
                        let t0 = std::time::Instant::now();
                        let got = engine.job(payload);
                        let ms = t0.elapsed().as_secs_f64() * 1000.0;
                        let snap = hc_brouter::stats::take();
                        let links: i64 = snap.ops.iter().map(|o| o.3).sum();
                        if expected["status"] != "ok" {
                            let names: Vec<String> = got
                                .as_ref()
                                .ok()
                                .and_then(|g| {
                                    g["routes"]
                                        .as_array()
                                        .map(|r| r.iter().filter_map(|x| x["name"].as_str().map(str::to_string)).collect())
                                })
                                .unwrap_or_default();
                            engine.forget_routes(&names);
                        }
                        if round + 1 == repeat && only.as_ref().is_none_or(|o| tag.contains(o.as_str())) {
                            let java = expected["ms"].as_f64().unwrap_or(0.0);
                            // Écart de qualité face au résultat de la bande (coût, durée, énergie, longueur).
                            let props = |v: &Value| v["features"][0]["properties"].clone();
                            let mut quality = String::new();
                            if let (Ok(g), Some(e)) = (&got, expected["routes"].get(0)) {
                                let (pg, pe) = (props(&g["routes"][0]["data"]), props(&e["data"]));
                                for k in ["cost", "total-time", "total-energy", "track-length"] {
                                    let f = |p: &Value| p[k].as_f64().or_else(|| p[k].as_str().and_then(|s| s.parse().ok()));
                                    if let (Some(a), Some(b)) = (f(&pg), f(&pe)) {
                                        quality += &format!(" {k} {:+.2}%", (a / b - 1.0) * 100.0);
                                    }
                                }
                            }
                            println!(
                                "  {tag:<26} {ms:>8.0} ms (java {java:>6.0})  {links:>8} liens  {:>6.0} ns/lien  {:>8} alloc {:>6.1} Mo\n      {}",
                                if links > 0 { ms * 1e6 / links as f64 } else { 0.0 },
                                ALLOCS.load(Relaxed) - a0,
                                (BYTES.load(Relaxed) - b0) as f64 / 1e6,
                                snap.report()
                            );
                            let total: u64 = samples.iter().map(|x| x.load(Relaxed)).sum::<u64>().max(1);
                            let split: Vec<String> = samples
                                .iter()
                                .enumerate()
                                .filter(|(_, x)| x.load(Relaxed) * 100 / total >= 1)
                                .map(|(i, x)| format!("{} {}%", hc_brouter::stats::PH_NAMES[i], x.load(Relaxed) * 100 / total))
                                .collect();
                            println!("      répartition : {}", split.join(" · "));
                            if let Ok(g) = &got
                                && let Some(a) = g["routes"].get(0).filter(|r| r["anytime"].is_object())
                            {
                                quality += &format!("  [anytime {}]", a["anytime"]);
                            }
                            if !quality.is_empty() {
                                println!("      qualité vs bande :{quality}");
                            }
                            total_ms += ms;
                            total_links += links;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    println!("TOTAL {total_ms:.0} ms, {total_links} liens");
}
