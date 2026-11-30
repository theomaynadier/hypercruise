//! Compteurs de performance du moteur (phase 0 du plan d'optimisation). Coût négligeable : quelques
//! additions atomiques par case décodée, par recherche et par chemin créé.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

pub static DECODE_NS: AtomicU64 = AtomicU64::new(0);
pub static DECODE_CELLS: AtomicU64 = AtomicU64::new(0);
pub static WEAVE_NS: AtomicU64 = AtomicU64::new(0);
pub static CLEANUP_NS: AtomicU64 = AtomicU64::new(0);
pub static CLEANUP_CALLS: AtomicU64 = AtomicU64::new(0);
pub static CREATE_PATH: AtomicU64 = AtomicU64::new(0);
pub static FIND_TRACKS: AtomicU64 = AtomicU64::new(0);

/// (opération, appels, ns, liens traités)
static OPS: Mutex<Vec<(String, u64, u64, i64)>> = Mutex::new(Vec::new());

pub fn record_op(name: &str, started: Instant, links: i64) {
    let ns = started.elapsed().as_nanos() as u64;
    if std::env::var_os("HC_TRACE").is_some() {
        eprintln!("    [trace] {name} {:.0} ms {links} liens", ns as f64 / 1e6);
    }
    FIND_TRACKS.fetch_add(1, Relaxed);
    let mut v = OPS.lock().unwrap();
    match v.iter_mut().find(|e| e.0 == name) {
        Some(e) => {
            e.1 += 1;
            e.2 += ns;
            e.3 += links;
        }
        None => v.push((name.to_string(), 1, ns, links)),
    }
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub decode_ms: f64,
    pub decode_cells: u64,
    pub weave_ms: f64,
    pub cleanup_ms: f64,
    pub cleanup_calls: u64,
    pub create_path: u64,
    pub ops: Vec<(String, u64, f64, i64)>,
}

/// Lit puis remet à zéro tous les compteurs.
pub fn take() -> Snapshot {
    let ms = |a: &AtomicU64| a.swap(0, Relaxed) as f64 / 1e6;
    let s = Snapshot {
        decode_ms: ms(&DECODE_NS),
        decode_cells: DECODE_CELLS.swap(0, Relaxed),
        weave_ms: ms(&WEAVE_NS),
        cleanup_ms: ms(&CLEANUP_NS),
        cleanup_calls: CLEANUP_CALLS.swap(0, Relaxed),
        create_path: CREATE_PATH.swap(0, Relaxed),
        ops: std::mem::take(&mut *OPS.lock().unwrap()).into_iter().map(|(n, c, ns, l)| (n, c, ns as f64 / 1e6, l)).collect(),
    };
    FIND_TRACKS.store(0, Relaxed);
    s
}

impl Snapshot {
    pub fn report(&self) -> String {
        let mut out = format!(
            "décodage {:.0} ms ({} cases) · tissage {:.0} ms · ménage mémoire {:.0} ms ({} appels) · {} chemins créés",
            self.decode_ms, self.decode_cells, self.weave_ms, self.cleanup_ms, self.cleanup_calls, self.create_path
        );
        for (n, c, ms, l) in &self.ops {
            out += &format!("\n      {n:<24} ×{c:<2} {ms:>8.0} ms  {l:>8} liens");
        }
        out
    }
}

/// Phases du moteur pour l'échantillonneur du banc (`bench_jobs`) : une écriture atomique par entrée/sortie.
pub const PH_OTHER: u8 = 0;
pub const PH_DECODE: u8 = 1;
pub const PH_WEAVE: u8 = 2;
pub const PH_CREATE_PATH: u8 = 3;
pub const PH_PRE_PATH: u8 = 4;
pub const PH_HEAP: u8 = 5;
pub const PH_CLEANUP: u8 = 6;
pub const PH_DOMINANCE: u8 = 7;
pub const PH_NAMES: [&str; 8] =
    ["autre (boucle A*)", "décodage", "tissage", "create_path", "create_pre_path", "tas (add/pop)", "ménage mémoire", "dominance"];

pub static PHASE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Marque la phase en cours jusqu'à la sortie de la portée (restaure la précédente).
pub struct Phase(u8);

impl Phase {
    #[inline]
    pub fn enter(p: u8) -> Phase {
        Phase(PHASE.swap(p, Relaxed))
    }
}

impl Drop for Phase {
    #[inline]
    fn drop(&mut self) {
        PHASE.store(self.0, Relaxed);
    }
}
