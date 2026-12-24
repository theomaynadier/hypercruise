//! Couche d'Hypercruise autour de BRouter (`LocalRouter.java`, `LocalSplice.java`,
//! `LocalEngine.java`) : sessions de calcul et jobs `single`, `fixed`, `pool`, `splice`,
//! `corridor`, avec les mêmes entrées/sorties JSON que le pont `window.Native`.

use super::context::{NamedNode, RoutingContext};
use super::engine::{RawNode, RawTrack, RoutingEngine, parse_waypoints};
use super::format_json;
use crate::expressions::load_profile;
use crate::mapaccess::nodes_cache::FileCache;
use crate::util::cheap_ruler;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub const BUDGET_MS: i64 = 150_000;

/// Résultat d'un calcul : GeoJSON BRouter et tracé brut réutilisable.
#[derive(Clone, Debug)]
pub struct RouteResult {
    pub json: String,
    pub raw: Option<RawTrack>,
    /// Calcul « anytime » : (niveaux prévus, niveau atteint, terminé).
    pub anytime: Option<(usize, usize, bool)>,
}

/// Profils et cartes du moteur.
#[derive(Clone)]
pub struct EngineFiles {
    pub segments: PathBuf,
    pub lookups: String,
    pub profiles: HashMap<String, String>,
    pub memory: i32,
}

fn round_half_up(x: f64) -> i64 {
    (x + 0.5).floor() as i64
}

/// `LocalRouter.context` + `startDirection` + `nogo`.
fn context(files: &EngineFiles, profile: &str, params: &HashMap<String, String>) -> Result<(RoutingContext, Option<i32>, bool), String> {
    let mut kv = params.clone();
    kv.insert("turnInstructionMode".into(), "3".into());
    let mut start_direction = None;
    let mut force = false;
    if let Some(t) = params.get("lab_start_direction") {
        let d: i32 = t.parse().map_err(|e| format!("{e}"))?;
        if !(0..360).contains(&d) {
            return Err("Direction invalide".into());
        }
        start_direction = Some(d);
        force = true;
    }
    let mut nogos = Vec::new();
    if let Some(text) = params.get("lab_nogo").filter(|t| !t.is_empty()) {
        kv.remove("lab_nogo");
        let regions: Vec<&str> = text.split(';').collect();
        // Le Java s'arrête à 4 ; le graphe des échangeurs ferme une zone par tronçon contourné.
        if regions.len() > 24 {
            return Err("Trop de corridors exclus".into());
        }
        for region in regions {
            let a: Vec<&str> = region.split(',').collect();
            if a.len() != 3 {
                return Err("Corridor invalide".into());
            }
            let p = |s: &str| s.trim().parse::<f64>().map_err(|_| "Corridor invalide".to_string());
            let (lon, lat, radius) = (p(a[0])?, p(a[1])?, p(a[2])?);
            if !lon.is_finite()
                || !lat.is_finite()
                || lon.abs() > 180.0
                || lat.abs() > 90.0
                || !radius.is_finite()
                || radius <= 0.0
                || radius > 2000.0
            {
                return Err("Corridor invalide".into());
            }
            let mut n = NamedNode::new(round_half_up((lon + 180.0) * 1e6) as i32, round_half_up((lat + 90.0) * 1e6) as i32);
            n.radius = radius;
            n.is_nogo = true;
            n.name = format!("nogo{}", round_half_up(radius));
            n.nogo_weight = f64::NAN;
            nogos.push(n);
        }
    }
    let text = files.profiles.get(profile).ok_or_else(|| format!("profil inconnu : {profile}"))?;
    // `lab_anytime` est une liste (« 2,1.4 ») : lue par le moteur, pas injectée dans le profil.
    let kv_list: Vec<(String, String)> =
        kv.iter().filter(|(k, _)| k.as_str() != "lab_anytime").map(|(k, v)| (k.clone(), v.clone())).collect();
    let (way, node) = load_profile(&files.lookups, text, &kv_list).map_err(|e| e.0)?;
    let mut rc = RoutingContext::new(profile, way, node, kv, files.memory)?;
    rc.start_direction = start_direction;
    rc.force_use_start_direction = force;
    if !nogos.is_empty() {
        let ids: Vec<usize> = nogos.into_iter().map(|n| rc.add_named(n)).collect();
        rc.prepare_nogo_points(&ids);
        rc.nogopoints = Some(ids);
    }
    Ok((rc, start_direction, force))
}

/// Lance un moteur, avec l'arrêt externe (`Timer` → `terminate()` en Java).
fn spawn_watchdog(flag: Arc<AtomicBool>, ms: u64) -> Arc<AtomicBool> {
    let done = Arc::new(AtomicBool::new(false));
    let d = done.clone();
    std::thread::spawn(move || {
        let start = Instant::now();
        while !d.load(Ordering::Relaxed) {
            if start.elapsed().as_millis() as u64 >= ms {
                flag.store(true, Ordering::Relaxed);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    });
    done
}

/// Poignée d'arrêt dur, utilisable depuis un autre fil que celui du calcul (qui tient le verrou du moteur) :
/// `abort` coupe toutes les recherches en cours et celles qui démarreraient ensuite, jusqu'au prochain `begin`.
#[derive(Clone, Default)]
pub struct AbortHandle {
    inner: Arc<AbortInner>,
}

#[derive(Default)]
struct AbortInner {
    aborted: AtomicBool,
    flags: Mutex<Vec<std::sync::Weak<AtomicBool>>>,
}

impl AbortHandle {
    pub fn abort(&self) {
        self.inner.aborted.store(true, Ordering::Relaxed);
        for f in self.inner.flags.lock().unwrap().iter().filter_map(std::sync::Weak::upgrade) {
            f.store(true, Ordering::Relaxed);
        }
    }

    fn reset(&self) {
        self.inner.aborted.store(false, Ordering::Relaxed);
        self.inner.flags.lock().unwrap().clear();
    }

    fn register(&self, flag: &Arc<AtomicBool>) {
        let mut flags = self.inner.flags.lock().unwrap();
        flags.retain(|w| w.strong_count() > 0);
        flags.push(Arc::downgrade(flag));
        if self.inner.aborted.load(Ordering::Relaxed) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

/// Reçoit chaque moteur créé, pour pouvoir l'arrêter depuis un autre fil (`LocalRouter.Watch`).
#[derive(Clone)]
pub struct Watch {
    pub cancel: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    pub cancelled: Arc<AtomicBool>,
    pub abort: AbortHandle,
}

impl Watch {
    fn started(&self, flag: &Arc<AtomicBool>) {
        *self.cancel.lock().unwrap() = Some(flag.clone());
        self.abort.register(flag);
        if self.cancelled.load(Ordering::Relaxed) {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

/// `LocalRouter.run`.
#[allow(clippy::too_many_arguments)]
pub fn run(
    files: &EngineFiles,
    cache: &mut FileCache,
    profile: &str,
    lonlats: &str,
    params: &HashMap<String, String>,
    replay: Option<&RawTrack>,
    ms: u64,
    watch: Option<&Watch>,
) -> Result<RouteResult, String> {
    let (rc, _, _) = context(files, profile, params)?;
    let wps = parse_waypoints(lonlats).map_err(|e| format!("{e:?}"))?;
    let mut engine = RoutingEngine::new(rc, files.segments.clone(), wps);
    engine.set_file_cache(cache.clone());
    engine.forced_raw_track = replay.cloned();
    let flag = engine.terminate_handle();
    if let Some(w) = watch {
        w.started(&flag);
    }
    // Anytime : le délai « doux » du moteur rend le meilleur tracé ; le chien de garde ne frappe qu'après la remise en forme.
    let hard = if params.contains_key("lab_anytime") { ms + 6000 } else { ms };
    let done = spawn_watchdog(flag, hard);
    engine.do_run(ms);
    done.store(true, Ordering::Relaxed);
    if std::env::var_os("HC_STATS").is_some() {
        eprintln!("[stats] {profile} linksProcessed={}", engine.links_processed);
    }
    *cache = engine.file_cache();
    if let Some(e) = &engine.error_message {
        return Err(e.clone());
    }
    let Some(track) = engine.found_track.as_ref().filter(|t| !t.is_dirty && t.nodes.len() >= 2) else {
        return Err("Aucun trajet complet dans le délai de calcul".into());
    };
    let json = format_json::format(&engine, track);
    let raw = engine.found_candidate_raw_track().map(|t| engine.raw_of(t));
    Ok(RouteResult { json, raw, anytime: engine.anytime_info })
}

/// `LocalRouter.pool` : jusqu'à `alternatives + 1` tracés.
pub fn pool(
    files: &EngineFiles,
    cache: &mut FileCache,
    coordinates: &str,
    params: &HashMap<String, String>,
    ms: u64,
    alternatives: i32,
    watch: Option<&Watch>,
) -> Result<(Vec<Option<RouteResult>>, Option<String>), String> {
    let (rc, _, _) = context(files, "hypercruise-306-thermal", params)?;
    let wps = parse_waypoints(coordinates).map_err(|e| format!("{e:?}"))?;
    let mut engine = RoutingEngine::new(rc, files.segments.clone(), wps);
    engine.set_file_cache(cache.clone());
    engine.alternative_idx = alternatives;
    let flag = engine.terminate_handle();
    if let Some(w) = watch {
        w.started(&flag);
    }
    let done = spawn_watchdog(flag, ms);
    engine.do_run(ms);
    done.store(true, Ordering::Relaxed);
    *cache = engine.file_cache();
    let mut results = Vec::new();
    for i in 0..engine.lab_detailed_tracks.len() {
        let (t, r) = (&engine.lab_detailed_tracks[i], &engine.lab_raw_tracks[i]);
        results.push(match (t, r) {
            (Some(t), Some(r)) if !t.is_dirty && t.nodes.len() > 1 => {
                Some(RouteResult { json: format_json::format(&engine, t), raw: Some(engine.raw_of(r)), anytime: None })
            }
            _ => None,
        });
    }
    Ok((results, engine.error_message.clone()))
}

// ---------------------------------------------------------------- LocalSplice

pub fn splice_at(t: &RawTrack, meters: f64) -> usize {
    let mut sum = 0.0;
    for i in 1..t.nodes.len() {
        let (a, b) = (t.nodes[i - 1], t.nodes[i]);
        sum += (cheap_ruler::distance(a.ilon, a.ilat, b.ilon, b.ilat).round()).max(1.0);
        if sum >= meters {
            return i;
        }
    }
    t.nodes.len() - 1
}

/// Premier et dernier point d'un trajet calculé, au format `lon,lat|lon,lat`.
fn track_ends(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    let c = v["features"][0]["geometry"]["coordinates"].as_array()?;
    let point = |p: &Value| Some(format!("{},{}", p[0].as_f64()?, p[1].as_f64()?));
    Some(format!("{}|{}", point(c.first()?)?, point(c.last()?)?))
}

/// Nœuds de coupe ; une coupe à 0 part de l'origine elle-même.
fn splice_range(t: &RawTrack, from: Option<f64>, to: Option<f64>) -> (usize, usize) {
    let from = from.unwrap_or(0.0);
    (if from <= 0.0 { 0 } else { splice_at(t, from) }, splice_at(t, to.unwrap_or(0.0)))
}

pub fn splice_point(p: &RawNode) -> String {
    let lon = p.ilon as f64 / 1e6 - 180.0;
    let lat = p.ilat as f64 / 1e6 - 90.0;
    format!("{},{}", format_json::java_double_to_string(lon), format_json::java_double_to_string(lat))
}

fn same(a: &RawNode, b: &RawNode) -> bool {
    a.ilon == b.ilon && a.ilat == b.ilat
}

pub fn splice_join(r: &RawTrack, b: &RawTrack, from: usize, to: usize) -> Result<RawTrack, String> {
    let (rn, bn) = (&r.nodes, &b.nodes);
    let (mut ra, mut ba, mut rb, mut bb): (isize, isize, isize, isize) = (-1, -1, -1, -1);
    // Détour qui part de l'origine ou va jusqu'à l'arrivée : les extrémités communes suffisent.
    if from == 0 && same(&rn[0], &bn[0]) {
        (ra, ba) = (0, 0);
    }
    let to_end = to + 1 == rn.len() && same(&rn[to], &bn[bn.len() - 1]);
    'start: for bi in 0..bn.len().saturating_sub(1) {
        if ra >= 0 {
            break;
        }
        let lo = from.saturating_sub(12);
        let hi = rn.len().min(from + 13);
        let mut ri = lo;
        while ri + 1 < hi {
            if same(&rn[ri], &bn[bi]) && same(&rn[ri + 1], &bn[bi + 1]) {
                ra = ri as isize;
                ba = bi as isize;
                break 'start;
            }
            ri += 1;
        }
    }
    let mut bi = bn.len() as isize - 2;
    if to_end {
        (rb, bb, bi) = (to as isize, bn.len() as isize - 1, -1);
    }
    'end: while bi > ba + 1 {
        let lo = to.saturating_sub(12);
        let hi = rn.len().min(to + 13);
        let mut ri = lo;
        while ri + 1 < hi {
            if ri as isize > ra + 1 && same(&rn[ri], &bn[bi as usize]) && same(&rn[ri + 1], &bn[bi as usize + 1]) {
                rb = ri as isize + 1;
                bb = bi + 1;
                break 'end;
            }
            ri += 1;
        }
        bi -= 1;
    }
    if ra < 0 || rb < 0 || ba >= bb {
        return Err("No exact directed-edge joins for local bypass".into());
    }
    let mut out = Vec::new();
    out.extend_from_slice(&rn[..=ra as usize]);
    out.extend_from_slice(&bn[ba as usize + 1..=bb as usize]);
    out.extend_from_slice(&rn[rb as usize + 1..]);
    let mut visited = HashSet::new();
    for n in &out {
        if !visited.insert((n.ilon, n.ilat)) {
            return Err("Repeated graph node in stitched route".into());
        }
    }
    if !same(&out[0], &rn[0]) || !same(out.last().unwrap(), rn.last().unwrap()) {
        return Err("Route endpoints changed".into());
    }
    Ok(RawTrack { nodes: out, cost: 0 })
}

// ---------------------------------------------------------------- LocalEngine

/// Fils au plus : chaque recherche garde son propre graphe en mémoire (un téléphone ou un PC occupé ne suivrait pas).
const MAX_WORKERS: usize = 4;

/// Un moteur par requête, mais peu de fils : des dizaines de petits détours partagent la file.
fn run_forks(forks: &mut [LocalEngine], inputs: &[Value]) -> Vec<Result<Value, String>> {
    let workers = std::thread::available_parallelism().map_or(4, std::num::NonZero::get).min(MAX_WORKERS).clamp(1, forks.len().max(1));
    let queue = std::sync::Mutex::new(forks.iter_mut().zip(inputs).enumerate());
    let done = std::sync::Mutex::new(inputs.iter().map(|_| Err("calcul interrompu".to_string())).collect::<Vec<_>>());
    std::thread::scope(|sc| {
        for _ in 0..workers {
            sc.spawn(|| {
                while let Some((k, (fork, input))) = queue.lock().ok().and_then(|mut q| q.next()) {
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fork.job(input)));
                    if let (Ok(r), Ok(mut d)) = (result, done.lock()) {
                        d[k] = r;
                    }
                }
            });
        }
    });
    done.into_inner().unwrap_or_default()
}

struct Session {
    id: String,
    start: Instant,
    extreme: bool,
    params: HashMap<String, String>,
    raw: HashMap<String, RouteResult>,
    cancelled: Arc<AtomicBool>,
    active: Arc<Mutex<Option<Arc<AtomicBool>>>>,
}

impl Session {
    /// Copie pour un fil de calcul parallèle : mêmes tracés bruts, drapeau d'annulation partagé.
    fn fork(&self) -> Session {
        Session {
            id: self.id.clone(),
            start: self.start,
            extreme: self.extreme,
            params: self.params.clone(),
            raw: self.raw.clone(),
            cancelled: self.cancelled.clone(),
            active: Arc::new(Mutex::new(None)),
        }
    }

    fn remaining(&self, budget: bool) -> i64 {
        if budget { BUDGET_MS - self.start.elapsed().as_millis() as i64 } else { BUDGET_MS }
    }
}

type JobsOutput = (Vec<Result<Value, String>>, Vec<HashMap<String, RouteResult>>);

/// Jobs lancés en arrière-plan par `spawn_jobs`.
pub struct PendingJobs {
    handle: std::thread::JoinHandle<JobsOutput>,
}

pub struct LocalEngine {
    pub files: EngineFiles,
    cache: FileCache,
    current: Option<Session>,
    closed: Vec<String>,
    retained: Option<(String, HashMap<String, RouteResult>)>,
    counter: u64,
    /// Faux pour rejouer une bande : le budget de 150 s par session dépend de l'horloge.
    pub session_budget: bool,
    /// Identifiant imposé de la prochaine session (rejeu des bandes Java).
    pub next_session_id: Option<String>,
    abort: AbortHandle,
}

fn s(v: &Value, k: &str) -> Result<String, String> {
    v.get(k).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("JSONObject[\"{k}\"] not found."))
}

/// `getDouble`/`getInt` d'org.json : nombre ou texte numérique.
fn jnum(input: &Value, k: &str) -> Option<f64> {
    let v = input.get(k)?;
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// `getBoolean` d'org.json : booléen ou « true »/« false ».
fn jbool(input: &Value, k: &str) -> Option<bool> {
    let v = input.get(k)?;
    v.as_bool().or_else(|| {
        v.as_str().and_then(|s| match s.to_ascii_lowercase().as_str() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        })
    })
}

fn java_num(v: f64) -> String {
    format_json::java_double_to_string(v)
}

impl LocalEngine {
    pub fn new(files: EngineFiles) -> Self {
        Self {
            files,
            cache: FileCache::default(),
            current: None,
            closed: Vec::new(),
            retained: None,
            counter: 0,
            session_budget: true,
            next_session_id: None,
            abort: AbortHandle::default(),
        }
    }

    /// Poignée pour interrompre le calcul en cours depuis un autre fil.
    pub fn abort_handle(&self) -> AbortHandle {
        self.abort.clone()
    }

    fn close_current(&mut self) {
        if let Some(s) = self.current.take() {
            s.cancelled.store(true, Ordering::Relaxed);
            if let Some(a) = s.active.lock().unwrap().as_ref() {
                a.store(true, Ordering::Relaxed);
            }
            self.closed.push(s.id);
            while self.closed.len() > 16 {
                self.closed.remove(0);
            }
        }
    }

    /// Retire des tracés bruts de la session (rejeu : jobs que le Java n'a pas menés à terme).
    pub fn forget_routes(&mut self, names: &[String]) {
        if let Some(s) = &mut self.current {
            for n in names {
                s.raw.remove(n);
            }
        }
    }

    pub fn cancel(&mut self, input: &Value) -> Value {
        let id = input.get("session").and_then(Value::as_str).unwrap_or("");
        if self.current.as_ref().is_some_and(|s| id.is_empty() || s.id == id) {
            self.close_current();
        }
        json!({"cancelled": true})
    }

    pub fn begin(&mut self, input: &Value) -> Result<Value, String> {
        let p = input.get("profile").ok_or("JSONObject[\"profile\"] not found.")?;
        let num = |k: &str, d: f64| p.get(k).and_then(Value::as_f64).unwrap_or(d);
        let (mass, reference_mass, base) = (num("mass", 1300.0), num("calibrationMass", 1300.0), num("base", 3.5));
        let v = 75.0 / 3.6;
        let roll = mass * 9.81 * 0.012;
        let eff = ((reference_mass * 9.81 * 0.012 + 0.39 * v * v + 700.0 / v) * 100_000.0) / (base * 36e6);
        if !eff.is_finite() || eff <= 0.0 || eff >= 0.55 || !(500.0..=5000.0).contains(&mass) {
            return Err("Profil véhicule incohérent".into());
        }
        let flag = |k: &str| p.get(k).and_then(Value::as_bool).unwrap_or(false);
        let mut params = HashMap::new();
        params.insert("totalweight".into(), java_num(mass));
        params.insert("f_roll".into(), java_num(roll));
        params.insert("thermal_efficiency".into(), java_num(eff));
        params.insert("force_main_axes".into(), if flag("forceMainAxes") { "1" } else { "0" }.into());
        params.insert("thermal_time_lph".into(), "0".into());
        params.insert("lab_snap_retries".into(), "12".into());
        params.insert("lab_alt_heuristic".into(), "5".into());
        params.insert("lab_alt_core_fraction".into(), "0.6".into());
        self.abort.reset();
        self.counter += 1;
        let id = self.next_session_id.take().unwrap_or_else(|| format!("rs-{}-{}", std::process::id(), self.counter));
        let mut next = Session {
            id: id.clone(),
            start: Instant::now(),
            extreme: flag("extreme"),
            params,
            raw: HashMap::new(),
            cancelled: Arc::new(AtomicBool::new(false)),
            active: Arc::new(Mutex::new(None)),
        };
        let reuse = input.get("reuse").and_then(Value::as_str).unwrap_or("");
        let mut reused = 0;
        self.close_current();
        if let Some((rid, raw)) = &self.retained
            && rid == reuse
        {
            next.raw.extend(raw.iter().map(|(k, v)| (k.clone(), v.clone())));
            reused = raw.len();
        }
        self.current = Some(next);
        Ok(json!({"session": id, "reused": reused, "budgetMs": BUDGET_MS, "engine": "Hypercruise local 0.8.90 · modèle 13 · Rust"}))
    }

    pub fn end(&mut self, input: &Value) -> Result<Value, String> {
        let id = s(input, "session")?;
        if self.closed.contains(&id) {
            return Ok(json!({"elapsedMs": 0, "cancelled": true}));
        }
        let sess = self.current.as_ref().filter(|x| x.id == id).ok_or("Calcul expiré : relance Comparer")?;
        let elapsed = BUDGET_MS - sess.remaining(true);
        let mut kept = 0;
        let sess = self.current.take().unwrap();
        if let Some(keep) = input.get("keep").and_then(Value::as_array) {
            let mut raw = HashMap::new();
            for k in keep.iter().filter_map(Value::as_str) {
                if let Some(r) = sess.raw.get(k)
                    && r.raw.is_some()
                {
                    raw.insert(k.to_string(), r.clone());
                }
            }
            kept = raw.len();
            self.retained = Some((sess.id.clone(), raw));
        }
        Ok(json!({"elapsedMs": elapsed, "kept": kept}))
    }

    /// Plafond mémoire (Mo) du cache de cases décodées (256 par défaut ; à réduire sur téléphone).
    pub fn set_cell_cache_mb(&mut self, mb: usize) {
        self.cache.set_cell_budget(mb << 20);
    }

    fn fork_for_jobs(&self, n: usize) -> Vec<LocalEngine> {
        (0..n)
            .map(|_| LocalEngine {
                files: self.files.clone(),
                cache: self.cache.clone(),
                current: self.current.as_ref().map(Session::fork),
                closed: self.closed.clone(),
                retained: None,
                counter: self.counter,
                session_budget: self.session_budget,
                next_session_id: None,
                abort: self.abort.clone(),
            })
            .collect()
    }

    /// Lance des jobs indépendants en arrière-plan (un fil chacun) et rend la main tout de suite ;
    /// `finish_jobs` attend la fin et rapatrie les tracés bruts. Le moteur reste libre entre-temps.
    pub fn spawn_jobs(&mut self, inputs: Vec<Value>) -> PendingJobs {
        let mut forks = self.fork_for_jobs(inputs.len());
        let handle = std::thread::spawn(move || {
            let results = run_forks(&mut forks, &inputs);
            let raws: Vec<HashMap<String, RouteResult>> = forks.into_iter().filter_map(|f| f.current.map(|c| c.raw)).collect();
            (results, raws)
        });
        PendingJobs { handle }
    }

    pub fn finish_jobs(&mut self, p: PendingJobs) -> Vec<Result<Value, String>> {
        let Ok((results, raws)) = p.handle.join() else { return Vec::new() };
        if let Some(sess) = self.current.as_mut() {
            for raw in raws {
                for (k, v) in raw {
                    sess.raw.entry(k).or_insert(v);
                }
            }
        }
        results
    }

    /// Plusieurs jobs indépendants de la même session, sur autant de fils (cache de cases décodées partagé).
    /// Les réponses sont dans l'ordre des requêtes ; les tracés bruts nouveaux rejoignent la session.
    /// L'annulation en cours de calcul n'atteint pas ces fils (seul le drapeau de session est partagé).
    pub fn job_many(&mut self, inputs: &[Value]) -> Vec<Result<Value, String>> {
        if inputs.len() < 2 {
            return inputs.iter().map(|i| self.job(i)).collect();
        }
        let mut forks: Vec<LocalEngine> = inputs
            .iter()
            .map(|_| LocalEngine {
                files: self.files.clone(),
                cache: self.cache.clone(),
                current: self.current.as_ref().map(Session::fork),
                closed: self.closed.clone(),
                retained: None,
                counter: self.counter,
                session_budget: self.session_budget,
                next_session_id: None,
                abort: self.abort.clone(),
            })
            .collect();
        let results = run_forks(&mut forks, inputs);
        if let Some(sess) = self.current.as_mut() {
            for f in &forks {
                if let Some(fs) = &f.current {
                    for (k, v) in &fs.raw {
                        sess.raw.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                }
            }
        }
        results
    }

    pub fn job(&mut self, input: &Value) -> Result<Value, String> {
        let sid = s(input, "session")?;
        if self.closed.contains(&sid) {
            return Ok(json!({"status": "cancelled", "error": "Calcul annulé", "routes": []}));
        }
        let budget = self.session_budget;
        let Some(sess) = self.current.as_mut().filter(|x| x.id == sid) else { return Err("Calcul expiré : relance Comparer".into()) };
        let max_ms = jnum(input, "maxMs").ok_or("maxMs")? as i64;
        let ms = max_ms.min(sess.remaining(budget) - 500);
        if ms < 150 {
            return Ok(json!({"status": "budget", "routes": []}));
        }
        let op = s(input, "op")?;
        let tag = s(input, "tag")?;
        let points = s(input, "points")?;
        let mode = s(input, "mode")?;
        if tag.is_empty() || tag.len() > 96 || !tag.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err("Nom de calcul invalide".into());
        }
        let positions: Vec<&str> = points.split('|').collect();
        if op == "corridor" {
            // Écart voulu avec le Java (Compromis seul, 14 points) : l'Éco aussi se rejoint, avec un point par tronçon payant.
            if !matches!(mode.as_str(), "compromise" | "thermal") || positions.len() < 3 || positions.len() > 32 {
                return Err("Points de continuité invalides".into());
            }
        } else if positions.len() != 2 {
            return Err("Deux points sont nécessaires".into());
        }
        let get_f = |k: &str| jnum(input, k);
        let mut params = sess.params.clone();
        params.insert("vmax".into(), (jnum(input, "speed").unwrap_or(0.0) as i64).to_string());
        params.insert("avoid_motorways".into(), if jbool(input, "avoid").unwrap_or(false) { "1" } else { "0" }.into());
        params.insert("avoid_toll".into(), if jbool(input, "toll").unwrap_or(false) { "1" } else { "0" }.into());
        params.insert("lab_alt_penalty".into(), java_num(get_f("penalty").unwrap_or(0.0)));
        params.insert("thermal_local_preference".into(), if op == "fixed" { "0" } else { "1" }.into());
        params.insert("prefer_main_axes".into(), "1".into());
        if op != "fixed" && mode == "compromise" {
            params.insert("pass1coefficient".into(), "1".into());
        }
        let mut policy = if mode == "fast" || mode == "compromise" {
            0
        } else if sess.extreme {
            2
        } else {
            1
        };
        if let Some(r) = jnum(input, "drivingPolicy").map(|x| x as i64) {
            if !(0..=2).contains(&r) {
                return Err("Allure invalide".into());
            }
            policy = r;
        }
        params.insert("lab_driving_policy".into(), policy.to_string());
        params.insert("vmax".into(), "130".into());
        params.insert("lab_toll_disutility_lpkm".into(), java_num(get_f("tollDisutility").unwrap_or(0.0)));
        let tw = if op != "fixed" && mode != "fast" {
            java_num(get_f("timeWeight").unwrap_or(if mode == "compromise" { 8.0 } else { 0.0 }))
        } else {
            "0".into()
        };
        params.insert("thermal_time_lph".into(), tw);
        if let Some(h) = get_f("heading")
            && op != "fixed"
            && h.is_finite()
            && (0.0..360.0).contains(&h)
        {
            params.insert("lab_start_direction".into(), (round_half_up(h) % 360).to_string());
        }
        if op != "fixed" && mode != "fast" {
            params.insert("pass2coefficient".into(), "-1".into());
        }
        if let Some(n) = input.get("nogo").and_then(Value::as_str).filter(|n| !n.is_empty()) {
            params.insert("lab_nogo".into(), n.to_string());
        }
        if let Some(cap) = get_f("timeCap") {
            if !(cap > 0.0) || !cap.is_finite() {
                return Err("Budget de temps invalide".into());
            }
            if op != "fixed" {
                params.insert("lab_time_cap".into(), java_num(cap));
            }
        }
        let scout = jbool(input, "scout").unwrap_or(false);
        if scout {
            params.insert("pass1coefficient".into(), java_num(get_f("heuristic").unwrap_or(2.0)));
            params.insert("pass2coefficient".into(), "-1".into());
            params.insert("lab_spatial_bias".into(), java_num(get_f("spatialBias").unwrap_or(0.0)));
            params.insert("lab_access_radius".into(), java_num(get_f("accessRadius").unwrap_or(3000.0)));
            // Corridor : recherche grossière rapide, puis recherche normale limitée à ± `corridorKm` autour d'elle.
            if let Some(k) = get_f("corridorKm").filter(|k| *k > 0.0 && k.is_finite()) {
                params.insert("lab_corridor_km".into(), java_num(k));
                params.insert("lab_corridor_coarse".into(), java_num(get_f("corridorCoarse").unwrap_or(2.0)));
            }
        }
        if scout && op == "single" && jbool(input, "anytime").unwrap_or(false) {
            let levels = input.get("anytimeLevels").and_then(Value::as_str).unwrap_or("2,1.4");
            params.insert("lab_anytime".into(), levels.to_string());
            if jbool(input, "anytimeTight").unwrap_or(false) {
                params.insert("lab_anytime_tight".into(), "1".into());
            }
        }
        let start = Instant::now();
        let files = self.files.clone();
        let cache = &mut self.cache;
        let watch = Watch { cancel: sess.active.clone(), cancelled: sess.cancelled.clone(), abort: self.abort.clone() };
        let mut routes: Vec<Value> = Vec::new();
        let ms_u = ms as u64;
        let r: Result<Option<String>, String> = (|| match op.as_str() {
            "corridor" => {
                params.insert("lab_initial_direction_only".into(), "1".into());
                let r = run(&files, cache, "hypercruise-306-thermal", &points, &params, None, ms_u, Some(&watch))?;
                routes.push(json!({"name": tag, "data": serde_json::from_str::<Value>(&r.json).unwrap()}));
                Ok(None)
            }
            // `splice` : détour recollé puis trajet entier rejoué. `bypass` : le détour seul (raccord vérifié), pour
            // mesurer beaucoup de détours sans rejouer tout le trajet à chaque fois ; `compose` les assemble ensuite.
            "splice" | "bypass" => {
                let last = s(input, "last")?;
                let prior = sess.raw.get(&last).and_then(|r| r.raw.clone()).ok_or("Reference raw track unavailable")?;
                let (from, to) = splice_range(&prior, get_f("cutFromMeters"), get_f("cutToMeters"));
                if to <= from + 2 {
                    return Err("Invalid local interval".into());
                }
                let mut local = params.clone();
                local.remove("lab_time_cap");
                local.insert("lab_spatial_bias".into(), "0".into());
                local.insert("pass1coefficient".into(), "1.5".into());
                local.insert("pass2coefficient".into(), "-1".into());
                let splice_start = Instant::now();
                let start = if from == 0 { positions[0].to_string() } else { splice_point(&prior.nodes[from]) };
                let end = if to + 1 == prior.nodes.len() { positions[1].to_string() } else { splice_point(&prior.nodes[to]) };
                let local_points = format!("{start}|{end}");
                let replay_ms = if op == "splice" { 1800 } else { 0 };
                let bypass = run(
                    &files,
                    cache,
                    "hypercruise-reference-temps",
                    &local_points,
                    &local,
                    None,
                    200.max(ms_u.saturating_sub(replay_ms)),
                    Some(&watch),
                )?;
                let stitched = splice_join(&prior, bypass.raw.as_ref().ok_or("bypass sans tracé brut")?, from, to)?;
                if op == "bypass" {
                    routes.push(json!({"name": tag, "data": serde_json::from_str::<Value>(&bypass.json).unwrap()}));
                    sess.raw.insert(tag.clone(), RouteResult { json: String::new(), raw: bypass.raw, anytime: None });
                    return Ok(None);
                }
                let mut full = params.clone();
                full.remove("lab_nogo");
                full.remove("lab_time_cap");
                full.insert("thermal_local_preference".into(), "0".into());
                let remaining = ms - splice_start.elapsed().as_millis() as i64;
                if remaining < 200 {
                    return Err("No time for full splice replay".into());
                }
                let replay =
                    run(&files, cache, "hypercruise-reference-temps", &points, &full, Some(&stitched), remaining as u64, Some(&watch))?;
                let bypass_nodes = bypass.raw.as_ref().map_or(0, |b| b.nodes.len());
                let result = RouteResult { json: replay.json, raw: Some(stitched.clone()), anytime: None };
                sess.raw.insert(tag.clone(), result.clone());
                routes.push(json!({
                        "name": tag,
                        "data": serde_json::from_str::<Value>(&result.json).unwrap(),
                        "splice": {"referenceNodes": prior.nodes.len(), "bypassNodes": bypass_nodes, "joinedNodes": stitched.nodes.len(), "cutFrom": from, "cutTo": to, "exactDirectedJoins": true}
                    }));
                Ok(None)
            }
            // Recolle des détours déjà calculés par `bypass` (du dernier au premier : les positions restent valables).
            "compose" => {
                let last = s(input, "last")?;
                let mut track = sess.raw.get(&last).and_then(|r| r.raw.clone()).ok_or("Reference raw track unavailable")?;
                let parts = input.get("parts").and_then(Value::as_array).ok_or("parts")?;
                for part in parts.iter().rev() {
                    let name = s(part, "name")?;
                    let bypass = sess.raw.get(&name).and_then(|r| r.raw.clone()).ok_or("Détour inconnu")?;
                    let (from, to) = splice_range(&track, jnum(part, "cutFromMeters"), jnum(part, "cutToMeters"));
                    track = splice_join(&track, &bypass, from, to)?;
                }
                let mut full = params.clone();
                full.insert("thermal_local_preference".into(), "0".into());
                let replay = run(&files, cache, "hypercruise-reference-temps", &points, &full, Some(&track), ms_u, Some(&watch))?;
                routes.push(json!({"name": tag, "data": serde_json::from_str::<Value>(&replay.json).unwrap()}));
                sess.raw.insert(tag.clone(), RouteResult { json: replay.json, raw: Some(track), anytime: None });
                Ok(None)
            }
            "pool" => {
                let last = jnum(input, "last").ok_or("last")? as i32;
                let (results, error) = pool(&files, cache, &points, &params, ms_u, last, Some(&watch))?;
                for (i, r) in results.into_iter().enumerate() {
                    if let Some(r) = r {
                        let name = format!("{tag}k{i}");
                        routes.push(json!({"name": name, "data": serde_json::from_str::<Value>(&r.json).unwrap()}));
                        sess.raw.insert(name, r);
                    }
                }
                Ok(error)
            }
            "single" | "fixed" => {
                let guide = if op == "fixed" {
                    let last = s(input, "last")?;
                    Some(sess.raw.get(&last).and_then(|r| r.raw.clone()).ok_or("Tracé non rejouable")?)
                } else {
                    None
                };
                let profile = if mode == "fast" { "hypercruise-reference-temps" } else { "hypercruise-306-thermal" };
                let mut r = run(&files, cache, profile, &points, &params, guide.as_ref(), ms_u, Some(&watch));
                // La recherche a pu quitter un îlot routier (parking, station) pour une route voisine : le rejeu,
                // lui, se recale sur l'îlot. On le relance depuis les extrémités réelles du tracé.
                if r.as_ref().is_err_and(|e| e.contains("Reference replay unavailable"))
                    && let Some(ends) = s(input, "last").ok().and_then(|l| sess.raw.get(&l)).and_then(|l| track_ends(&l.json))
                {
                    r = run(&files, cache, profile, &ends, &params, guide.as_ref(), ms_u, Some(&watch));
                }
                let r = r?;
                routes.push(json!({
                    "name": tag,
                    "data": serde_json::from_str::<Value>(&r.json).unwrap(),
                    "anytime": r.anytime.map(|(n, k, done)| json!({"levels": n, "reached": k, "complete": done})),
                }));
                if op != "fixed" {
                    sess.raw.insert(tag.clone(), r);
                }
                Ok(None)
            }
            _ => Err("Calcul inconnu".into()),
        })();
        let error = match r {
            Ok(e) => e,
            Err(e) => Some(e),
        };
        let elapsed = start.elapsed().as_millis() as i64;
        if sess.cancelled.load(Ordering::Relaxed) {
            return Ok(json!({"status": "cancelled", "error": "Calcul annulé", "routes": [], "ms": elapsed}));
        }
        let status = if error.is_none() {
            "ok"
        } else if !routes.is_empty() {
            "partial"
        } else {
            "error"
        };
        Ok(json!({
            "evaluation": if op == "corridor" && error.is_none() { "native-complete-legs" } else { "standard" },
            "status": status,
            "error": error,
            "routes": routes,
            "ms": elapsed,
        }))
    }
}
