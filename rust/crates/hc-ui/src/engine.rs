//! Moteur de routage local derrière le trait `Native` du planificateur.

use hc_brouter::router::local::{EngineFiles, LocalEngine};
use hc_core::planner::{Native, Planner};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const LOOKUPS: &str = include_str!("../../../../app/assets/routing/lookups.dat");
const PROFILE_THERMAL: &str = include_str!("../../../../app/assets/routing/hypercruise-306-thermal.brf");
const PROFILE_REFERENCE: &str = include_str!("../../../../app/assets/routing/hypercruise-reference-temps.brf");

pub struct EngineNative {
    engine: LocalEngine,
    t0: Instant,
    pending: HashMap<u64, hc_brouter::router::local::PendingJobs>,
    next_pending: u64,
}

impl EngineNative {
    pub fn new(segments: PathBuf) -> Self {
        let mut profiles = HashMap::new();
        profiles.insert("hypercruise-306-thermal".to_string(), PROFILE_THERMAL.to_string());
        profiles.insert("hypercruise-reference-temps".to_string(), PROFILE_REFERENCE.to_string());
        let files = EngineFiles { segments, lookups: LOOKUPS.to_string(), profiles, memory: 96 };
        let mut engine = LocalEngine::new(files);
        if let Some(mb) = std::env::var("HC_CELL_CACHE_MB").ok().and_then(|v| v.parse().ok()) {
            engine.set_cell_cache_mb(mb);
        }
        Self { engine, t0: Instant::now(), pending: HashMap::new(), next_pending: 0 }
    }
}

impl EngineNative {
    /// Poignée d'arrêt dur du calcul, à garder hors du verrou du moteur.
    pub fn abort_handle(&self) -> hc_brouter::router::local::AbortHandle {
        self.engine.abort_handle()
    }
}

impl Native for EngineNative {
    fn request(&mut self, kind: &str, payload: Value) -> Result<Value, String> {
        match kind {
            "localBegin" => self.engine.begin(&payload),
            "localEnd" => self.engine.end(&payload),
            "localCancel" => Ok(self.engine.cancel(&payload)),
            "localJob" => self.engine.job(&payload),
            _ => Ok(json!({})),
        }
    }
    fn request_many(&mut self, kind: &str, payloads: Vec<Value>) -> Vec<Result<Value, String>> {
        if kind == "localJob" { self.engine.job_many(&payloads) } else { payloads.into_iter().map(|p| self.request(kind, p)).collect() }
    }
    fn spawn_many(&mut self, kind: &str, payloads: Vec<Value>) -> Option<u64> {
        if kind != "localJob" {
            return None;
        }
        let p = self.engine.spawn_jobs(payloads);
        self.next_pending += 1;
        self.pending.insert(self.next_pending, p);
        Some(self.next_pending)
    }
    fn collect_many(&mut self, id: u64) -> Vec<Result<Value, String>> {
        match self.pending.remove(&id) {
            Some(p) => self.engine.finish_jobs(p),
            None => Vec::new(),
        }
    }
    fn now_ms(&self) -> f64 {
        self.t0.elapsed().as_secs_f64() * 1000.0
    }
    fn wall_ms(&self) -> f64 {
        SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
    }
}

/// Moteur + planificateur partagés entre les calculs (le planificateur garde le dernier plan normal).
pub struct Backend {
    pub native: EngineNative,
    pub planner: Planner,
}

/// Dossier des tuiles de routage `.rd5` : `HC_SEGMENTS`, sinon `data/maps/benchmark-data` en remontant
/// depuis le dossier courant, sinon le dossier de données de l'utilisateur.
pub fn segments_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("HC_SEGMENTS") {
        return p.into();
    }
    let mut dir = std::env::current_dir().unwrap_or_default();
    loop {
        let c = dir.join("data/maps/benchmark-data");
        if c.is_dir() {
            return c;
        }
        if !dir.pop() {
            break;
        }
    }
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".local/share/hypercruise/segments")
}

/// Nombre de calculs de routage menés ensemble : `HC_THREADS`, sinon cœurs − 1 (entre 1 et 4).
pub fn default_parallelism() -> usize {
    if let Some(n) = std::env::var("HC_THREADS").ok().and_then(|v| v.parse::<usize>().ok()) {
        return n.max(1);
    }
    std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, 4)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hc_core::planner::Planner;
    use hc_core::profile::Profile;
    use serde_json::json;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    /// Arrêt dur : annuler en plein calcul (Toulouse → Pau, ≈ 14 s) rend la main en moins de 3 s.
    /// Demande les cartes : `cargo test -p hc-ui --release --lib hard_cancel -- --ignored`.
    #[test]
    #[ignore]
    fn hard_cancel_returns_quickly() {
        let mut native = EngineNative::new(segments_dir());
        let abort = native.abort_handle();
        let cancel = Arc::new(AtomicBool::new(false));
        let killed = cancel.clone();
        let t0 = Instant::now();
        let worker = std::thread::spawn(move || {
            let mut planner = Planner { parallel: default_parallelism(), ..Planner::default() };
            let from = json!({"lat": 43.6045, "lon": 1.4442, "label": "Toulouse"});
            let to = json!({"lat": 43.2951, "lon": -0.3708, "label": "Pau"});
            let r = planner.plan(&mut native, None, &from, &to, &Profile::default(), None, killed, &mut |_| {}, None);
            (r.err().map(|e| e.cancelled), Instant::now())
        });
        std::thread::sleep(std::time::Duration::from_secs(3));
        let asked = Instant::now();
        cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        abort.abort();
        let (cancelled, ended) = worker.join().unwrap();
        let lag = ended.duration_since(asked).as_secs_f64();
        eprintln!(
            "annulé après {:.1} s, rendu {lag:.2} s plus tard (total {:.1} s)",
            asked.duration_since(t0).as_secs_f64(),
            ended.duration_since(t0).as_secs_f64()
        );
        assert_eq!(cancelled, Some(true), "le plan doit se terminer par « annulé »");
        assert!(lag < 3.0, "le moteur a mis {lag:.1} s à s'arrêter");
    }
}
