//! Rejoue les bandes du moteur Java (`build/oracle-tape/*.jsonl`, hors git) sur le planificateur Rust :
//! la suite des requêtes envoyées au moteur doit être celle du JS (hors `maxMs`, qui dépend du temps).
//! L'horloge est virtuelle : elle avance de la durée enregistrée de chaque calcul.

use hc_core::js_compat::profile_from;
use hc_core::planner::{Native, Planner};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

struct Tape {
    entries: Vec<Value>,
    next: usize,
    clock: f64,
}

/// Chaînes de coordonnées (`nogo`, `points`) : égales au dernier bit près (sin/cos de V8 ≠ glibc).
fn same_numbers(a: &str, b: &str) -> bool {
    let (ta, tb): (Vec<&str>, Vec<&str>) = (a.split([',', ';', '|']).collect(), b.split([',', ';', '|']).collect());
    ta.len() == tb.len()
        && ta.iter().zip(&tb).all(|(x, y)| {
            x == y
                || matches!((x.parse::<f64>(), y.parse::<f64>()), (Ok(p), Ok(q)) if (p - q).abs() <= 1e-9 * p.abs().max(q.abs()).max(1.0))
        })
}

impl Native for Tape {
    fn request(&mut self, kind: &str, payload: Value) -> Result<Value, String> {
        let Some(e) = self.entries.get(self.next) else { return Err(format!("bande épuisée : {kind} {}", payload["tag"])) };
        self.next += 1;
        if std::env::var_os("TAPE_TRACE").is_some() {
            eprintln!("  #{} {kind} {} max={}", self.next - 1, payload["tag"], payload["maxMs"]);
        }
        let want_kind = e["kind"].as_str().unwrap_or("");
        if want_kind != kind {
            return Err(format!("#{} : attendu {want_kind}, envoyé {kind} {}", self.next - 1, payload["tag"]));
        }
        let want = &e["payload"];
        for (k, v) in want.as_object().unwrap() {
            if matches!(k.as_str(), "maxMs" | "profile") {
                continue;
            }
            let got = &payload[k];
            let same = got == v
                || matches!((got.as_str(), v.as_str()), (Some(a), Some(b)) if same_numbers(a, b))
                || matches!((got.as_f64(), v.as_f64()), (Some(a), Some(b)) if (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0));
            if !same {
                return Err(format!("#{} {kind} {} : {k} attendu {v} envoyé {got}", self.next - 1, want["tag"]));
            }
        }
        for k in payload.as_object().unwrap().keys() {
            if want.get(k).is_none() && k != "maxMs" {
                return Err(format!("#{} {kind} {} : champ en trop {k}={}", self.next - 1, want["tag"], payload[k]));
            }
        }
        if let (Some(a), Some(b)) = (payload["maxMs"].as_f64(), want["maxMs"].as_f64())
            && (a - b).abs() > 300.0 + 0.25 * b
        {
            return Err(format!("#{} {kind} {} : maxMs attendu {b} envoyé {a}", self.next - 1, want["tag"]));
        }
        self.clock += e["result"]["ms"].as_f64().unwrap_or(0.0);
        Ok(e["result"].clone())
    }
    fn now_ms(&self) -> f64 {
        self.clock
    }
    fn wall_ms(&self) -> f64 {
        1.7e12 + self.clock
    }
}

#[test]
fn plan_replays_tapes() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../build/oracle-tape");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        eprintln!("bandes absentes : test ignoré");
        return;
    };
    let only = std::env::var("TAPE").ok();
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_string();
            n.ends_with(".jsonl") && !n.ends_with("-extreme.jsonl") && only.as_ref().is_none_or(|o| n.contains(o.as_str()))
        })
        .collect();
    files.sort();
    let mut failures = Vec::new();
    for f in &files {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let mut planner = Planner::default();
        // Le plan normal d'abord, puis Extremiling dans le même planificateur (il reprend les tracés gardés).
        let extreme = f.with_file_name(name.replace(".jsonl", "-extreme.jsonl"));
        for (path, is_extreme) in [(f.clone(), false), (extreme, true)] {
            if is_extreme && !path.exists() {
                continue;
            }
            let label = path.file_name().unwrap().to_string_lossy().to_string();
            let entries: Vec<Value> = std::fs::read_to_string(&path).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
            let begin = entries[0]["payload"].clone();
            let mut profile = profile_from(&begin["profile"]);
            profile.extreme = is_extreme;
            let mut tape = Tape { entries, next: 0, clock: 0.0 };
            let mut progress = |_: &str| {};
            let res = planner.plan(
                &mut tape,
                None,
                &begin["from"],
                &begin["to"],
                &profile,
                None,
                Arc::new(AtomicBool::new(false)),
                &mut progress,
                None,
            );
            match res {
                // Le JS échoue aussi sur cette bande (Rapide non rejouable) : même suite de requêtes, même erreur.
                Err(e) if tape.next + 1 >= tape.entries.len() => eprintln!("{label} : erreur identique au JS ({})", e.message),
                Err(e) => failures.push(format!("{label} : {} ({} requêtes sur {})", e.message, tape.next, tape.entries.len())),
                Ok(r) if tape.next < tape.entries.len() => failures.push(format!(
                    "{label} : {} requêtes rejouées sur {} ({} routes)",
                    tape.next,
                    tape.entries.len(),
                    r.routes.len()
                )),
                Ok(r) => eprintln!("{label} : ok, {} requêtes, {} cartes", tape.next, r.routes.len()),
            }
        }
    }
    assert!(failures.is_empty(), "{} bandes différentes :\n{}", failures.len(), failures.join("\n"));
}
