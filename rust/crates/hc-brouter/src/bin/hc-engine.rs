//! Moteur Rust derrière le même protocole que `tests/corridors-0849/SessionRunner0849.java` :
//! une requête JSON `{kind, payload}` par ligne sur stdin, une réponse par ligne sur stdout.
//!
//!   hc-engine <dossier segments> <dossier routing (lookups.dat + profils)>
//!
//! Utilisé par `tools/xray/xray.cjs` avec `XRAY_ENGINE=rust`.

use hc_brouter::router::local::{EngineFiles, LocalEngine};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage : hc-engine <segments> <routing>");
        std::process::exit(2);
    }
    let routing = PathBuf::from(&args[2]);
    let read = |n: &str| std::fs::read_to_string(routing.join(n)).unwrap_or_else(|e| panic!("{n} : {e}"));
    let mut profiles = HashMap::new();
    for p in ["hypercruise-306-thermal", "hypercruise-reference-temps"] {
        profiles.insert(p.to_string(), read(&format!("{p}.brf")));
    }
    let files = EngineFiles { segments: PathBuf::from(&args[1]), lookups: read("lookups.dat"), profiles, memory: 96 };
    let mut engine = LocalEngine::new(files);
    // Comme le runner Java : pas de budget de session lié à l'horloge du banc.
    engine.session_budget = std::env::var("HC_SESSION_BUDGET").is_ok_and(|v| v == "1");
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    writeln!(out, "{}", json!({"ready": true})).unwrap();
    out.flush().unwrap();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let reply = match serde_json::from_str::<Value>(&line) {
            Err(e) => json!({"fatal": e.to_string()}),
            Ok(v) => {
                let p = &v["payload"];
                let r = match v["kind"].as_str().unwrap_or("") {
                    "localBegin" => engine.begin(p),
                    "localEnd" => engine.end(p),
                    "localCancel" => Ok(engine.cancel(p)),
                    _ => engine.job(p),
                };
                r.unwrap_or_else(|e| json!({"fatal": e}))
            }
        };
        writeln!(out, "{reply}").unwrap();
        out.flush().unwrap();
    }
}
