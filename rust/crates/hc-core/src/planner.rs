//! Planificateur local (`local-planner.js`, hors `route` déjà porté dans `build.rs`) : budgets
//! adaptatifs, fenêtres de contournement, découverte des corridors, choix des cartes et Extremiling.
//!
//! Le JS est asynchrone ; ici tout est séquentiel : le moteur est derrière le trait [`Native`], qui
//! parle le même protocole que `nativeRequest` (`localBegin`, `localJob`, `localEnd`). Le temps vient
//! aussi de `Native::now_ms`, ce qui permet de rejouer une bande enregistrée avec une horloge virtuelle.
//!
//! Dans `plan`, `p.extreme` vaut toujours faux (le JS cherche en mode normal puis optimise
//! Extremiling) : les branches `p.extreme` mortes du JS ne sont pas portées.

use crate::build;
use crate::costs::{self, consumption, cost_breakdown};
use crate::extreme;
use crate::geo::LatLon;
use crate::interchanges;
use crate::js::number_to_string as n;
use crate::mix_seeds;
use crate::profile::Profile;
use crate::route::Route;
use crate::selector::{self, Candidate, CompromiseChoice, CompromiseOption, Role, Savings, Selection, TimeTradeoff, distinct, local_share};
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

pub const ID: &str = "hc";
/// Préfixe des trajets composés par le graphe des échangeurs. Ils peuvent emprunter un tronçon concédé à 0 € :
/// le moteur ne doit pas leur interdire les voies marquées « péage », c'est le devis exact qui décide.
pub(crate) const MIX: &str = "ech";
/// `plan.cruise` d'un Éco à allure douce : 70 au plus hors voie rapide (le conseil de vitesse du guidage le lit).
pub const GENTLE_CRUISE: f64 = 70.0;

/// Nom court d'une route moteur (`hc-<nom>` → `<nom>`). Un nom sans le préfixe attendu
/// (ex. route sans nom) est renvoyé tel quel au lieu de faire paniquer une tranche.
fn short_name(full: &str) -> &str {
    full.strip_prefix(ID).and_then(|r| r.strip_prefix('-')).unwrap_or(full)
}

/* ---------------------------------------------------------------------------------------------
 * Budgets et fenêtres
 * ------------------------------------------------------------------------------------------- */

fn clamp(lo: f64, hi: f64, x: f64) -> f64 {
    lo.max(hi.min(x))
}

#[derive(Clone, Debug)]
pub struct Policy {
    pub budget_ms: f64,
    pub km: f64,
    pub access_radius: f64,
    pub spatial_bias: f64,
    pub fast_h: f64,
    pub balance_h: f64,
    pub balance_time: f64,
    pub eco_h: f64,
    pub eco_time: f64,
    pub max_extra: u32,
    pub max_candidates: u32,
    pub fast_cap: f64,
    pub fast_retry: f64,
}

impl Policy {
    pub fn pair_reserve(&self, road_km: f64) -> f64 {
        clamp(650.0, 2200.0, road_km * 3.0)
    }
    pub fn extra_estimate(&self, first_ms: f64, road_km: f64) -> f64 {
        (900.0f64).max(first_ms * 0.85) + clamp(650.0, 2200.0, road_km * 3.0) + 400.0
    }
}

/// `policy(km, { noTolls, noHighways, budgetMs })`.
pub fn policy(km: f64, no_tolls: bool, no_highways: bool, budget_ms: f64) -> Result<Policy, String> {
    if !km.is_finite() || km < 0.0 || !budget_ms.is_finite() || budget_ms < 2000.0 {
        return Err("Invalid adaptive budget or distance".into());
    }
    let t = clamp(0.0, 1.0, (km - 35.0) / 100.0);
    let long = clamp(0.0, 1.0, (km - 300.0) / 200.0);
    let eco_time = 3.0 + 10.0 * long;
    let eco_h = ((4.0 + 11.0 * t + 20.0 * long) * (0.7 + eco_time)) / (0.7 + 3.0);
    let restricted = no_tolls || no_highways;
    Ok(Policy {
        budget_ms,
        km,
        access_radius: clamp(1200.0, 4000.0, 1200.0 + km * 6.0),
        spatial_bias: 2500.0 * t,
        fast_h: 1.0 + 0.5 * t + if restricted { 0.15 } else { 0.0 },
        balance_h: 4.0 + 36.0 * t + 15.0 * long,
        balance_time: 8.0,
        eco_h,
        eco_time,
        max_extra: if km < 35.0 {
            6
        } else if km < 150.0 {
            3
        } else {
            1
        },
        max_candidates: if km < 35.0 {
            8
        } else if km < 150.0 {
            6
        } else {
            4
        },
        fast_cap: clamp(6500.0, 20000.0, (if restricted { 9500.0 } else { 6500.0 }) + km * 25.0),
        fast_retry: clamp(18000.0, 60000.0, 18000.0 + km * 100.0),
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub run_index: usize,
    pub q: f64,
    pub progress: f64,
    pub point: LatLon,
    pub cut_from_meters: f64,
    pub cut_to_meters: f64,
    pub nogo: String,
}

/// `windows(route, C, { noTolls, noHighways, attempted })` : hypothèses géométriques de contournement
/// de sections autoroutières payantes (jamais des fermetures ni des économies certifiées).
pub fn windows(route: &Route, no_tolls: bool, no_highways: bool, attempted: &[LatLon]) -> Vec<Window> {
    let total = route.cumulative().last().copied().unwrap_or(f64::NAN);
    if total < 20000.0 {
        return Vec::new();
    }
    let access = (1500.0f64).min(total * 0.08);
    let mut runs: Vec<(f64, f64)> = Vec::new();
    for s in &route.roads.segments {
        if !s.toll || s.road_class != "motorway" || no_tolls || no_highways {
            continue;
        }
        match runs.last_mut() {
            Some(r) if s.from - r.1 < 1000.0 => r.1 = s.to,
            _ => runs.push((s.from, s.to)),
        }
    }
    let useful: Vec<(f64, f64)> = runs.into_iter().filter(|r| r.1 - r.0 >= 5000.0).collect();
    let mut out = Vec::new();
    for q in [0.15, 0.35, 0.65] {
        for (run_index, r) in useful.iter().enumerate() {
            let progress = r.0 + (r.1 - r.0) * q;
            let span = (80000.0f64).min((18000.0f64).max((r.1 - r.0) * 0.7));
            let mut begin = access.max(r.0 - 6000.0);
            if progress > begin + span - 4000.0 {
                begin = progress - span * 0.55;
            }
            let end = (total - access).min(begin + span);
            begin = access.max(begin.min(end - 18000.0));
            if end - begin < 12000.0 || progress - begin < 2000.0 || end - progress < 2000.0 {
                continue;
            }
            let point = route.geom.point_at(progress);
            if attempted.iter().any(|a| crate::geo::distance(*a, point) < 5000.0) {
                continue;
            }
            out.push(Window {
                run_index,
                q,
                progress,
                point,
                cut_from_meters: begin,
                cut_to_meters: end,
                nogo: format!("{},{},150", n(point[1]), n(point[0])),
            });
        }
    }
    out
}

/* ---------------------------------------------------------------------------------------------
 * Interfaces : moteur, trafic
 * ------------------------------------------------------------------------------------------- */

/// `nativeRequest(kind, payload)` + horloge.
pub trait Native {
    fn request(&mut self, kind: &str, payload: Value) -> Result<Value, String>;
    /// Plusieurs requêtes indépendantes (par défaut l'une après l'autre ; le moteur local les parallélise).
    fn request_many(&mut self, kind: &str, payloads: Vec<Value>) -> Vec<Result<Value, String>> {
        payloads.into_iter().map(|p| self.request(kind, p)).collect()
    }
    /// Lance des requêtes indépendantes en arrière-plan sans bloquer le moteur ; `None` si non pris en charge.
    fn spawn_many(&mut self, _kind: &str, _payloads: Vec<Value>) -> Option<u64> {
        None
    }
    /// Attend la fin d'un lot lancé par `spawn_many` et rend ses réponses (dans l'ordre).
    fn collect_many(&mut self, _id: u64) -> Vec<Result<Value, String>> {
        Vec::new()
    }
    /// Horloge monotone (ms), `performance.now()`.
    fn now_ms(&self) -> f64;
    /// Horloge murale (ms depuis l'époque), `Date.now()`.
    fn wall_ms(&self) -> f64;
}

/// Trafic (`traffic.*` du JS). Le module trafic n'est pas encore porté : `None` = sans trafic.
pub trait Traffic {
    fn refresh(&mut self, routes: &[&Route], from: usize, to: usize) -> Result<(), String>;
    fn apply(&mut self, route: &mut Route, p: &Profile, at: Option<f64>);
    fn avoid(&self, route: &Route) -> Vec<String>;
    fn status(&self) -> Value;
    /// `traffic.enabled?.() !== false`.
    fn enabled(&self) -> bool {
        true
    }
}

#[derive(Debug, Clone)]
pub struct PlanError {
    pub message: String,
    pub cancelled: bool,
}

impl From<String> for PlanError {
    fn from(message: String) -> Self {
        Self { message, cancelled: false }
    }
}

fn cancelled() -> PlanError {
    PlanError { message: "Calcul annulé".into(), cancelled: true }
}

type R<T> = Result<T, PlanError>;

/* ---------------------------------------------------------------------------------------------
 * Résultat
 * ------------------------------------------------------------------------------------------- */

#[derive(Clone, Debug, Default)]
pub struct RoutingMix {
    pub motorway_km: f64,
    pub free_fast_km: f64,
    pub main_road_km: f64,
}

pub fn routing_mix(r: &Route) -> RoutingMix {
    let sum = |f: &dyn Fn(&crate::route::RoadSegment) -> bool| r.roads.segments.iter().fold(0.0, |a, s| a + if f(s) { s.km } else { 0.0 });
    RoutingMix {
        motorway_km: sum(&|s| s.road_class == "motorway"),
        free_fast_km: sum(&|s| !s.toll && matches!(s.road_class.as_str(), "motorway" | "trunk")),
        main_road_km: sum(&|s| matches!(s.road_class.as_str(), "primary" | "secondary" | "tertiary")),
    }
}

#[derive(Clone, Debug)]
pub struct PlannedRoute {
    pub route: Route,
    pub is_baseline: bool,
    pub selection_role: String,
    pub selection_name: String,
    pub selection_reasons: Vec<String>,
    pub savings: Option<Savings>,
    pub time_tradeoff: Option<TimeTradeoff>,
    pub routing_strategy: Option<Map<String, Value>>,
    pub routing_mix: RoutingMix,
    pub compromise_choice: Option<CompromiseChoice>,
    pub extremiling: Option<extreme::ChoiceDiagnostic>,
    pub rank: &'static str,
    pub color: &'static str,
    pub energy: costs::Consumption,
}

#[derive(Clone, Debug)]
pub struct Reference {
    pub route: Route,
    pub plan_key: String,
    pub version: i32,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct JobRecord {
    pub tag: String,
    pub op: String,
    pub status: String,
    pub ms: f64,
    pub duplicate_of: Option<String>,
}

#[derive(Clone, Debug)]
pub struct PlanResult {
    pub routes: Vec<PlannedRoute>,
    pub reference: Option<Reference>,
    pub compromise_options: Vec<CompromiseOption>,
    pub errors: Vec<String>,
    pub jobs: Vec<JobRecord>,
    pub snapping: Option<Value>,
    pub complete: bool,
    pub elapsed_ms: f64,
    pub candidates: usize,
}

/// Rapide seul, rendu dès que la référence est rejouée (`onPartial`).
#[derive(Clone, Debug)]
pub struct Partial {
    pub route: Route,
    pub selection_name: String,
    pub plan_key: String,
}

/// `lastNormal` : candidats du dernier plan normal, pour qu'Extremiling ne refasse pas la découverte.
#[derive(Clone, Debug)]
pub struct Kept {
    pub key: String,
    pub at: f64,
    pub session: String,
    pub names: Vec<String>,
    pub points: String,
    pub snapping: Option<Value>,
    pub strategies: Vec<(String, Map<String, Value>)>,
    pub data: Vec<(String, Value)>,
}

const REUSE_MS: f64 = 10.0 * 60.0 * 1000.0;
/// Temps accordé à une demande « Chercher d'autres compromis ».
const MORE_MS: f64 = 30.0 * 1000.0;

pub fn profile_json(p: &Profile) -> Value {
    let rules = costs::rules(p);
    json!({
        "name": p.name, "base": p.base, "price": p.price, "tollClass": p.toll_class, "voice": p.voice,
        "noTolls": p.no_tolls, "mass": p.mass, "calibrationMass": p.calibration_mass, "fuelEnergy": p.fuel_energy,
        "crr": p.crr, "cdA": p.cd_a, "airDensity": p.air_density, "auxPower": p.aux_power, "idleRate": p.idle_rate,
        "urbanStops": p.urban_stops, "lowSpeedLoss": p.low_speed_loss, "enginePower": p.engine_power,
        "driveEfficiency": p.drive_efficiency, "highLoadLoss": p.high_load_loss, "headingUp": p.heading_up,
        "noHighways": p.no_highways, "forceMainAxes": p.force_main_axes, "extreme": p.extreme,
        "flatPriority": p.flat_priority, "urbanPriority": p.urban_priority, "smallPriority": p.small_priority,
        "cruise": rules.cruise, "key": rules.key,
    })
}

fn reuse_key(from: LatLon, to: LatLon, p: &Profile) -> String {
    format!(
        "[{},{},{},{},{},{}]",
        n(from[0]),
        n(from[1]),
        n(to[0]),
        n(to[1]),
        serde_json::to_string(&costs::rules(p).key).unwrap(),
        serde_json::to_string(&physical_key(p)).unwrap()
    )
}

/// `physicalKey(p)` du planificateur : `JSON.stringify([base, mass, calibrationMass])`.
pub fn physical_key(p: &Profile) -> String {
    format!("[{},{},{}]", n(p.base), n(p.mass), n(p.calibration_mass))
}

/// Même état d'un plan à l'autre : plan en cours (annulation) et dernier plan normal.
#[derive(Default)]
pub struct Planner {
    pub last_normal: Option<Kept>,
    /// Calculs menés en parallèle : 0 ou 1 = séquentiel, dans l'ordre exact du JS (c'est le mode des tests de rejeu).
    pub parallel: usize,
    /// Mode « anytime » : référence rapide approchée dès que possible, résultats intermédiaires (`on_snapshot`), et
    /// recherches longues à poids d'heuristique décroissant (le meilleur tracé trouvé est gardé au délai).
    /// Faux dans les tests de rejeu (l'ordre des requêtes reste celui du JS).
    pub anytime: bool,
    /// Reçoit l'état du plan à chaque nouveau jeu de cartes. Consommé par le prochain `plan`.
    pub on_snapshot: Option<Box<dyn FnMut(PlanResult) + Send>>,
    /// `Some(n)` : n-ième demande « Chercher d'autres compromis ». Repart des tracés du dernier calcul s'il s'agit du
    /// même trajet, sinon refait la recherche complète avant de l'élargir. Consommé par le prochain `plan`.
    pub more: Option<usize>,
}

struct Req {
    op: &'static str,
    tag: String,
    mode: &'static str,
    speed: f64,
    avoid: bool,
    toll: bool,
    penalty: f64,
    max_ms: f64,
    last: String,
    nogo: String,
    toll_disutility: f64,
    time_weight: Option<f64>,
    extra: Map<String, Value>,
}

impl Req {
    fn new(op: &'static str, tag: impl Into<String>, mode: &'static str, speed: f64, avoid: bool, toll: bool, max_ms: f64) -> Self {
        Self {
            op,
            tag: tag.into(),
            mode,
            speed,
            avoid,
            toll,
            penalty: 1.0,
            max_ms,
            last: String::new(),
            nogo: String::new(),
            toll_disutility: 0.0,
            time_weight: None,
            extra: Map::new(),
        }
    }
    fn last(mut self, v: &str) -> Self {
        self.last = v.into();
        self
    }
    fn nogo(mut self, v: &str) -> Self {
        self.nogo = v.into();
        self
    }
    fn extra(mut self, k: &str, v: Value) -> Self {
        self.extra.insert(k.into(), v);
        self
    }
}

#[derive(Default)]
#[allow(dead_code)]
struct Resp {
    status: String,
    error: Option<String>,
    names: Vec<String>,
    ms: f64,
}

struct Spawned {
    id: Option<u64>,
    prepared: Vec<(Req, f64)>,
    order: Vec<Option<usize>>,
    done: Option<Vec<Result<Value, String>>>,
}

struct Evaluated {
    pool: Vec<Candidate>,
    sel: Selection,
}

impl Evaluated {
    fn reference(&self) -> Option<&Candidate> {
        self.sel.reference.map(|i| &self.pool[i])
    }
}

fn geom_key(v: &Value) -> String {
    serde_json::to_string(&v["features"][0]["geometry"]["coordinates"]).unwrap_or_default()
}

fn is_timeout(e: &str) -> bool {
    let e = e.to_lowercase();
    ["timeout", "terminated", "killed", "watchdog"].iter().any(|k| e.contains(k))
}

struct Run<'a> {
    anytime: bool,
    snapshot: Option<Box<dyn FnMut(PlanResult) + Send>>,
    last_sig: String,
    /// Nombre de calculs menés ensemble (1 = ordre séquentiel du JS).
    parallel: usize,
    native: &'a mut dyn Native,
    traffic: Option<&'a mut dyn Traffic>,
    progress: &'a mut dyn FnMut(&str),
    killed: Arc<AtomicBool>,
    p: Profile,
    start: f64,
    budget: f64,
    session: String,
    points: String,
    start_heading: Option<f64>,
    data: HashMap<String, Value>,
    names: Vec<String>,
    jobs: Vec<JobRecord>,
    errors: Vec<String>,
    seen_geometry: HashMap<String, String>,
    strategies: HashMap<String, Map<String, Value>>,
    route_cache: HashMap<String, (Route, Route, Route)>,
}

impl Run<'_> {
    fn remaining(&self) -> f64 {
        if self.killed.load(Ordering::Relaxed) { -1.0 } else { self.budget - (self.native.now_ms() - self.start) - 500.0 }
    }

    fn check_killed(&self) -> R<()> {
        if self.killed.load(Ordering::Relaxed) { Err(cancelled()) } else { Ok(()) }
    }

    /// `load()` : candidats complets (Éco + Rapide rejoués à la même géométrie) autorisés par le profil.
    fn load(&mut self) -> Vec<Candidate> {
        let traffic_at = self.native.wall_ms();
        let mut pool = Vec::new();
        let mut seen = HashSet::new();
        let names: Vec<String> = self.names.iter().filter(|x| seen.insert((*x).clone())).cloned().collect();
        for name in names {
            let stem = format!("{ID}-{name}");
            let (Some(raw), Some(a), Some(b)) =
                (self.data.get(&stem), self.data.get(&format!("{stem}-v110")), self.data.get(&format!("{stem}-v130")))
            else {
                continue;
            };
            let key = geom_key(raw);
            if geom_key(a) != key || geom_key(b) != key {
                continue;
            }
            if !self.route_cache.contains_key(&stem) {
                let built = build::route(a, &name, &self.p, "eco", None).and_then(|active| {
                    let normal = build::route(b, &name, &self.p, "reference", None)?;
                    let mut balanced = normal.clone();
                    balanced.mode = "compromise".into();
                    balanced.plan.habitual = false;
                    balanced.plan.cruise = 130.0;
                    Ok((active, normal, balanced))
                });
                match built {
                    Ok(t) => {
                        self.route_cache.insert(stem.clone(), t);
                    }
                    Err(e) => {
                        self.errors.push(e);
                        continue;
                    }
                }
            }
            let (mut active, mut normal, mut balanced) = self.route_cache[&stem].clone();
            if let Some(t) = self.traffic.as_deref_mut() {
                t.apply(&mut active, &self.p, Some(traffic_at));
                t.apply(&mut normal, &self.p, Some(traffic_at));
                t.apply(&mut balanced, &self.p, Some(traffic_at));
            }
            if !costs::allowed(&active, &self.p) || !costs::allowed(&normal, &self.p) {
                continue;
            }
            pool.push(Candidate { name, d: active.km, active, normal, balanced: Some(balanced) });
        }
        pool
    }

    /// Envoie l'état courant du plan à `on_snapshot` (une seule fois par jeu de cartes distinct).
    fn emit(&mut self, ev: &Evaluated) {
        if self.snapshot.is_none() || ev.sel.cards.is_empty() {
            return;
        }
        let sig: String = ev
            .sel
            .cards
            .iter()
            .map(|c| format!("{}:{}:{:.0};", c.role, ev.pool.get(c.candidate).map_or("", |x| x.name.as_str()), c.seconds))
            .collect();
        if sig == self.last_sig {
            return;
        }
        self.last_sig = sig;
        let routes = comparison_routes(planned_routes(ev, &self.strategies), &self.p);
        let reference = ev.reference().map(|c| Reference {
            route: c.normal.clone(),
            plan_key: costs::rules(&self.p).key,
            version: costs::VERSION,
            label: if self.p.no_highways { "Le plus rapide sans autoroute".into() } else { "Le plus rapide · options respectées".into() },
        });
        let snap = PlanResult {
            routes,
            reference,
            compromise_options: ev.sel.compromise_options.clone(),
            errors: Vec::new(),
            jobs: self.jobs.clone(),
            snapping: None,
            complete: false,
            elapsed_ms: self.native.now_ms() - self.start,
            candidates: ev.pool.len(),
        };
        if let Some(cb) = self.snapshot.as_mut() {
            cb(snap);
        }
    }

    /// Oublie un candidat provisoire (ex. la référence approchée) pour qu'il ne reste pas dans le choix final.
    fn forget_candidate(&mut self, name: &str) {
        self.names.retain(|n| n != name);
        let stem = format!("{ID}-{name}");
        self.data.retain(|k, _| *k != stem && !k.starts_with(&format!("{stem}-v")));
        self.route_cache.remove(&stem);
        self.seen_geometry.retain(|_, v| v != name);
        self.strategies.remove(name);
        self.last_sig.clear();
    }

    fn select_now(&mut self) -> R<Evaluated> {
        let pool = self.load();
        if !self.anytime {
            let sel = selector::select(&pool, &self.p)?;
            return Ok(Evaluated { pool, sel });
        }
        let mut sel = selector::select_modes(&pool, &self.p, None)?;
        if !self.p.extreme
            && !sel.cards.iter().any(|c| c.role == Role::Economy)
            && let Some(name) = sel.reference.map(|i| pool[i].name.clone())
            && let Some(gentle) = self.gentle(&name)?
        {
            sel = selector::select_modes(&pool, &self.p, Some(&gentle))?;
        }
        if std::env::var_os("HC_LINKS").is_some() {
            for c in &pool {
                let q = crate::costs::cost_breakdown(&c.active, &self.p);
                let why = sel.quality_rejected.iter().find(|r| r.0 == c.name).map(|r| r.1.join(","));
                eprintln!(
                    "candidat {:14} {:6.1} min total {:?} péage {:?} local {:.2} (max {:.2}) {}",
                    c.name,
                    c.active.seconds / 60.0,
                    q.total_euros,
                    q.toll_euros,
                    selector::local_share(&c.active),
                    sel.comfort_limit.unwrap_or(0.0),
                    why.unwrap_or_default()
                );
            }
        }
        Ok(Evaluated { pool, sel })
    }

    /// Le tracé `name` conduit doucement : 70 sur route, 110 sur autoroute. Calculé une fois, à la demande.
    fn gentle(&mut self, name: &str) -> R<Option<Route>> {
        let full = format!("{ID}-{name}");
        let key = format!("{full}-v70");
        if !self.data.contains_key(&key) && self.remaining() >= 150.0 {
            let max = (3000.0f64).min(self.remaining());
            let req = Req::new("fixed", format!("{name}-v70"), "thermal", 110.0, self.p.no_highways, self.p.no_tolls, max);
            self.request(req.last(&full).extra("drivingPolicy", json!(2)))?;
        }
        let Some(raw) = self.data.get(&key).filter(|raw| self.data.get(&full).map(geom_key) == Some(geom_key(raw))) else {
            return Ok(None);
        };
        let Ok(mut route) = build::route(raw, name, &self.p, "eco", None) else { return Ok(None) };
        route.plan.cruise = GENTLE_CRUISE;
        let at = self.native.wall_ms();
        if let Some(t) = self.traffic.as_deref_mut() {
            t.apply(&mut route, &self.p, Some(at));
        }
        Ok(Some(route))
    }

    /// Prépare la charge utile d'un job ; `None` si le budget est épuisé.
    fn prepare(&mut self, r: &Req) -> Option<(Value, f64)> {
        let ms = r.max_ms.min(self.remaining()).floor();
        if ms < 150.0 {
            return None;
        }
        (self.progress)(if r.op == "fixed" {
            "Évaluation du carburant et des virages…"
        } else if r.mode == "fast" {
            "Recherche de la référence rapide…"
        } else {
            "Recherche de corridors économes…"
        });
        let time_weight = r.time_weight.unwrap_or(if r.mode == "compromise" { 8.0 } else { 0.0 });
        let mut payload = Map::new();
        for (k, v) in [
            ("session", json!(self.session)),
            ("op", json!(r.op)),
            ("tag", json!(format!("{ID}-{}", r.tag))),
            ("points", json!(self.points)),
            ("mode", json!(r.mode)),
            ("speed", json!(r.speed)),
            ("avoid", json!(r.avoid)),
            ("toll", json!(r.toll)),
            ("penalty", json!(r.penalty)),
            ("tollDisutility", json!(r.toll_disutility)),
            ("timeWeight", json!(time_weight)),
            ("maxMs", json!(ms)),
            ("last", json!(r.last)),
            ("nogo", json!(r.nogo)),
        ] {
            payload.insert(k.into(), v);
        }
        if let Some(h) = self.start_heading.filter(|_| r.op != "fixed" && r.op != "splice") {
            payload.insert("heading".into(), json!(h));
        }
        for (k, v) in &r.extra {
            payload.insert(k.clone(), v.clone());
        }
        Some((Value::Object(payload), time_weight))
    }

    /// Absorbe la réponse d'un job (tracés, stratégies, erreurs) ; `time_weight` : celui de la requête.
    fn finish(&mut self, r: Req, time_weight: f64, result: Result<Value, String>) -> R<Resp> {
        let resp = match result {
            Ok(v) => v,
            Err(e) => {
                // Une recherche facultative qui échoue ne doit pas faire perdre les trajets déjà trouvés.
                if self.data.is_empty() {
                    return Err(e.into());
                }
                self.errors.push(if e.is_empty() { "Calcul incomplet".into() } else { e.clone() });
                self.jobs.push(JobRecord { tag: r.tag, op: r.op.into(), status: "failed".into(), ms: 0.0, duplicate_of: None });
                return Ok(Resp { status: "error".into(), error: Some(e), ..Resp::default() });
            }
        };
        let status = resp["status"].as_str().unwrap_or("").to_string();
        if status == "cancelled" {
            self.killed.store(true, Ordering::Relaxed);
        }
        let mut fullnames = Vec::new();
        for v in resp["routes"].as_array().into_iter().flatten() {
            let name = v["name"].as_str().unwrap_or("").to_string();
            self.data.insert(name.clone(), v["data"].clone());
            fullnames.push(name);
        }
        if r.op != "fixed" {
            for full in &fullnames {
                let kind = if r.tag.starts_with("traffic") {
                    "traffic_mix"
                } else if r.op == "splice" {
                    "local_mix"
                } else if !r.nogo.is_empty() {
                    "segment_mix"
                } else if r.toll_disutility != 0.0 {
                    "price_mix"
                } else {
                    "normal"
                };
                let mut s = Map::new();
                s.insert("nogo".into(), json!(r.nogo));
                s.insert("timeWeight".into(), json!(if r.mode == "fast" { 0.0 } else { time_weight }));
                s.insert("tollDisutility".into(), json!(r.toll_disutility));
                s.insert("kind".into(), json!(kind));
                self.strategies.insert(short_name(full).to_string(), s);
            }
        }
        let ms_done = resp["ms"].as_f64().unwrap_or(0.0);
        self.jobs.push(JobRecord { tag: r.tag, op: r.op.into(), status: status.clone(), ms: ms_done, duplicate_of: None });
        let error = resp["error"].as_str().map(str::to_string);
        if status == "error" {
            self.errors.push(error.clone().unwrap_or_else(|| "Calcul incomplet".into()));
        }
        Ok(Resp { status, error, names: fullnames, ms: ms_done })
    }

    fn request(&mut self, r: Req) -> R<Resp> {
        let Some((payload, tw)) = self.prepare(&r) else { return Ok(Resp { status: "budget".into(), ..Resp::default() }) };
        let result = self.native.request("localJob", payload);
        self.finish(r, tw, result)
    }

    /// Lance un lot en arrière-plan (moteur libre) ; sinon l'exécute tout de suite.
    fn spawn_requests(&mut self, reqs: Vec<Req>) -> R<Spawned> {
        let mut prepared: Vec<(Req, f64)> = Vec::new();
        let mut payloads: Vec<Value> = Vec::new();
        let mut order: Vec<Option<usize>> = Vec::new();
        for r in reqs {
            match self.prepare(&r) {
                Some((payload, tw)) => {
                    order.push(Some(prepared.len()));
                    prepared.push((r, tw));
                    payloads.push(payload);
                }
                None => order.push(None),
            }
        }
        if payloads.is_empty() {
            return Ok(Spawned { id: None, prepared, order, done: Some(Vec::new()) });
        }
        match self.native.spawn_many("localJob", payloads.clone()) {
            Some(id) => Ok(Spawned { id: Some(id), prepared, order, done: None }),
            None => {
                let results = self.native.request_many("localJob", payloads);
                Ok(Spawned { id: None, prepared, order, done: Some(results) })
            }
        }
    }

    /// Attend un lot lancé par `spawn_requests` et absorbe ses réponses.
    fn collect_requests(&mut self, sp: Spawned) -> R<Vec<Resp>> {
        let results = match (sp.done, sp.id) {
            (Some(r), _) => r,
            (None, Some(id)) => self.native.collect_many(id),
            (None, None) => Vec::new(),
        };
        let mut finished: Vec<Option<Resp>> = Vec::new();
        for ((r, tw), res) in sp.prepared.into_iter().zip(results) {
            finished.push(Some(self.finish(r, tw, res)?));
        }
        Ok(sp
            .order
            .into_iter()
            .map(|o| {
                o.and_then(|i| finished.get_mut(i).and_then(Option::take))
                    .unwrap_or_else(|| Resp { status: "budget".into(), ..Resp::default() })
            })
            .collect())
    }

    /// Plusieurs jobs indépendants lancés ensemble (le moteur les répartit sur ses cœurs).
    fn request_many(&mut self, reqs: Vec<Req>) -> R<Vec<Resp>> {
        let mut prepared: Vec<(Req, f64, Value)> = Vec::new();
        let mut order: Vec<Option<usize>> = Vec::new();
        for r in reqs {
            match self.prepare(&r) {
                Some((payload, tw)) => {
                    order.push(Some(prepared.len()));
                    prepared.push((r, tw, payload));
                }
                None => order.push(None),
            }
        }
        let payloads: Vec<Value> = prepared.iter().map(|p| p.2.clone()).collect();
        let results = self.native.request_many("localJob", payloads);
        let mut finished: Vec<Option<Resp>> = Vec::new();
        for ((r, tw, _), res) in prepared.into_iter().zip(results) {
            finished.push(Some(self.finish(r, tw, res)?));
        }
        Ok(order
            .into_iter()
            .map(|o| o.and_then(|i| finished[i].take()).unwrap_or_else(|| Resp { status: "budget".into(), ..Resp::default() }))
            .collect())
    }

    /// `evaluate(candidates)` : rejoue chaque tracé nouveau à 110 et 130 km/h, puis choisit les cartes.
    fn evaluate(&mut self, candidates: &[String]) -> R<Evaluated> {
        if self.parallel > 1 {
            // Les rejeux 110 et 130 km/h de tous les nouveaux tracés sont indépendants : un seul lot.
            let mut fresh: Vec<(String, String)> = Vec::new();
            for full in candidates {
                let name = short_name(full).to_string();
                let geometry = self.data.get(full).map(geom_key).unwrap_or_default();
                if let Some(dup) = self.seen_geometry.get(&geometry) {
                    let dup = dup.clone();
                    if let Some(j) = self.jobs.last_mut() {
                        j.duplicate_of = Some(dup);
                    }
                    continue;
                }
                self.seen_geometry.insert(geometry, name.clone());
                fresh.push((full.clone(), name));
            }
            if self.remaining() >= 150.0 {
                let mut reqs = Vec::new();
                for (full, name) in &fresh {
                    for speed in [110.0, 130.0] {
                        let (no_h, no_t) = (self.p.no_highways || name == "extreme", self.p.no_tolls && !name.starts_with(MIX));
                        let max = (3000.0f64).min(self.remaining());
                        reqs.push(
                            Req::new(
                                "fixed",
                                format!("{name}-v{}", n(speed)),
                                if speed == 130.0 { "fast" } else { "thermal" },
                                speed,
                                no_h,
                                no_t,
                                max,
                            )
                            .last(full),
                        );
                    }
                }
                self.request_many(reqs)?;
            }
            for (full, name) in fresh {
                if self.data.contains_key(&format!("{full}-v110")) && self.data.contains_key(&format!("{full}-v130")) {
                    self.names.push(name);
                }
            }
            let ev = self.select_now()?;
            self.emit(&ev);
            return Ok(ev);
        }
        for full in candidates {
            let name = short_name(full).to_string();
            let geometry = self.data.get(full).map(geom_key).unwrap_or_default();
            if let Some(dup) = self.seen_geometry.get(&geometry) {
                let dup = dup.clone();
                if let Some(j) = self.jobs.last_mut() {
                    j.duplicate_of = Some(dup);
                }
                continue;
            }
            self.seen_geometry.insert(geometry, name.clone());
            for speed in [110.0, 130.0] {
                if self.remaining() < 150.0 {
                    break;
                }
                // Un détour d'échangeurs (`MIX`) emprunte des tronçons « péage » dont le tarif publié est 0 €.
                let no_h = self.p.no_highways || name == "extreme";
                let no_t = (self.p.no_tolls && !name.starts_with(MIX)) || name == "extreme";
                let max = (3000.0f64).min(self.remaining());
                self.request(
                    Req::new(
                        "fixed",
                        format!("{name}-v{}", n(speed)),
                        if speed == 130.0 { "fast" } else { "thermal" },
                        speed,
                        no_h,
                        no_t,
                        max,
                    )
                    .last(full),
                )?;
            }
            if self.data.contains_key(&format!("{full}-v110")) && self.data.contains_key(&format!("{full}-v130")) {
                self.names.push(name);
            }
        }
        let ev = self.select_now()?;
        self.emit(&ev);
        Ok(ev)
    }
}

/// Stratégie d'une carte, avec les détours d'échangeurs de son tracé (`bypasses`) s'il en a.
fn merged_strategy(card: Option<Map<String, Value>>, track: Option<&Map<String, Value>>) -> Option<Map<String, Value>> {
    let Some(mut s) = card else { return track.cloned() };
    if let Some(b) = track.and_then(|t| t.get("bypasses")) {
        s.insert("bypasses".into(), b.clone());
    }
    Some(s)
}

fn planned_routes(ev: &Evaluated, strategies: &HashMap<String, Map<String, Value>>) -> Vec<PlannedRoute> {
    ev.sel
        .cards
        .iter()
        .map(|c| {
            let name = ev.pool.get(c.candidate).map(|x| x.name.clone()).unwrap_or_default();
            let mut route = c.active.clone();
            route.label = match c.role {
                Role::Fast => "Le plus rapide",
                Role::Economy => "Éco",
                Role::Variant => "Variante",
                Role::Compromise => "Compromis",
            }
            .into();
            PlannedRoute {
                is_baseline: c.role == Role::Fast,
                selection_role: c.role.as_str().into(),
                selection_reasons: c.reason.iter().map(|s| s.to_string()).collect(),
                savings: Some(c.savings.clone()),
                time_tradeoff: c.time_tradeoff.clone(),
                routing_strategy: merged_strategy(c.strategy.clone(), strategies.get(&name)),
                routing_mix: routing_mix(&route),
                compromise_choice: c.choice.clone(),
                extremiling: None,
                rank: "",
                color: "",
                energy: costs::Consumption::default(),
                selection_name: name,
                route,
            }
        })
        .collect()
}

/// `HC.comparisonRoutes` pour des trajets déjà sélectionnés (`selectionVersion` courant) : ne garde que
/// les trajets autorisés au carburant complet, du plus économe au plus rapide, avec leur couleur.
pub fn comparison_routes(routes: Vec<PlannedRoute>, p: &Profile) -> Vec<PlannedRoute> {
    let mut selected: Vec<PlannedRoute> = routes
        .into_iter()
        .filter(|r| costs::allowed(&r.route, p) && consumption(&r.route, p).complete)
        .map(|mut r| {
            r.energy = consumption(&r.route, p);
            r
        })
        .collect();
    let order = |role: &str| match role {
        "economy" => 0,
        "compromise" => 1,
        "variant" => 2,
        "fast" => 3,
        _ => 4,
    };
    selected.sort_by_key(|r| order(&r.selection_role));
    for r in &mut selected {
        r.rank = match r.selection_role.as_str() {
            "economy" => "green",
            "fast" => "red",
            "variant" => "gray",
            _ => "orange",
        };
        r.color = match r.rank {
            "green" => "#218267",
            "red" => "#b94b43",
            "gray" => "#8d95a4",
            _ => "#bf851c",
        };
    }
    selected
}

/// `chooseParent` : candidat à élargir par une fenêtre de contournement (indice dans `pool`).
fn choose_parent(pool: &[Candidate], sel: &Selection, p: &Profile) -> Res<usize> {
    let Some(ref_i) = sel.reference else { return Err("pas de référence".into()) };
    let ref_c = &pool[ref_i];
    let ref_cost = cost_breakdown(&ref_c.normal, p);
    let comfort = 0.1f64.max(pool.iter().map(|c| local_share(&c.active)).fold(f64::INFINITY, f64::min) + 0.05);
    let mut inter: Vec<(usize, f64)> = Vec::new();
    for (i, c) in pool.iter().enumerate() {
        let price = cost_breakdown(&c.normal, p);
        if c.normal.roads.segments.iter().any(|s| s.toll)
            && price.complete
            && ref_cost.complete
            && price.total_euros.unwrap_or(f64::NAN) <= ref_cost.total_euros.unwrap_or(f64::NAN) - 0.25
            && local_share(&c.active) <= comfort
            && distinct(&c.active, &ref_c.active)?
        {
            inter.push((i, price.total_euros.unwrap_or(f64::NAN)));
        }
    }
    inter.sort_by(|a, b| crate::js::chain(&[a.1 - b.1]));
    if let Some(first) = inter.first() {
        return Ok(first.0);
    }
    Ok(sel.cards.iter().find(|c| c.role == Role::Compromise).map(|c| c.candidate).filter(|&i| i < pool.len()).unwrap_or(ref_i))
}

type Res<T> = Result<T, String>;

fn parse_points(p: &str) -> Vec<[f64; 2]> {
    p.split('|')
        .map(|s| {
            let mut it = s.split(',').map(|x| x.parse::<f64>().unwrap_or(f64::NAN));
            [it.next().unwrap_or(f64::NAN), it.next().unwrap_or(f64::NAN)]
        })
        .collect()
}

fn xy(from: &Value) -> LatLon {
    [from["lat"].as_f64().unwrap_or(f64::NAN), from["lon"].as_f64().unwrap_or(f64::NAN)]
}

/// Paramètres d'une recherche de découverte, tels que `Discovery::build` les transforme en requête moteur.
struct D {
    op: &'static str,
    last: String,
    nogo: String,
    time_weight: f64,
    toll_disutility: f64,
    toll: Option<bool>,
    max_ms: f64,
    heuristic: Option<f64>,
    cut: Option<(f64, f64)>,
}

impl D {
    fn new(max_ms: f64) -> Self {
        Self {
            op: "single",
            last: String::new(),
            nogo: String::new(),
            time_weight: 0.0,
            toll_disutility: 0.0,
            toll: None,
            max_ms,
            heuristic: None,
            cut: None,
        }
    }
}

/// Contexte de la découverte de variantes : budget de temps et référence servant à dimensionner les recherches.
struct Discovery<'a> {
    p: &'a Profile,
    cfg: &'a Policy,
    deadline: f64,
    reference_km: f64,
    reference_ms: f64,
    mix_seeds: &'a [mix_seeds::MixSeed],
    /// Désutilité du péage des mélanges (0 si les péages sont exclus).
    toll_d: f64,
}

impl Discovery<'_> {
    /// Temps restant avant l'échéance de découverte ou la fin du budget.
    fn left(&self, run: &Run) -> f64 {
        run.remaining().min(self.deadline - run.native.now_ms())
    }

    /// Reste-t-il assez de temps pour une recherche supplémentaire ?
    fn enough(&self, run: &Run) -> bool {
        self.left(run) > self.cfg.extra_estimate(self.reference_ms, self.reference_km)
    }

    /// Requête moteur d'une recherche ; `None` s'il ne reste pas assez de temps.
    fn build(&self, run: &Run, tag: &str, mode: &'static str, d: D) -> Option<Req> {
        let reserve = self.cfg.pair_reserve(self.reference_km) + 400.0;
        if self.left(run) < reserve + 200.0 {
            return None;
        }
        let toll = d.toll.unwrap_or(self.p.no_tolls);
        let max = d.max_ms.min(self.left(run) - reserve);
        let heuristic = d.heuristic.unwrap_or(match mode {
            "fast" => self.cfg.fast_h,
            "thermal" => self.cfg.eco_h,
            _ => self.cfg.balance_h,
        });
        let mut r = Req::new(d.op, tag, mode, 130.0, self.p.no_highways, toll, max).last(&d.last).nogo(&d.nogo);
        r.toll_disutility = d.toll_disutility;
        r.time_weight = Some(d.time_weight);
        r = r
            .extra("scout", json!(true))
            .extra("heuristic", json!(heuristic))
            .extra("spatialBias", json!(if mode == "fast" { 0.0 } else { self.cfg.spatial_bias }))
            .extra("accessRadius", json!(self.cfg.access_radius));
        if let Some((a, b)) = d.cut {
            r = r.extra("cutFromMeters", json!(a)).extra("cutToMeters", json!(b));
        }
        if run.anytime && self.cfg.km >= 150.0 && d.op == "single" {
            // Variantes : un tracé à ~1 % de l'optimal en ≤ 10 s vaut mieux qu'un tracé exact en 18 s (le délai rend le meilleur).
            r.max_ms = r.max_ms.min(10000.0);
            r = r.extra("anytime", json!(true)).extra("anytimeLevels", json!("2,1.5"));
        }
        if run.anytime && tag == "freeFast" {
            // La route sans péage est presque toujours l'Éco : sur un téléphone lent, l'abandonner au bout de 10 s
            // ferait proposer un Éco payant. Les premières cartes sont déjà affichées, elle peut prendre son temps.
            r.max_ms = 45000.0f64.min(self.left(run) - reserve);
        }
        Some(r)
    }

    /// Lance une recherche et évalue ses candidats.
    fn discover(&self, run: &mut Run, result: &mut Evaluated, tag: &str, mode: &'static str, d: D) -> R<()> {
        let Some(r) = self.build(run, tag, mode, d) else { return Ok(()) };
        let q = run.request(r)?;
        *result = run.evaluate(&q.names)?;
        Ok(())
    }

    /// Première vague en parallèle : les recherches indépendantes partent ensemble (dans l'ordre du mode séquentiel).
    fn first_wave_parallel(&self, run: &mut Run, result: &mut Evaluated) -> R<()> {
        // Première vague : les recherches indépendantes partent ensemble (dans l'ordre du mode séquentiel).
        let ref_has_toll = result.reference().is_some_and(|c| c.normal.roads.segments.iter().any(|s| s.toll));
        let mut jobs: Vec<Req> = Vec::new();
        let mut slow: Vec<Req> = Vec::new();
        let mut d = D::new(8500.0);
        d.heuristic = Some(self.cfg.eco_h);
        d.time_weight = self.cfg.eco_time;
        jobs.extend(self.build(run, "economy", "thermal", d));
        if self.enough(run) {
            let mut d = D::new(18000.0);
            d.time_weight = self.cfg.balance_time;
            d.toll_disutility = self.toll_d;
            jobs.extend(self.build(run, "balance", "compromise", d));
            if !self.p.no_tolls && ref_has_toll {
                let mut d = D::new(18000.0);
                d.toll = Some(true);
                slow.extend(self.build(run, "freeFast", "fast", d));
            }
            if !self.mix_seeds.is_empty() {
                let mut d = D::new(18000.0);
                d.nogo = self.mix_seeds[0].nogo.clone();
                d.heuristic = Some(1.0);
                slow.extend(self.build(run, "sectionMix0", "fast", d));
            }
            let mut d = D::new(18000.0);
            d.time_weight = 4.0;
            d.toll_disutility = self.toll_d;
            jobs.extend(self.build(run, "lowerCostBalance", "compromise", d));
            // Recherches normalement faites « au besoin » (sans Compromis trouvé) : avec des cœurs libres,
            // on les lance tout de suite plutôt que d'attendre pour savoir si elles servent.
            if run.parallel >= 3 {
                for (i, seed) in self.mix_seeds.iter().enumerate().take(3).skip(1) {
                    let mut d = D::new(12000.0);
                    d.nogo = seed.nogo.clone();
                    d.heuristic = Some(1.0);
                    slow.extend(self.build(run, &format!("sectionMix{i}"), "fast", d));
                }
                if !self.p.no_tolls {
                    let mut d = D::new(12000.0);
                    d.time_weight = 8.0;
                    d.toll_disutility = 0.08;
                    jobs.extend(self.build(run, "priceFrontier", "compromise", d));
                }
            }
        }
        // Les recherches longues partent en arrière-plan : les courtes sont évaluées et affichées sans les attendre.
        let pending = if slow.is_empty() { None } else { Some(run.spawn_requests(slow)?) };
        let mut names: Vec<String> = Vec::new();
        for q in run.request_many(jobs)? {
            names.extend(q.names);
        }
        *result = run.evaluate(&names)?;
        if let Some(sp) = pending {
            let mut names: Vec<String> = Vec::new();
            for q in run.collect_requests(sp)? {
                names.extend(q.names);
            }
            *result = run.evaluate(&names)?;
        }
        Ok(())
    }

    /// Première vague séquentielle : Éco, Compromis, Rapide gratuit, mélanges, puis moindre coût.
    fn first_wave_sequential(&self, run: &mut Run, result: &mut Evaluated) -> R<()> {
        let mut d = D::new(8500.0);
        d.heuristic = Some(self.cfg.eco_h);
        d.time_weight = self.cfg.eco_time;
        self.discover(run, result, "economy", "thermal", d)?;
        if self.enough(run) {
            let mut d = D::new(18000.0);
            d.time_weight = self.cfg.balance_time;
            d.toll_disutility = self.toll_d;
            self.discover(run, result, "balance", "compromise", d)?;
        }
        let eco_has_toll =
            result.sel.cards.iter().find(|c| c.role == Role::Economy).is_none_or(|c| c.active.roads.segments.iter().any(|s| s.toll));
        let ref_has_toll = result.reference().is_some_and(|c| c.normal.roads.segments.iter().any(|s| s.toll));
        if !self.p.no_tolls && eco_has_toll && ref_has_toll && self.enough(run) {
            let mut d = D::new(18000.0);
            d.toll = Some(true);
            self.discover(run, result, "freeFast", "fast", d)?;
        }
        if !self.mix_seeds.is_empty() && self.enough(run) {
            let mut d = D::new(18000.0);
            d.nogo = self.mix_seeds[0].nogo.clone();
            d.heuristic = Some(1.0);
            self.discover(run, result, "sectionMix0", "fast", d)?;
        }
        if self.enough(run) {
            let mut d = D::new(18000.0);
            d.time_weight = 4.0;
            d.toll_disutility = self.toll_d;
            self.discover(run, result, "lowerCostBalance", "compromise", d)?;
        }
        Ok(())
    }

    /// Mélanges supplémentaires, seulement si aucun Compromis n'a été trouvé.
    fn extra_mixes(&self, run: &mut Run, result: &mut Evaluated) -> R<()> {
        let has_compromise = |r: &Evaluated| r.sel.cards.iter().any(|c| c.role == Role::Compromise);
        // Déjà lancées dans la première vague ?
        let extra_done = run.parallel >= 3;
        for (i, seed) in self.mix_seeds.iter().enumerate().take(3).skip(1) {
            if extra_done || !self.enough(run) {
                break;
            }
            if !has_compromise(result) {
                let mut d = D::new(12000.0);
                d.nogo = seed.nogo.clone();
                d.heuristic = Some(1.0);
                self.discover(run, result, &format!("sectionMix{i}"), "fast", d)?;
            }
        }
        if !extra_done && !self.p.no_tolls && !has_compromise(result) && self.enough(run) {
            let mut d = D::new(12000.0);
            d.time_weight = 8.0;
            d.toll_disutility = 0.08;
            self.discover(run, result, "priceFrontier", "compromise", d)?;
        }
        Ok(())
    }

    /// Contournements locaux : fenêtres de la route parente, une à la fois ou par lots en parallèle.
    fn local_windows(&self, run: &mut Run, result: &mut Evaluated) -> R<()> {
        let mut attempted: Vec<LatLon> = Vec::new();
        let mut i = 0;
        while result.reference().is_some() {
            let pool = run.load();
            let parent = choose_parent(&pool, &result.sel, self.p)?;
            let all = windows(&pool[parent].normal, self.p.no_tolls, self.p.no_highways, &attempted);
            // En parallèle : jusqu'à 3 fenêtres éloignées de 5 km, du même parent, lancées ensemble.
            let want = if run.parallel > 1 { run.parallel.min(3) } else { 1 };
            let mut chosen: Vec<Window> = Vec::new();
            for w in all {
                if chosen.len() >= want {
                    break;
                }
                if chosen.iter().all(|c| crate::geo::distance(c.point, w.point) >= 5000.0) {
                    chosen.push(w);
                }
            }
            if chosen.is_empty() || self.left(run) < self.cfg.pair_reserve(self.reference_km) + 1300.0 {
                break;
            }
            let mut jobs: Vec<Req> = Vec::new();
            for w in &chosen {
                attempted.push(w.point);
                let mut d = D::new(12000.0);
                d.op = "splice";
                d.last = format!("{ID}-{}", pool[parent].name);
                d.nogo = w.nogo.clone();
                d.cut = Some((w.cut_from_meters, w.cut_to_meters));
                jobs.extend(self.build(run, &format!("local{i}"), "compromise", d));
                i += 1;
            }
            if jobs.len() == 1 {
                let q = run.request(jobs.pop().expect("job"))?;
                *result = run.evaluate(&q.names)?;
            } else if !jobs.is_empty() {
                let mut names: Vec<String> = Vec::new();
                for q in run.request_many(jobs)? {
                    names.extend(q.names);
                }
                *result = run.evaluate(&names)?;
            }
        }
        Ok(())
    }

    /// Première vague quand une autoroute payante est en jeu : les tracés francs (Éco, équilibre, sans péage) partent
    /// en arrière-plan pendant que le graphe des échangeurs découpe le Rapide. Faux si aucun péage n'est concerné.
    fn interchange_wave(&self, run: &mut Run, result: &mut Evaluated) -> R<bool> {
        let paid = result.reference().is_some_and(|c| c.normal.toll_quote.as_ref().and_then(|q| q.euros).is_some_and(|e| e > 0.0));
        if self.p.no_highways || !(paid || self.p.no_tolls) || self.reference_km < 25.0 {
            return Ok(false);
        }
        let mut jobs: Vec<Req> = Vec::new();
        let mut d = D::new(8500.0);
        d.heuristic = Some(self.cfg.eco_h);
        d.time_weight = self.cfg.eco_time;
        jobs.extend(self.build(run, "economy", "thermal", d));
        let mut d = D::new(12000.0);
        d.time_weight = self.cfg.balance_time;
        d.toll_disutility = self.toll_d;
        jobs.extend(self.build(run, "balance", "compromise", d));
        if !self.p.no_tolls {
            let mut d = D::new(12000.0);
            d.toll = Some(true);
            jobs.extend(self.build(run, "freeFast", "fast", d));
        }
        let pending = run.spawn_requests(jobs)?;
        let mixed = self.interchange_mixes(run, result, None);
        let mut names: Vec<String> = Vec::new();
        for q in run.collect_requests(pending)? {
            names.extend(q.names);
        }
        let mixed = mixed?;
        *result = run.evaluate(&names)?;
        Ok(mixed || self.p.no_tolls)
    }

    /// Graphe des échangeurs : calcule les détours locaux possibles le long du Rapide, puis assemble les meilleures
    /// combinaisons au tarif exact. Renvoie vrai si au moins un trajet composé a été ajouté.
    /// `more` : ce n'est pas la première fois, on assemble les combinaisons suivantes.
    fn interchange_mixes(&self, run: &mut Run, result: &mut Evaluated, more: Option<usize>) -> R<bool> {
        let Some(rc) = result.reference() else { return Ok(false) };
        let (mut name, mut backbone) = (rc.name.clone(), rc.normal.clone());
        if self.p.no_highways {
            return Ok(false);
        }
        if self.p.no_tolls {
            // Sans péage, le tracé à découper est quand même l'autoroute : ses morceaux gratuits valent de l'or.
            let mut d = D::new(9000.0);
            d.toll = Some(false);
            let Some(r) = self.build(run, &format!("{MIX}Ref"), "fast", d) else { return Ok(false) };
            let q = run.request(r)?;
            let Some(full) = q.names.first() else { return Ok(false) };
            backbone = build::route(&run.data[full], "ref", self.p, "reference", None)?;
            name = short_name(full).to_string();
        }
        let windows = interchanges::windows(&backbone, self.p.no_tolls);
        let last = format!("{ID}-{name}");
        let mut links: Vec<interchanges::Link> = Vec::new();
        for (b, batch) in windows.chunks(run.parallel.max(1) * 6).enumerate() {
            let mut reqs = Vec::new();
            for (i, w) in batch.iter().enumerate() {
                let mut d = D::new(6000.0);
                d.op = "bypass";
                d.toll = Some(false);
                d.time_weight = self.cfg.balance_time;
                d.last = last.clone();
                d.nogo = w.nogo.clone();
                d.cut = Some(w.cut);
                reqs.extend(self.build(run, &format!("{MIX}Link{b}x{i}"), "compromise", d));
            }
            if reqs.len() < batch.len() {
                break;
            }
            for (q, w) in run.request_many(reqs)?.into_iter().zip(batch) {
                let Some(raw) = q.names.first().and_then(|full| run.data.remove(full)) else { continue };
                if let Ok(route) = build::route(&raw, "détour", self.p, "reference", None) {
                    links.extend(interchanges::link(&q.names[0], w, &backbone, &route, self.p));
                }
            }
        }
        if std::env::var_os("HC_LINKS").is_some() {
            for l in &links {
                eprintln!(
                    "  détour {:<22} → {:<22} {:+5.1} min  carburant {:+.2} €  péage {:+.2} €  = {:.0} €/h",
                    l.window.exit,
                    l.window.entry,
                    l.seconds / 60.0,
                    l.fuel,
                    l.toll,
                    -(l.fuel + l.toll) / (l.seconds / 3600.0)
                );
            }
        }
        let max = if self.reference_km > 300.0 { 3 } else { 2 };
        let all = interchanges::combos(&backbone, &links, self.p, if self.p.no_tolls { 4 } else { max });
        let mut chosen = match more {
            None => interchanges::shortlist(&all, self.p.no_tolls),
            Some(round) => interchanges::next_best(&all, round),
        };
        let prefix = more.map_or(MIX.to_string(), |round| format!("{MIX}More{round}x"));
        if std::env::var_os("HC_LINKS").is_some() {
            for c in &chosen {
                let names: Vec<String> = c.links.iter().map(|&l| format!("{}→{}", links[l].window.exit, links[l].window.entry)).collect();
                eprintln!("  combinaison {:.0} min {:.2} € péage {:.2} : {}", c.seconds / 60.0, c.euros, c.toll, names.join(" + "));
            }
        }
        if self.p.no_tolls && all.first().is_some_and(|c| c.toll < 0.005) {
            chosen.clear();
        }
        let mut reqs = Vec::new();
        for (i, c) in chosen.iter().enumerate() {
            let mut d = D::new(4000.0);
            d.op = "compose";
            d.toll = Some(false);
            d.last = last.clone();
            let parts: Vec<Value> = c
                .links
                .iter()
                .map(|&l| json!({ "name": links[l].name, "cutFromMeters": links[l].window.cut.0, "cutToMeters": links[l].window.cut.1 }))
                .collect();
            reqs.extend(self.build(run, &format!("{prefix}{i}"), "compromise", d).map(|r| r.extra("parts", json!(parts))));
        }
        let composed = run.request_many(reqs)?;
        let mut names = Vec::new();
        for (c, q) in chosen.iter().zip(composed) {
            let Some(tag) = q.names.first().map(|f| short_name(f).to_string()) else { continue };
            let bypasses: Vec<Value> = c
                .links
                .iter()
                .map(|&l| {
                    let l = &links[l];
                    json!({ "exit": l.window.exit, "entry": l.window.entry, "euros": -(l.toll + l.fuel), "toll": -l.toll, "seconds": l.seconds })
                })
                .collect();
            let mut s = Map::new();
            s.insert("kind".into(), json!("interchange_mix"));
            s.insert("bypasses".into(), json!(bypasses));
            run.strategies.insert(tag.clone(), s);
            names.push(format!("{ID}-{tag}"));
        }
        if names.is_empty() {
            return Ok(false);
        }
        *result = run.evaluate(&names)?;
        Ok(true)
    }

    /// `alternatives` en production : les mêmes recherches, lancées ensemble et plus brèves. Une troisième route est
    /// un plus : elle ne doit pas doubler l'attente quand Éco et Rapide sont déjà là.
    fn alternatives_together(&self, run: &mut Run, result: &mut Evaluated) -> R<()> {
        let modes = |r: &Evaluated| {
            let roads: HashSet<usize> = r.sel.cards.iter().filter(|c| c.role != Role::Variant).map(|c| c.candidate).collect();
            roads.len()
        };
        let Some(rc) = result.reference().filter(|_| modes(result) < 3 && self.enough(run)) else { return Ok(()) };
        let route = rc.normal.clone();
        let total = route.geom.length();
        let mut d = D::new(6000.0);
        d.op = "pool";
        d.last = "2".into();
        // Au-delà, ce bassin n'aboutit pas dans son budget (mesuré sur 200 à 270 km).
        let short = self.reference_km < 120.0;
        let mut reqs: Vec<Req> = self.build(run, "diversePool", "fast", d).filter(|_| short).into_iter().collect();
        for (i, fraction) in [0.35, 0.6, 0.8].into_iter().enumerate() {
            let at = total * fraction;
            if at < 250.0 || total - at < 250.0 {
                continue;
            }
            let point = route.geom.point_at(at);
            let radius = if self.reference_km < 15.0 { 35.0 } else { 100.0 };
            let mut d = D::new(6000.0);
            d.nogo = format!("{},{},{}", n(point[1]), n(point[0]), n(radius));
            // Une déviation autour d'un point n'a pas besoin de l'heuristique la plus prudente sur un long trajet.
            d.heuristic = Some(if self.reference_km < 60.0 { 1.0 } else { self.cfg.fast_h });
            reqs.extend(self.build(run, &format!("alternative{i}"), "fast", d));
        }
        let names: Vec<String> = run.request_many(reqs)?.into_iter().flat_map(|q| q.names).collect();
        *result = run.evaluate(&names)?;
        Ok(())
    }

    /// En ville, pas de fenêtre autoroutière : vraies routes alternatives, puis une section évitée.
    fn alternatives(&self, run: &mut Run, result: &mut Evaluated) -> R<()> {
        if run.anytime {
            return self.alternatives_together(run, result);
        }
        if result.sel.cards.len() < 3 && self.enough(run) {
            let mut d = D::new(16000.0);
            d.op = "pool";
            d.last = "2".into();
            self.discover(run, result, "diversePool", "fast", d)?;
        }
        for (i, fraction) in [0.35, 0.6, 0.8].into_iter().enumerate() {
            if result.sel.cards.len() >= 3 || !self.enough(run) {
                break;
            }
            let Some(rc) = result.reference() else { break };
            let route = rc.normal.clone();
            let total = route.cumulative().last().copied().unwrap_or(f64::NAN);
            let dist = total * fraction;
            if dist < 250.0 || total - dist < 250.0 {
                continue;
            }
            let point = route.geom.point_at(dist);
            let radius = if self.reference_km < 15.0 { 35.0 } else { 100.0 };
            let mut d = D::new(10000.0);
            d.nogo = format!("{},{},{}", n(point[1]), n(point[0]), n(radius));
            d.heuristic = Some(1.0);
            self.discover(run, result, &format!("alternative{i}"), "fast", d)?;
        }
        Ok(())
    }
}

/// Données immuables d'un calcul, partagées par toutes les phases de `plan_inner`.
struct PlanInput<'a> {
    from: &'a Value,
    to: &'a Value,
    /// Profil de travail (sans `extreme`) et profil demandé.
    p: &'a Profile,
    profile: &'a Profile,
    cfg: &'a Policy,
    discovery_deadline: f64,
    key: &'a str,
    original_points: &'a str,
    extreme_requested: bool,
    more: Option<usize>,
}

impl Planner {
    /// `plan(from, to, profile, progress, onPartial)`. `from` et `to` sont les objets `{lat, lon, label}`
    /// du protocole. `start_heading` : cap de départ (`profile._startHeading`).
    #[allow(clippy::too_many_arguments)]
    pub fn plan(
        &mut self,
        native: &mut dyn Native,
        traffic: Option<&mut dyn Traffic>,
        from: &Value,
        to: &Value,
        profile: &Profile,
        start_heading: Option<f64>,
        killed: Arc<AtomicBool>,
        progress: &mut dyn FnMut(&str),
        mut on_partial: Option<&mut dyn FnMut(&Partial)>,
    ) -> R<PlanResult> {
        let extreme_requested = profile.extreme;
        let mut p = profile.clone();
        p.extreme = false;
        let budget = if extreme_requested { 150000.0 } else { 110000.0 };
        let start = native.now_ms();
        let (a, b) = (xy(from), xy(to));
        let original_points = format!("{},{}|{},{}", n(a[1]), n(a[0]), n(b[1]), n(b[0]));
        let key = reuse_key(a, b, &p);
        let more = self.more.take().filter(|_| !extreme_requested && start_heading.is_none());
        let reuse = if (extreme_requested || more.is_some()) && start_heading.is_none() {
            self.last_normal.clone().filter(|k| k.key == key && native.wall_ms() - k.at < REUSE_MS)
        } else {
            None
        };
        let cfg = policy(crate::geo::distance(a, b) / 1000.0, p.no_tolls, p.no_highways, 90000.0)?;
        let discovery_deadline = start + cfg.budget_ms;
        let mut run = Run {
            anytime: self.anytime,
            snapshot: self.on_snapshot.take(),
            last_sig: String::new(),
            parallel: self.parallel.max(1),
            native: &mut *native,
            traffic: match traffic {
                Some(t) => Some(&mut *t),
                None => None,
            },
            progress: &mut *progress,
            killed,
            p: p.clone(),
            start,
            budget,
            session: String::new(),
            points: original_points.clone(),
            start_heading,
            data: HashMap::new(),
            names: Vec::new(),
            jobs: Vec::new(),
            errors: Vec::new(),
            seen_geometry: HashMap::new(),
            strategies: HashMap::new(),
            route_cache: HashMap::new(),
        };
        let mut kept: Option<Kept> = None;
        let input = PlanInput {
            from,
            to,
            p: &p,
            profile,
            cfg: &cfg,
            discovery_deadline,
            key: &key,
            original_points: &original_points,
            extreme_requested,
            more,
        };
        let out = self.plan_inner(&mut run, &input, reuse, &mut kept, &mut on_partial);
        let killed = run.killed.load(Ordering::Relaxed);
        // `finally` : fermeture de la session (en gardant les tracés bruts du plan normal).
        if !run.session.is_empty() {
            let mut payload = json!({ "session": run.session });
            if let Some(k) = &kept {
                payload["keep"] = json!(k.names.iter().map(|x| format!("{ID}-{x}")).collect::<Vec<_>>());
            }
            if let Ok(end) = run.native.request("localEnd", payload)
                && let Some(k) = kept
                && end["kept"].as_u64() == Some(k.names.len() as u64)
            {
                self.last_normal = Some(k);
            }
        }
        match out {
            Err(e) if killed => Err(if e.cancelled { e } else { cancelled() }),
            other => other,
        }
    }

    /// Déroulé d'un calcul : session → (reprise | recherche) → sélection → résultat.
    fn plan_inner(
        &mut self,
        run: &mut Run,
        input: &PlanInput,
        reuse: Option<Kept>,
        kept_out: &mut Option<Kept>,
        on_partial: &mut Option<&mut dyn FnMut(&Partial)>,
    ) -> R<PlanResult> {
        let opened = Self::open_session(run, input, reuse.as_ref())?;
        let reused = reuse.filter(|r| opened["reused"].as_u64() == Some(r.names.len() as u64));
        let mut snapping: Option<Value> = None;
        match reused {
            Some(r) => Self::resume(run, r, &mut snapping)?,
            None => {
                self.search(run, input, &mut snapping, on_partial)?;
            }
        }
        if let Some(round) = input.more {
            Self::search_more(run, input, round)?;
        }
        let result = run.select_now()?;
        self.finalize(run, input, result, snapping, kept_out)
    }

    /// « Chercher d'autres compromis » (`HCCompromise.search`) : combinaisons d'échangeurs pas encore essayées, sections
    /// payantes évitées ailleurs, et d'autres prix du temps et du péage. `round` décale ce qui est essayé.
    fn search_more(run: &mut Run, input: &PlanInput, round: usize) -> R<()> {
        (run.progress)("Recherche d'autres compromis…");
        let p = input.p;
        // Les tracés repris comptent comme déjà vus : les retrouver ne coûte pas deux rejeux.
        for name in run.names.clone() {
            if let Some(raw) = run.data.get(&format!("{ID}-{name}")) {
                run.seen_geometry.insert(geom_key(raw), name);
            }
        }
        let mut result = run.select_now()?;
        let Some((km, reference)) = result.reference().map(|c| (c.normal.km, c.normal.clone())) else { return Ok(()) };
        let seeds = if p.no_tolls || p.no_highways { Vec::new() } else { mix_seeds::seeds(&reference, 6) };
        let toll_d = if p.no_tolls { 0.0 } else { 0.03 };
        let deadline = run.native.now_ms() + MORE_MS;
        let d = Discovery { p, cfg: input.cfg, deadline, reference_km: km, reference_ms: 1000.0, mix_seeds: &seeds, toll_d };
        if !p.no_tolls {
            d.interchange_mixes(run, &mut result, Some(round))?;
        }
        let tolls = if p.no_tolls || p.no_highways { [0.0; 4] } else { [0.03, 0.03, 0.06, 0.12] };
        let mut jobs: Vec<Req> = Vec::new();
        for i in 0..2 {
            let k = (round * 2 + i) % 4;
            let mut q = D::new(8000.0);
            q.time_weight = [8.0, 12.0, 8.0, 4.0][k];
            q.toll_disutility = tolls[k];
            jobs.extend(d.build(run, &format!("more{round}Mix{i}"), "compromise", q));
        }
        if let Some(seed) = (!seeds.is_empty()).then(|| &seeds[(round + 3) % seeds.len()]) {
            let mut q = D::new(8000.0);
            q.nogo = seed.nogo.clone();
            jobs.extend(d.build(run, &format!("more{round}Section"), "fast", q));
        }
        let names: Vec<String> = run.request_many(jobs)?.into_iter().flat_map(|q| q.names).collect();
        run.evaluate(&names)?;
        Ok(())
    }

    /// `localBegin` : ouvre (ou reprend) la session du moteur.
    fn open_session(run: &mut Run, input: &PlanInput, reuse: Option<&Kept>) -> R<Value> {
        let mut begin = json!({ "from": input.from, "to": input.to, "profile": profile_json(input.p) });
        if let Some(r) = reuse {
            begin["reuse"] = json!(r.session);
        }
        let opened = run.native.request("localBegin", begin)?;
        run.session =
            opened["session"].as_str().filter(|s| !s.is_empty()).ok_or_else(|| String::from("Session de calcul indisponible"))?.to_string();
        run.check_killed()?;
        Ok(opened)
    }

    /// Repart des itinéraires conservés du calcul précédent (même trajet, même profil).
    fn resume(run: &mut Run, r: Kept, snapping: &mut Option<Value>) -> R<()> {
        (run.progress)("Reprise des itinéraires déjà trouvés…");
        for (k, v) in &r.data {
            run.data.insert(k.clone(), v.clone());
        }
        for (k, v) in &r.strategies {
            run.strategies.insert(k.clone(), v.clone());
        }
        run.names.extend(r.names.iter().cloned());
        run.points = r.points.clone();
        *snapping = r.snapping.clone();
        run.select_now()?;
        Ok(())
    }

    /// Recherche complète : référence, trafic, découverte des variantes, trafic des variantes.
    fn search(
        &mut self,
        run: &mut Run,
        input: &PlanInput,
        snapping: &mut Option<Value>,
        on_partial: &mut Option<&mut dyn FnMut(&Partial)>,
    ) -> R<Evaluated> {
        let (p, cfg) = (input.p, input.cfg);
        let (q, mut result) = Self::find_reference(run, input, on_partial)?;
        Self::refresh_corridor_traffic(run, &mut result)?;
        if q.names.is_empty() && q.error.as_deref().is_some_and(|e| e.contains("island")) && run.remaining() > 6000.0 {
            self.snap_destination(run, p, cfg, input.original_points, snapping, &mut result)?;
        }
        let seed_route: Option<Route> =
            result.reference().map(|c| c.normal.clone()).or_else(|| run.load().first().map(|c| c.normal.clone()));
        let mix_seeds = match &seed_route {
            Some(r) if !p.no_tolls && !p.no_highways => mix_seeds::seeds(r, 5),
            _ => Vec::new(),
        };
        if let Some(sr) = &seed_route {
            Self::traffic_bypass(run, input, sr, &mut result)?;
        }
        if result.reference().is_some() {
            self.discover_all(run, p, cfg, input.discovery_deadline, &mut result, &mix_seeds)?;
        }
        Self::refresh_variant_traffic(run, input, &mut result)?;
        Ok(result)
    }

    /// Le Rapide de référence (avec, en « anytime », un Rapide approché affiché pendant la vraie recherche).
    fn find_reference(run: &mut Run, input: &PlanInput, on_partial: &mut Option<&mut dyn FnMut(&Partial)>) -> R<(Resp, Evaluated)> {
        let (p, cfg) = (input.p, input.cfg);
        let long_anytime = run.anytime && cfg.km >= 150.0;
        let fast_req = |max: f64| {
            let r = Req::new("single", "fast", "fast", 130.0, p.no_highways, p.no_tolls, max);
            let r = r.extra("scout", json!(true)).extra("heuristic", json!(cfg.fast_h));
            if long_anytime { r.extra("anytime", json!(true)).extra("anytimeLevels", json!("2,1.5")) } else { r }
        };
        let partial =
            |c: &Candidate| Partial { route: c.normal.clone(), selection_name: c.name.clone(), plan_key: costs::rules(input.profile).key };
        let quick_on = run.anytime && !input.extreme_requested && cfg.km >= 100.0;
        let spawned = if quick_on { Some(run.spawn_requests(vec![fast_req(cfg.fast_cap)])?) } else { None };
        if quick_on {
            let max = (8000.0f64).min(cfg.fast_cap);
            let quick = Req::new("single", "fastQuick", "fast", 130.0, p.no_highways, p.no_tolls, max)
                .extra("scout", json!(true))
                .extra("heuristic", json!(cfg.fast_h * 2.0));
            if let Ok(q) = run.request(quick)
                && !q.names.is_empty()
            {
                let ev = run.evaluate(&q.names)?;
                if let (Some(cb), Some(rc)) = (on_partial.as_deref_mut(), ev.reference()) {
                    cb(&partial(rc));
                }
                run.forget_candidate("fastQuick");
            }
        }
        let mut q = match spawned {
            Some(sp) => run.collect_requests(sp)?.pop().unwrap_or_default(),
            None => run.request(fast_req(cfg.fast_cap))?,
        };
        // Une seule relance d'une référence qui a échoué, jamais un plafond de durée de trajet.
        if q.names.is_empty() && is_timeout(q.error.as_deref().unwrap_or("")) && run.remaining() > 25000.0 {
            let max = cfg.fast_retry.min(run.remaining() - 10000.0);
            q = run.request(fast_req(max))?;
        }
        let result = run.evaluate(&q.names)?;
        if let (Some(cb), Some(rc)) = (on_partial.as_deref_mut(), result.reference())
            && !input.extreme_requested
        {
            cb(&partial(rc));
        }
        Ok((q, result))
    }

    /// Mesures de trafic sur les corridors des premiers trajets, puis nouvelle sélection.
    fn refresh_corridor_traffic(run: &mut Run, result: &mut Evaluated) -> R<()> {
        if run.traffic.is_none() {
            return Ok(());
        }
        let pool = run.load();
        if pool.is_empty() {
            return Ok(());
        }
        (run.progress)("Mesures de trafic sur les corridors…");
        let routes: Vec<&Route> = pool.iter().map(|c| &c.normal).collect();
        if let Some(t) = run.traffic.as_deref_mut() {
            // Le trafic est facultatif : une panne (statut « indisponible ») ne doit pas faire échouer le calcul.
            let _ = t.refresh(&routes, 0, 6);
        }
        *result = run.select_now()?;
        Ok(())
    }

    /// Si le trafic signale un tronçon à éviter sur la référence, cherche un Rapide qui le contourne.
    fn traffic_bypass(run: &mut Run, input: &PlanInput, seed: &Route, result: &mut Evaluated) -> R<()> {
        if run.traffic.is_none() || run.remaining() <= 14000.0 {
            return Ok(());
        }
        let bypass = run.traffic.as_deref().map(|t| t.avoid(seed)).and_then(|v| v.into_iter().next());
        if let Some(bypass) = bypass {
            let p = input.p;
            let max = (10000.0f64).min(run.remaining() - 4000.0);
            let q = run.request(Req::new("single", "trafficFirst", "fast", 130.0, p.no_highways, p.no_tolls, max).nogo(&bypass))?;
            *result = run.evaluate(&q.names)?;
        }
        Ok(())
    }

    /// Trafic des variantes trouvées, puis jusqu'à deux détours des pires retards.
    fn refresh_variant_traffic(run: &mut Run, input: &PlanInput, result: &mut Evaluated) -> R<()> {
        if run.traffic.is_none() {
            return Ok(());
        }
        let pool = run.load();
        if pool.is_empty() {
            return Ok(());
        }
        let p = input.p;
        (run.progress)("Actualisation du trafic des variantes…");
        let routes: Vec<&Route> = pool.iter().take(4).map(|c| &c.normal).collect();
        if let Some(t) = run.traffic.as_deref_mut() {
            let _ = t.refresh(&routes, 0, 6);
        }
        *result = run.select_now()?;
        let pool = run.load();
        let mut by_delay: Vec<&Candidate> = pool.iter().collect();
        by_delay.sort_by(|a, b| {
            let d = |c: &Candidate| c.normal.traffic.as_ref().and_then(|t| t.delay_seconds).unwrap_or(0.0);
            crate::js::chain(&[d(b) - d(a)])
        });
        let avoids = match (by_delay.first(), run.traffic.as_deref()) {
            (Some(c), Some(t)) => t.avoid(&c.normal),
            _ => Vec::new(),
        };
        for (i, avoid) in avoids.iter().take(2).enumerate() {
            if run.remaining() <= 9000.0 {
                break;
            }
            let max = (13000.0f64).min(run.remaining() - 4000.0);
            let mode = if i > 0 { "compromise" } else { "fast" };
            let mut r = Req::new("single", format!("trafficMix{i}"), mode, 130.0, p.no_highways, p.no_tolls, max).nogo(avoid);
            r.time_weight = Some(if i > 0 { 4.0 } else { 0.0 });
            let q = run.request(r)?;
            *result = run.evaluate(&q.names)?;
        }
        Ok(())
    }

    /// Cartes finales, Extremiling éventuel, état à conserver pour un prochain calcul, résultat.
    fn finalize(
        &mut self,
        run: &mut Run,
        input: &PlanInput,
        result: Evaluated,
        snapping: Option<Value>,
        kept_out: &mut Option<Kept>,
    ) -> R<PlanResult> {
        let (p, extreme_requested) = (input.p, input.extreme_requested);
        if result.sel.cards.is_empty() {
            return Err(
                format!("Aucun trajet complet compatible avec les options. {}", run.errors.last().cloned().unwrap_or_default()).into()
            );
        }
        let mut routes = planned_routes(&result, &run.strategies);
        let reference = result.reference().map(|c| Reference {
            route: c.normal.clone(),
            plan_key: costs::rules(input.profile).key,
            version: costs::VERSION,
            label: if p.no_highways { "Le plus rapide sans autoroute".into() } else { "Le plus rapide · options respectées".into() },
        });
        if extreme_requested {
            routes = vec![self.extremiling(run, p, input.cfg, &result)?];
        }
        run.check_killed()?;
        if !extreme_requested && run.start_heading.is_none() {
            *kept_out = Some(Self::keep_for_reuse(run, input.key, &snapping));
        }
        let routes = comparison_routes(routes, p);
        let candidates = run.load().len();
        Ok(PlanResult {
            routes,
            reference,
            compromise_options: if extreme_requested { Vec::new() } else { result.sel.compromise_options.clone() },
            errors: if result.sel.complete { Vec::new() } else { run.errors.clone() },
            jobs: run.jobs.clone(),
            snapping,
            complete: result.sel.complete,
            elapsed_ms: run.native.now_ms() - run.start,
            candidates,
        })
    }

    /// Ce qu'un prochain calcul du même trajet peut reprendre : tracés bruts, stratégies, points.
    fn keep_for_reuse(run: &mut Run, key: &str, snapping: &Option<Value>) -> Kept {
        let pool = run.load();
        let keep_names: Vec<String> = pool.iter().map(|c| c.name.clone()).collect();
        let stems: Vec<String> = keep_names.iter().map(|x| format!("{ID}-{x}")).collect();
        Kept {
            key: key.to_string(),
            at: run.native.wall_ms(),
            session: run.session.clone(),
            names: keep_names.clone(),
            points: run.points.clone(),
            snapping: snapping.clone(),
            strategies: run.strategies.iter().filter(|(n, _)| keep_names.contains(n)).map(|(k, v)| (k.clone(), v.clone())).collect(),
            data: run
                .data
                .iter()
                .filter(|(k, _)| stems.iter().any(|s| *k == s || k.starts_with(&format!("{s}-v"))))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        }
    }

    /// Destination en zone piétonne : cherche un accès voiture en anneaux de plus en plus larges (≤ 500 m).
    fn snap_destination(
        &mut self,
        run: &mut Run,
        p: &Profile,
        cfg: &Policy,
        original_points: &str,
        snapping: &mut Option<Value>,
        result: &mut Evaluated,
    ) -> R<()> {
        let original = parse_points(original_points);
        let (lon, lat) = (original[1][0], original[1][1]);
        let scales = [111320.0 * (lat * std::f64::consts::PI / 180.0).cos(), 111320.0];
        let mut attempts = 0u32;
        let mut best_target_probe: Option<String> = None;
        let mut rings: Vec<[f64; 2]> = Vec::new();
        for r in [80.0, 160.0, 320.0, 500.0] {
            for (e, nn) in [(1.0f64, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7)] {
                if r <= 160.0 || e.abs() != 0.7 {
                    rings.push([e * r, nn * r]);
                }
            }
        }
        let probe_ms = |run: &Run| (4000.0f64).max(cfg.fast_cap).min(run.remaining() * 0.3);
        let snap = |run: &mut Run, attempts: u32, max: f64| -> R<Resp> {
            let r = Req::new("single", format!("fastSnap{attempts}"), "fast", 130.0, p.no_highways, p.no_tolls, max);
            // Même réglage que la recherche normale (`find_reference`) : le JS repartait sans éclaireur.
            run.request(if run.anytime { r.extra("scout", json!(true)).extra("heuristic", json!(cfg.fast_h)) } else { r })
        };
        for [east, north] in rings {
            if run.remaining() < 4000.0 || run.killed.load(Ordering::Relaxed) {
                break;
            }
            attempts += 1;
            run.points =
                format!("{},{}|{},{}", n(original[0][0]), n(original[0][1]), n(lon + east / scales[0]), n(lat + north / scales[1]));
            // Sur un long trajet, un premier tracé approché répond tout de suite : la carte n'attend pas l'exact.
            if run.anytime && cfg.km >= 100.0 && snapping.is_none() {
                let quick = Req::new("single", "fastQuick", "fast", 130.0, p.no_highways, p.no_tolls, (8000.0f64).min(cfg.fast_cap))
                    .extra("scout", json!(true))
                    .extra("heuristic", json!(cfg.fast_h * 2.0));
                let q = run.request(quick)?;
                if !q.names.is_empty() {
                    run.evaluate(&q.names)?;
                    run.forget_candidate("fastQuick");
                }
            }
            let max = probe_ms(run);
            let mut t = snap(run, attempts, max)?;
            if t.error.as_deref().is_some_and(|e| e.contains("no track found")) && best_target_probe.is_none() {
                best_target_probe = Some(run.points.clone());
            }
            if t.names.is_empty() && is_timeout(t.error.as_deref().unwrap_or("")) && run.remaining() > 15000.0 {
                attempts += 1;
                let max = cfg.fast_retry.min(run.remaining() - 10000.0);
                let longer = snap(run, attempts, max)?;
                t.names = longer.names;
                t.error = longer.error;
            }
            if let Some(first) = t.names.first() {
                let coords = run.data[first]["features"][0]["geometry"]["coordinates"].clone();
                let end = coords.as_array().and_then(|c| c.last()).cloned().unwrap_or(Value::Null);
                let (el, ela) = (end[0].as_f64().unwrap_or(f64::NAN), end[1].as_f64().unwrap_or(f64::NAN));
                let metres = crate::geo::distance([lat, lon], [ela, el]);
                if metres <= 600.0 {
                    *snapping = Some(json!({
                        "requested": [lat, lon], "roadArrival": [ela, el], "metres": metres,
                        "attempts": attempts, "explicitNearbyCarArrival": true,
                    }));
                    *result = run.evaluate(&t.names)?;
                    break;
                }
            }
        }
        if snapping.is_none()
            && let Some(probe) = best_target_probe
        {
            let target = probe.split('|').nth(1).unwrap_or("").to_string();
            let scales_a = [111320.0 * (original[0][1] * std::f64::consts::PI / 180.0).cos(), 111320.0];
            for [east, north] in [[80.0, 0.0], [-80.0, 0.0], [0.0, 80.0], [0.0, -80.0], [120.0, 80.0], [-120.0, -80.0]] {
                if run.remaining() < 4000.0 || run.killed.load(Ordering::Relaxed) {
                    break;
                }
                attempts += 1;
                run.points = format!("{},{}|{target}", n(original[0][0] + east / scales_a[0]), n(original[0][1] + north / scales_a[1]));
                let max = probe_ms(run);
                let t = snap(run, attempts, max)?;
                if let Some(first) = t.names.first() {
                    let coords = run.data[first]["features"][0]["geometry"]["coordinates"].as_array().cloned().unwrap_or_default();
                    let (s, e) = (coords.first().cloned().unwrap_or(Value::Null), coords.last().cloned().unwrap_or(Value::Null));
                    let f = |v: &Value, i: usize| v[i].as_f64().unwrap_or(f64::NAN);
                    let da = crate::geo::distance([original[0][1], original[0][0]], [f(&s, 1), f(&s, 0)]);
                    let db = crate::geo::distance([lat, lon], [f(&e, 1), f(&e, 0)]);
                    if da <= 600.0 && db <= 600.0 {
                        *snapping = Some(json!({
                            "origin": { "requested": [original[0][1], original[0][0]], "roadArrival": [f(&s, 1), f(&s, 0)], "metres": da },
                            "destination": { "requested": [lat, lon], "roadArrival": [f(&e, 1), f(&e, 0)], "metres": db },
                            "attempts": attempts, "explicitNearbyCarArrival": true,
                        }));
                        *result = run.evaluate(&t.names)?;
                        break;
                    }
                }
            }
        }
        if snapping.is_none() {
            run.points = original_points.to_string();
        }
        Ok(())
    }

    /// Découverte bornée des corridors économes, des mélanges péage/gratuit et des contournements locaux.
    fn discover_all(
        &mut self,
        run: &mut Run,
        p: &Profile,
        cfg: &Policy,
        deadline: f64,
        result: &mut Evaluated,
        mix_seeds: &[mix_seeds::MixSeed],
    ) -> R<()> {
        let (reference_km, reference_ms) = {
            let r = result.reference().expect("référence");
            (r.normal.km, run.jobs.first().map(|j| j.ms).filter(|m| *m != 0.0).unwrap_or(1000.0))
        };
        let toll_d = if p.no_tolls { 0.0 } else { 0.03 };
        let d = Discovery { p, cfg, deadline, reference_km, reference_ms, mix_seeds, toll_d };
        // En production, le graphe des échangeurs remplace les fenêtres et les mélanges posés à l'aveugle.
        if run.anytime && d.interchange_wave(run, result)? {
            return d.alternatives(run, result);
        }
        if run.parallel > 1 {
            d.first_wave_parallel(run, result)?;
        } else {
            d.first_wave_sequential(run, result)?;
        }
        d.extra_mixes(run, result)?;
        d.local_windows(run, result)?;
        d.alternatives(run, result)
    }

    /// Extremiling : rejoue les graines en allure adaptée (70 km/h), explore, puis garde le meilleur
    /// coût vérifié face à Éco.
    fn extremiling(&mut self, run: &mut Run, p: &Profile, cfg: &Policy, result: &Evaluated) -> R<PlannedRoute> {
        let pool = run.load();
        let actives: Vec<&Route> = pool.iter().map(|c| &c.active).collect();
        let eco_idx = result.sel.cards.iter().find(|c| c.role == Role::Economy).map(|c| c.candidate).filter(|&i| i < pool.len());
        let eco: &Route = match eco_idx {
            Some(i) => &pool[i].active,
            None => {
                extreme::cheapest(&actives, p).ok_or_else(|| PlanError::from("Aucune base Éco complète pour Extremiling.".to_string()))?
            }
        };
        let fast_route = result.reference().map(|c| &c.normal);
        let same = |a: &Route, b: &Route| distinct(a, b).map(|d| !d);
        let off_fast = |r: &Route| -> R<bool> {
            Ok(match fast_route {
                None => true,
                Some(f) => !same(r, f)? || same(r, eco)?,
            })
        };
        let mut evaluated: Vec<Value> = Vec::new();
        let mut replayed: HashSet<String> = HashSet::new();
        let mut extra: Vec<Route> = Vec::new();
        let seeds = extreme::seeds(&actives, Some(eco), p, usize::MAX);
        let seed_idx: Vec<usize> = seeds.iter().filter_map(|s| pool.iter().position(|c| std::ptr::eq(&c.active, *s))).collect();
        let heuristic = (1.0f64).max((cfg.eco_h * 0.7) / (0.7 + cfg.eco_time));
        macro_rules! replay {
            ($full:expr, $name:expr) => {{
                let (full, name): (String, String) = ($full, $name);
                if run.data.contains_key(&full) && run.remaining() >= 250.0 {
                    let geometry = geom_key(&run.data[&full]);
                    if replayed.insert(geometry.clone()) {
                        let tag = format!("{name}-extreme");
                        let max = (4500.0f64).min(run.remaining());
                        run.request(
                            Req::new("fixed", tag.clone(), "thermal", 70.0, p.no_highways, p.no_tolls, max).last(&full).extra("drivingPolicy", json!(2)),
                        )?;
                        if let Some(raw) = run.data.get(&format!("{ID}-{tag}")).cloned() {
                            if geom_key(&run.data[&full]) == geom_key(&raw) {
                                match build::route(&raw, "Extremiling", p, "extreme", None) {
                                    Ok(mut r) => {
                                        if costs::allowed(&r, p) && off_fast(&r)? {
                                            if let Some(t) = run.traffic.as_deref_mut() {
                                                t.apply(&mut r, p, None);
                                            }
                                            evaluated.push(json!({ "name": name, "seconds": r.seconds, "km": r.km, "liters": r.native_fuel.liters }));
                                            extra.push(r);
                                        }
                                    }
                                    Err(e) => run.errors.push(e),
                                }
                            }
                        }
                    }
                }
            }};
        }
        for &i in seed_idx.iter().take(3) {
            replay!(format!("{ID}-{}", pool[i].name), pool[i].name.clone());
        }
        let explore = |run: &mut Run, tag: String, toll: bool, tolld: f64, max: f64| -> R<Vec<String>> {
            let mut r = Req::new("single", tag, "thermal", 70.0, p.no_highways, toll, max);
            r.toll_disutility = tolld;
            r.time_weight = Some(0.0);
            let r = r
                .extra("drivingPolicy", json!(2))
                .extra("scout", json!(true))
                .extra("heuristic", json!(heuristic))
                .extra("spatialBias", json!(cfg.spatial_bias))
                .extra("accessRadius", json!(cfg.access_radius));
            Ok(run.request(r)?.names)
        };
        if run.remaining() > 5500.0 {
            let max = (16000.0f64).min(run.remaining() - 4500.0);
            let names = explore(run, "extremeSearch".into(), p.no_tolls, 0.0, max)?;
            for full in names {
                let name = short_name(&full).to_string();
                replay!(full, name);
            }
        }
        if !p.no_tolls && run.remaining() > 5500.0 {
            let max = (16000.0f64).min(run.remaining() - 4500.0);
            let names = explore(run, "extremeFree".into(), true, 0.0, max)?;
            for full in names {
                let name = short_name(&full).to_string();
                replay!(full, name);
            }
        }
        if !p.no_tolls {
            for (i, td) in [0.04, 0.12].into_iter().enumerate() {
                if run.remaining() < 6500.0 {
                    break;
                }
                let max = (12000.0f64).min(run.remaining() - 4500.0);
                let names = explore(run, format!("extremeHybrid{i}"), false, td, max)?;
                for full in names {
                    let name = short_name(&full).to_string();
                    replay!(full, name);
                }
            }
        }
        for &i in seed_idx.iter().skip(3) {
            if run.remaining() < 1000.0 {
                break;
            }
            replay!(format!("{ID}-{}", pool[i].name), pool[i].name.clone());
        }
        let mut options: Vec<&Route> = vec![eco];
        for r in &actives {
            if off_fast(r)? {
                options.push(r);
            }
        }
        options.extend(extra.iter());
        let selected = extreme::choose(&options, eco, p);
        let mut route = selected.route.clone();
        route.label = "Extremiling".into();
        let strategy: Option<Map<String, Value>> = None;
        Ok(PlannedRoute {
            is_baseline: false,
            selection_role: "economy".into(),
            selection_name: "extremiling".into(),
            selection_reasons: vec![
                if selected.fallback { "eco-retained-no-verified-improvement" } else { "verified-lower-total-cost" }.into(),
            ],
            savings: None,
            time_tradeoff: None,
            routing_strategy: strategy,
            routing_mix: routing_mix(&route),
            compromise_choice: None,
            extremiling: Some(selected.diagnostic.clone()),
            rank: "",
            color: "",
            energy: costs::Consumption::default(),
            route,
        })
    }
}
