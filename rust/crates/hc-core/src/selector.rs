//! Choix des cartes Rapide / Éco / Compromis (`route-selector.js`, version enveloppée par `create`)
//! et variantes de Compromis (`compromise-options.js` : `choices` et `apply`).
//!
//! Les candidats sont ceux du planificateur : `active` (trajet recalculé à l'allure Éco), `normal`
//! (allure Rapide), `balanced` (Compromis déjà recherché, s'il existe). Les nombres manquants du JS
//! (`undefined`, coût inconnu) deviennent `NaN` ou `None` : les comparaisons restent fausses comme en JS.
//! Les cartes référencent les candidats par index (`candidate`).
//!
//! Écarts connus : `localeCompare` (départages de noms) est remplacé par l'ordre des unités UTF-16.

use crate::costs::{CostBreakdown, allowed, cost_breakdown};
use crate::geo::{distinct_corridor, overlap};
use crate::js::{chain, utf16_cmp};
use crate::objectives;
use crate::profile::Profile;
use crate::quality;
use crate::route::Route;
use serde_json::{Map, Value, json};
use std::cmp::Ordering;
use std::collections::HashSet;

pub type Res<T> = Result<T, String>;

#[derive(Clone, Debug)]
pub struct Candidate {
    pub name: String,
    pub active: Route,
    pub normal: Route,
    pub balanced: Option<Route>,
    /// `D` : distance annoncée (départage des références).
    pub d: f64,
}

/// `distinct(a, b)` sur deux trajets (`HCSelector.distinct`).
pub fn distinct(x: &Route, y: &Route) -> Res<bool> {
    let (cx, cy) = (x.coordinates(), y.coordinates());
    if !cx.is_empty() && cx.len() == cy.len() && cx.iter().zip(cy).all(|(p, q)| (p[0] - q[0]).abs() < 1e-7 && (p[1] - q[1]).abs() < 1e-7) {
        return Ok(false);
    }
    if distinct_corridor(&x.geom, x.km, &y.geom, y.km)? {
        return Ok(true);
    }
    if cx.is_empty() || cy.is_empty() {
        return Ok(false);
    }
    let m = x.km.min(y.km);
    let radius = if m < 15.0 { 25.0 } else { 60.0 };
    let shared = overlap(&x.geom, &y.geom, radius)?.min(overlap(&y.geom, &x.geom, radius)?);
    let div = m * (1.0 - shared);
    Ok(shared < 0.98 && div > (if m < 15.0 { 0.1f64 } else { 0.8 }).max(3.0f64.min(m * 0.025)))
}

/// `localShare(r)` : part des voies locales hors accès aux extrémités.
pub fn local_share(r: &Route) -> f64 {
    let total = r.cumulative().last().copied().unwrap_or(f64::NAN);
    let access = 500.0f64.min(total * 0.15);
    let length = 1.0f64.max(total - 2.0 * access);
    let mut local = 0.0;
    for s in &r.roads.segments {
        let big = matches!(s.road_class.as_str(), "motorway" | "trunk" | "primary" | "secondary" | "tertiary");
        if !big || s.narrow {
            local += 0.0f64.max(s.to.min(total - access) - s.from.max(access));
        }
    }
    local / length
}

/// Mémorise `distinct` entre candidats (la comparaison de couloirs est la partie chère).
struct Distinct<'a> {
    routes: Vec<&'a Route>,
    memo: std::collections::HashMap<(usize, usize), bool>,
}

impl<'a> Distinct<'a> {
    fn new(routes: Vec<&'a Route>) -> Self {
        Self { routes, memo: Default::default() }
    }
    fn get(&mut self, a: usize, b: usize) -> Res<bool> {
        if let Some(v) = self.memo.get(&(a, b)) {
            return Ok(*v);
        }
        let v = distinct(self.routes[a], self.routes[b])?;
        self.memo.insert((a, b), v);
        Ok(v)
    }
}

/// Prix d'un trajet vu par `choices` (`undefined` du JS → NaN).
#[derive(Clone, Copy, Debug)]
pub struct Price {
    pub complete: bool,
    pub total: f64,
    pub toll: f64,
}

pub fn price(r: &Route, p: &Profile) -> Price {
    let q = cost_breakdown(r, p);
    Price { complete: q.complete, total: q.total_euros.unwrap_or(f64::NAN), toll: q.toll_euros.unwrap_or(f64::NAN) }
}

/* ---------------------------------------------------------------------------------------------
 * Compromis : variantes proposées (compromise-options.js)
 * ------------------------------------------------------------------------------------------- */

pub struct Target {
    pub id: &'static str,
    pub label: &'static str,
    pub ratio: f64,
    pub time_weight: f64,
    pub toll_disutility: f64,
}

pub const TARGETS: [Target; 3] = [
    Target { id: "economy", label: "Moins de péages", ratio: 0.25, time_weight: 4.0, toll_disutility: 0.12 },
    Target { id: "balanced", label: "Équilibré", ratio: 0.5, time_weight: 8.0, toll_disutility: 0.06 },
    Target { id: "fast", label: "Moins de détour", ratio: 0.75, time_weight: 12.0, toll_disutility: 0.03 },
];

/// Trajet candidat d'un Compromis, avec son nom de recherche et la stratégie qui l'a produit.
#[derive(Clone, Debug)]
pub struct Item {
    pub route: Route,
    pub selection_name: String,
    pub routing_strategy: Option<Map<String, Value>>,
}

#[derive(Clone, Debug)]
pub struct CompromiseChoice {
    pub id: String,
    pub label: String,
    pub recommended: bool,
    pub target_toll_ratio: Option<f64>,
    pub actual_toll_ratio: Option<f64>,
    pub reference_toll_euros: f64,
}

#[derive(Clone, Debug)]
pub struct CompromiseOption {
    /// Trajet (étiquette « Compromis », allure non habituelle).
    pub route: Route,
    pub selection_name: String,
    pub choice: CompromiseChoice,
    pub routing_strategy: Map<String, Value>,
    pub motorway_km: f64,
    pub free_fast_km: f64,
    pub main_road_km: f64,
}

struct Q {
    item: usize,
    cost: Price,
}

/// `choices(routes, fast, eco, p)`.
pub fn choices(items: &[Item], fast: Option<&Route>, eco: Option<&Route>, p: &Profile) -> Res<Vec<CompromiseOption>> {
    let (Some(fast), Some(eco)) = (fast, eco) else { return Ok(Vec::new()) };
    let (f, e) = (price(fast, p), price(eco, p));
    if !f.complete || !e.complete {
        return Ok(Vec::new());
    }
    let ok = |r: &Route| allowed(r, p) && !r.traffic.as_ref().is_some_and(|t| t.closed_ahead);
    // Toutes les voies comparées sous la même préférence de gros axes, ancres comprises.
    // Index 0 = fast, 1 = eco, puis les trajets autorisés.
    let mut universe: Vec<(Option<usize>, &Route)> = vec![(None, fast), (None, eco)];
    for (i, it) in items.iter().enumerate() {
        if ok(&it.route) {
            universe.push((Some(i), &it.route));
        }
    }
    let major = crate::main_axes::filter(universe, p, |x| x.1);
    let comfort = 0.1f64.max(major.iter().map(|x| local_share(x.1)).fold(f64::INFINITY, f64::min) + 0.05);
    let major_items: HashSet<usize> = major.iter().filter_map(|x| x.0).collect();

    // Comparaisons de distinction : fast = 0, eco = 1, items = 2 + i.
    let mut routes: Vec<&Route> = vec![fast, eco];
    routes.extend(items.iter().map(|i| &i.route));
    let mut dist = Distinct::new(routes);

    let mut pool: Vec<Q> = Vec::new();
    for (i, it) in items.iter().enumerate() {
        if !(major_items.contains(&i) && ok(&it.route) && local_share(&it.route) <= comfort) {
            continue;
        }
        let q = Q { item: i, cost: price(&it.route, p) };
        let r = &it.route;
        if q.cost.complete
            && q.cost.total <= f.total - 0.25 + 1e-9
            && q.cost.total >= e.total + 0.25 - 1e-9
            && r.seconds >= fast.seconds - 1.0
            && r.seconds < eco.seconds
            && dist.get(2 + i, 0)?
            && dist.get(2 + i, 1)?
        {
            pool.push(q);
        }
    }
    let secs = |q: &Q| items[q.item].route.seconds;
    pool.sort_by(|a, b| chain(&[secs(a) - secs(b), a.cost.total - b.cost.total]));
    // Une alternative plus chère ET plus lente n'est pas un autre Compromis utile.
    let dominated: Vec<bool> = pool
        .iter()
        .enumerate()
        .map(|(bi, b)| {
            pool.iter().enumerate().any(|(ai, a)| {
                ai != bi && secs(a) <= secs(b) && a.cost.total <= b.cost.total && (secs(a) < secs(b) || a.cost.total < b.cost.total)
            })
        })
        .collect();
    let pool: Vec<Q> = pool.into_iter().zip(dominated).filter(|(_, d)| !d).map(|(q, _)| q).collect();
    let mut unique: Vec<Q> = Vec::new();
    for q in pool {
        let mut all = true;
        for a in &unique {
            if !dist.get(2 + a.item, 2 + q.item)? {
                all = false;
                break;
            }
        }
        if all {
            unique.push(q);
        }
    }

    let normalized = |q: &Q| -> (f64, f64) {
        (
            0.0f64.max((secs(q) - fast.seconds) / 1.0f64.max(eco.seconds - fast.seconds)),
            0.0f64.max((q.cost.total - e.total) / 0.01f64.max(f.total - e.total)),
        )
    };
    let score = |q: &Q, t: &Target| -> f64 {
        let (nt, nc) = normalized(q);
        if t.id == "balanced" {
            return nt.max(nc) + 0.1 * (nt + nc) + if f.toll > 0.0 { 0.55 * (q.cost.toll / f.toll - 0.5).abs() } else { 0.0 };
        }
        if f.toll > 0.0 {
            (q.cost.toll / f.toll - t.ratio).abs() + 0.3 * nt + 0.12 * nc
        } else {
            (nc - t.ratio).abs() + 0.35 * (nt - (1.0 - t.ratio)).abs()
        }
    };
    let toll_ratio = |q: &Q| q.cost.toll / f.toll;

    let mut used: HashSet<usize> = HashSet::new();
    let mut selected: Vec<(usize, Option<usize>)> = Vec::new(); // (index dans unique, index de cible)
    for ti in [1usize, 0, 2] {
        let target = &TARGETS[ti];
        let recommended: Option<&Q> = selected.iter().find(|(_, t)| *t == Some(1)).map(|(u, _)| &unique[*u]);
        let mut available: Vec<usize> = Vec::new();
        for (u, q) in unique.iter().enumerate() {
            if used.contains(&u) {
                continue;
            }
            let (nt, nc) = normalized(q);
            let keep = if target.id == "balanced" {
                nt < 0.75 && nc < 0.75 && (if f.toll > 0.0 { toll_ratio(q) > 0.25 && toll_ratio(q) < 0.75 } else { nc > 0.25 && nc < 0.75 })
            } else if let Some(rec) = recommended {
                if target.id == "economy" {
                    if f.toll > 0.0 { q.cost.toll < rec.cost.toll - 0.01 } else { q.cost.total < rec.cost.total - 0.05 }
                } else {
                    target.id != "fast" || secs(q) < secs(rec) - 1.0
                }
            } else if target.id == "economy" {
                nt >= 0.75 || (if f.toll > 0.0 { toll_ratio(q) <= 0.25 } else { nc <= 0.25 })
            } else {
                nt < 0.75 && (if f.toll > 0.0 { toll_ratio(q) >= 0.75 } else { nc >= 0.75 })
            };
            if keep {
                available.push(u);
            }
        }
        if available.is_empty() {
            continue;
        }
        available.sort_by(|&a, &b| {
            let (qa, qb) = (&unique[a], &unique[b]);
            chain(&[score(qa, target) - score(qb, target), secs(qa) - secs(qb), qa.cost.total - qb.cost.total])
        });
        used.insert(available[0]);
        selected.push((available[0], Some(ti)));
    }
    for u in 0..unique.len() {
        if !used.contains(&u) {
            selected.push((u, None));
        }
    }
    let central_found = selected.iter().any(|(_, t)| *t == Some(1));
    let mut with_target: Vec<(usize, Option<usize>)> = selected.iter().copied().filter(|(_, t)| t.is_some()).collect();
    with_target.sort_by(|a, b| {
        let (qa, qb) = (&unique[a.0], &unique[b.0]);
        chain(&[qa.cost.total - qb.cost.total, secs(qa) - secs(qb)])
    });
    let displayed: Vec<(usize, Option<usize>)> =
        with_target.into_iter().chain(selected.iter().copied().filter(|(_, t)| t.is_none())).collect();

    let mut out = Vec::new();
    for (i, &(u, ti)) in displayed.iter().take(8).enumerate() {
        let q = &unique[u];
        let (nt, nc) = normalized(q);
        let inferred = if central_found {
            None
        } else if nt >= 0.75 || (if f.toll > 0.0 { toll_ratio(q) <= 0.25 } else { nc <= 0.25 }) {
            Some(0)
        } else {
            Some(2)
        };
        let measure = if f.toll > 0.0 { toll_ratio(q) } else { nc };
        let nearest_idx = ti.or(inferred).unwrap_or_else(|| {
            let mut order = [0usize, 1, 2];
            order.sort_by(|&a, &b| chain(&[(measure - TARGETS[a].ratio).abs() - (measure - TARGETS[b].ratio).abs()]));
            order[0]
        });
        let nearest = &TARGETS[nearest_idx];
        let ratio = if f.toll > 0.0 { Some(toll_ratio(q)) } else { None };
        let label: String = if !central_found {
            if ti.is_some() {
                if nearest.id == "fast" { "Proche du Rapide".into() } else { "Proche d’Éco".into() }
            } else {
                "Autre variante".into()
            }
        } else if let Some(t) = ti.map(|t| &TARGETS[t]) {
            if f.toll > 0.0 {
                t.label.into()
            } else {
                match t.id {
                    "economy" => "Plus économe".into(),
                    "fast" => "Plus rapide".into(),
                    _ => "Équilibré".into(),
                }
            }
        } else {
            "Autre compromis".into()
        };
        let item = &items[q.item];
        let mut route = item.route.clone();
        route.label = "Compromis".into();
        route.mode = "compromise".into();
        route.plan.habitual = false;
        route.plan.extreme = false;
        let target_ratio = if f.toll > 0.0 { Some(nearest.ratio) } else { None };
        let mut strategy = item.routing_strategy.clone().unwrap_or_default();
        strategy.insert("kind".into(), json!("compromise_choice"));
        strategy.insert("timeWeight".into(), json!(nearest.time_weight));
        strategy.insert("tollDisutility".into(), json!(if p.no_tolls { 0.0 } else { nearest.toll_disutility }));
        strategy.insert("nogo".into(), json!(""));
        strategy.insert("targetTollRatio".into(), json!(target_ratio));
        let segs = &route.roads.segments;
        let sum = |f: &dyn Fn(&crate::route::RoadSegment) -> bool| segs.iter().fold(0.0, |n, s| n + if f(s) { s.km } else { 0.0 });
        let motorway_km = sum(&|s| s.road_class == "motorway");
        let free_fast_km = sum(&|s| !s.toll && matches!(s.road_class.as_str(), "motorway" | "trunk"));
        let main_road_km = sum(&|s| matches!(s.road_class.as_str(), "primary" | "secondary" | "tertiary"));
        out.push(CompromiseOption {
            route,
            selection_name: item.selection_name.clone(),
            choice: CompromiseChoice {
                id: ti.map_or_else(|| format!("alternative-{i}"), |t| TARGETS[t].id.to_string()),
                label,
                recommended: ti == Some(1),
                target_toll_ratio: target_ratio,
                actual_toll_ratio: ratio,
                reference_toll_euros: f.toll,
            },
            routing_strategy: strategy,
            motorway_km,
            free_fast_km,
            main_road_km,
        });
    }
    Ok(out)
}

/* ---------------------------------------------------------------------------------------------
 * Sélection des cartes (route-selector.js)
 * ------------------------------------------------------------------------------------------- */

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Savings {
    pub total: f64,
    pub driving: f64,
    pub routing: f64,
}

#[derive(Clone, Debug)]
pub struct TimeTradeoff {
    pub extra_euros: f64,
    pub extra_liters: f64,
    pub seconds_saved: f64,
    pub budget_euros: f64,
    pub baseline_name: String,
}

/// Rôle d'une carte proposée à l'utilisateur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Fast,
    Economy,
    Compromise,
    Variant,
}

impl Role {
    /// Nom du rôle dans le protocole (JS, oracles).
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Fast => "fast",
            Role::Economy => "economy",
            Role::Compromise => "compromise",
            Role::Variant => "variant",
        }
    }
}

impl std::fmt::Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Debug)]
pub struct Card {
    /// Index du candidat dans la liste donnée à `select`.
    pub candidate: usize,
    pub role: Role,
    pub active: Route,
    pub liters: f64,
    pub seconds: f64,
    pub cost: CostBreakdown,
    pub time_tradeoff: Option<TimeTradeoff>,
    pub reason: Vec<&'static str>,
    pub savings: Savings,
    /// Carte Compromis issue d'une variante recommandée : sa stratégie et son choix.
    pub strategy: Option<Map<String, Value>>,
    pub choice: Option<CompromiseChoice>,
}

#[derive(Clone, Debug, Default)]
pub struct Selection {
    pub cards: Vec<Card>,
    /// Index du candidat de référence (Rapide).
    pub reference: Option<usize>,
    pub complete: bool,
    pub hidden_dominated_variants: usize,
    pub quality_rejected: Vec<(String, Vec<&'static str>)>,
    pub reason: Option<&'static str>,
    pub comfort_limit: Option<f64>,
    pub joint_regret: Option<f64>,
    pub partial_toll_coverage: bool,
    pub compromise_options: Vec<CompromiseOption>,
}

struct Row {
    family: usize,
    time: f64,
    cost: Option<f64>,
}

impl Row {
    fn cost_or_inf(&self) -> f64 {
        self.cost.filter(|c| c.is_finite()).unwrap_or(f64::INFINITY)
    }
}

fn finite(r: &Row) -> bool {
    r.time.is_finite() && r.time > 0.0 && r.cost.is_some_and(f64::is_finite)
}

struct Joint {
    /// (ligne, rôle)
    cards: Vec<(usize, &'static str)>,
    score: Option<f64>,
    reason: Option<&'static str>,
}

/// `selectJoint` : Éco puis Compromis choisis ensemble, sans plafond de durée fixe (règle de rendement).
fn select_joint(normal: &[Row], eco: &[Row], names: &[&str], dist: &mut dyn FnMut(usize, usize) -> Res<bool>) -> Res<Joint> {
    let (min_gain, min_eco_gain, min_pair_gain) = (25.0, 25.0, 25.0);
    let pareto = |rows: &[Row]| -> Vec<usize> {
        (0..rows.len())
            .filter(|&bi| {
                let b = &rows[bi];
                !b.cost.is_some_and(f64::is_finite)
                    || !rows.iter().any(|a| {
                        let (ac, bc) = (a.cost.unwrap_or(f64::NAN), b.cost.unwrap_or(f64::NAN));
                        a.cost.is_some_and(f64::is_finite)
                            && a.family == b.family
                            && a.time <= b.time
                            && ac <= bc
                            && (a.time < b.time || ac < bc)
                    })
            })
            .collect()
    };
    let normal_idx = pareto(normal);
    let eco_idx = pareto(eco);
    let cmp_rows = |a: &Row, b: &Row| -> Ordering {
        let o = chain(&[a.time - b.time, a.cost_or_inf() - b.cost_or_inf()]);
        o.then_with(|| utf16_cmp(names[a.family], names[b.family]))
    };
    let mut sorted = normal_idx.clone();
    sorted.sort_by(|&a, &b| cmp_rows(&normal[a], &normal[b]));
    let Some(&fast_i) = sorted.first() else { return Ok(Joint { cards: vec![], score: None, reason: None }) };
    let fast = &normal[fast_i];
    if !fast.cost.is_some_and(f64::is_finite) {
        return Ok(Joint {
            cards: vec![(fast_i, "fast")],
            score: None,
            reason: Some("fastest-reference-price-unknown-financial-gains-not-certifiable"),
        });
    }
    let fast_cost = fast.cost.unwrap_or(f64::NAN);
    let one_card = |reason| Joint { cards: vec![(fast_i, "fast")], score: None, reason: Some(reason) };
    const EPS: f64 = 1e-6;
    let mut choices: Vec<usize> = Vec::new();
    for &i in &eco_idx {
        let r = &eco[i];
        if finite(r) && r.cost.unwrap_or(f64::NAN) <= fast_cost - min_eco_gain + EPS && dist(r.family, fast.family)? {
            choices.push(i);
        }
    }
    let cap = objectives::eco::duration_cap(fast.time);
    let g = |r: &Row| objectives::generalized(r.cost.unwrap_or(f64::NAN) / 100.0, r.time, objectives::eco::VALUE_OF_TIME);
    let mut within: Vec<usize> = choices.iter().copied().filter(|&i| eco[i].time <= cap).collect();
    within.sort_by(|&a, &b| chain(&[g(&eco[a]) - g(&eco[b])]).then_with(|| cmp_rows(&eco[a], &eco[b])));
    let pick = within.first().copied();
    let e_i = match pick {
        Some(i) => {
            let r = &eco[i];
            let rend = objectives::rendement(fast_cost / 100.0, fast.time, r.cost.unwrap_or(f64::NAN) / 100.0, r.time);
            if rend.is_none_or(|x| x >= objectives::eco::MIN_RENDEMENT) { Some(i) } else { None }
        }
        None => None,
    };
    let Some(e_i) = e_i else {
        return Ok(one_card(if choices.is_empty() { "no-distinct-saving-route" } else { "no-eco-worth-the-time" }));
    };
    let e = &eco[e_i];
    let e_cost = e.cost.unwrap_or(f64::NAN);
    let rapide_rate = if e.time > fast.time { (fast_cost - e_cost) / 100.0 / ((e.time - fast.time) / 3600.0) } else { f64::INFINITY };
    let mut middle: Vec<usize> = Vec::new();
    for &i in &normal_idx {
        let r = &normal[i];
        let c = r.cost.unwrap_or(f64::NAN);
        if finite(r)
            && c <= fast_cost - min_gain + EPS
            && c >= e_cost + min_pair_gain - EPS
            && r.time < e.time
            && (c - e_cost) / 100.0 <= objectives::compromise::MAX_PRICE_PER_HOUR_SAVED.max(rapide_rate) * (e.time - r.time) / 3600.0 + EPS
            && dist(r.family, fast.family)?
            && dist(r.family, e.family)?
        {
            middle.push(i);
        }
    }
    let frontier: Vec<usize> = middle
        .iter()
        .copied()
        .filter(|&bi| {
            let b = &normal[bi];
            let bc = b.cost.unwrap_or(f64::NAN);
            !middle.iter().any(|&ai| {
                let a = &normal[ai];
                let ac = a.cost.unwrap_or(f64::NAN);
                a.time <= b.time && ac <= bc && (a.time < b.time || ac < bc)
            })
        })
        .collect();
    let rank = |r: &Row| -> [f64; 4] {
        let c = r.cost.unwrap_or(f64::NAN);
        let t = 0.0f64.max((r.time - fast.time) / 1.0f64.max(e.time - fast.time));
        let cc = 0.0f64.max((c - e_cost) / 1.0f64.max(fast_cost - e_cost));
        [t.max(cc), t + cc, r.time, c]
    };
    let compare_rank = |a: &Row, b: &Row| -> Ordering {
        let (x, y) = (rank(a), rank(b));
        for i in 0..4 {
            if x[i] < y[i] {
                return Ordering::Less;
            }
            if x[i] > y[i] {
                return Ordering::Greater;
            }
        }
        utf16_cmp(names[a.family], names[b.family])
    };
    let mut frontier = frontier;
    frontier.sort_by(|&a, &b| compare_rank(&normal[a], &normal[b]));
    let m = frontier.first().copied();
    // `eco` et `normal` sont deux listes : chaque rôle renvoie une ligne de sa liste d'origine.
    let mut cards = vec![(e_i, "eco")];
    if let Some(m) = m {
        cards.push((m, "compromise"));
    }
    cards.push((fast_i, "fast"));
    Ok(Joint {
        cards,
        score: m.map(|i| rank(&normal[i])[0]),
        reason: if m.is_some() { None } else { Some("no-distinct-useful-middle-route") },
    })
}

fn price_rank(r: &Route, p: &Profile) -> f64 {
    let q = cost_breakdown(r, p);
    if q.complete { q.total_euros.unwrap_or(f64::NAN) } else { f64::INFINITY }
}

fn closed(c: &Candidate) -> bool {
    c.normal.traffic.as_ref().is_some_and(|t| t.closed_ahead) || c.active.traffic.as_ref().is_some_and(|t| t.closed_ahead)
}

fn fuel(r: &Route) -> f64 {
    r.native_fuel.liters
}

/// `HCSelector.select(candidates, p)` (version enveloppée, avec les variantes de Compromis).
pub fn select(candidates: &[Candidate], p: &Profile) -> Res<Selection> {
    if p.extreme {
        return select_extreme(candidates, p);
    }
    let mut idx: Vec<usize> = (0..candidates.len()).filter(|&i| !closed(&candidates[i])).collect();
    if p.force_main_axes {
        let with_route: Vec<(usize, &Route)> = idx.iter().map(|&i| (i, &candidates[i].active)).collect();
        idx = crate::main_axes::filter(with_route, p, |x| x.1).into_iter().map(|x| x.0).collect();
    }
    if idx.is_empty() {
        return Ok(Selection { reason: Some("no-complete-route"), ..Selection::default() });
    }
    // L'ancre garde le vrai Rapide même si un filtre de confort écarte les autres.
    let mut by_anchor = idx.clone();
    by_anchor.sort_by(|&a, &b| {
        let (ca, cb) = (&candidates[a], &candidates[b]);
        chain(&[ca.normal.seconds - cb.normal.seconds, price_rank(&ca.normal, p) - price_rank(&cb.normal, p)])
            .then_with(|| utf16_cmp(&ca.name, &cb.name))
    });
    let anchor = by_anchor[0];
    // Qualité du tracé : demi-tour, boucle ou contournement local face au plus rapide → aucun rôle.
    let mut quality_rejected = Vec::new();
    let mut kept = Vec::new();
    for &i in &idx {
        if i == anchor {
            kept.push(i);
            continue;
        }
        let q = quality::check(&candidates[i].normal, Some(&candidates[anchor].normal));
        if q.ok {
            kept.push(i);
        } else {
            quality_rejected.push((candidates[i].name.clone(), q.reasons));
        }
    }
    let idx = kept;
    let shares: Vec<f64> = idx.iter().map(|&i| local_share(&candidates[i].active)).collect();
    let comfort_limit = 0.1f64.max(shares.iter().copied().fold(f64::INFINITY, f64::min) + 0.05);
    let pool: Vec<usize> = idx.iter().zip(&shares).filter(|&(&c, &s)| c == anchor || s <= comfort_limit).map(|(&c, _)| c).collect();

    let row = |c: usize, eco: bool| {
        let cand = &candidates[c];
        let r = if eco { &cand.active } else { &cand.normal };
        let q = cost_breakdown(r, p);
        Row { family: c, time: r.seconds, cost: if q.complete { q.total_euros.map(|t| t * 100.0) } else { None } }
    };
    // Les lignes portent l'index du candidat ; `names` et `dist` sont indexés par candidat.
    let rows_normal: Vec<Row> = pool.iter().map(|&c| row(c, false)).collect();
    let rows_eco: Vec<Row> = pool.iter().map(|&c| row(c, true)).collect();
    let anchor_price = cost_breakdown(&candidates[anchor].normal, p);
    let names: Vec<&str> = candidates.iter().map(|c| c.name.as_str()).collect();
    let mut dist_active = Distinct::new(candidates.iter().map(|c| &c.active).collect());
    let joint = select_joint(&rows_normal, &rows_eco, &names, &mut |a, b| dist_active.get(a, b))?;

    let anchor_c = &candidates[anchor];
    let mut cards: Vec<Card> = Vec::new();
    for &(row_i, role) in &joint.cards {
        let (list, role_name): (&[Row], Role) = match role {
            "eco" => (&rows_eco, Role::Economy),
            "compromise" => (&rows_normal, Role::Compromise),
            _ => (&rows_normal, Role::Fast),
        };
        let c = &candidates[list[row_i].family];
        let active: Route = match role_name {
            Role::Economy => c.active.clone(),
            Role::Compromise => c.balanced.clone().unwrap_or_else(|| {
                let mut r = c.normal.clone();
                r.mode = "compromise".into();
                r.plan.habitual = false;
                r.plan.cruise = 130.0;
                r
            }),
            _ => c.normal.clone(),
        };
        let (l, t) = (fuel(&active), active.seconds);
        let economy = role_name == Role::Economy;
        cards.push(Card {
            candidate: list[row_i].family,
            role: role_name,
            cost: cost_breakdown(&active, p),
            liters: l,
            seconds: t,
            time_tradeoff: None,
            reason: vec!["unbounded-time-cost-balance"],
            strategy: None,
            choice: None,
            savings: Savings {
                total: fuel(&anchor_c.normal) - l,
                driving: if economy { fuel(&anchor_c.normal) - fuel(&anchor_c.active) } else { 0.0 },
                routing: if economy { fuel(&anchor_c.active) - l } else { fuel(&anchor_c.normal) - l },
            },
            active,
        });
    }
    // Places vides : vraies routes alternatives. Un détour n'est pas une économie si le prix total est
    // inconnu ou s'il coûte plus cher que Rapide.
    let mut alternatives = idx.clone();
    let over_comfort = |i: usize| local_share(&candidates[i].active) > comfort_limit;
    alternatives.sort_by(|&a, &b| {
        let (ca, cb) = (&candidates[a], &candidates[b]);
        chain(&[
            f64::from(u8::from(over_comfort(a))) - f64::from(u8::from(over_comfort(b))),
            ca.normal.seconds - cb.normal.seconds,
            price_rank(&ca.normal, p) - price_rank(&cb.normal, p),
        ])
        .then_with(|| utf16_cmp(&ca.name, &cb.name))
    });
    let mut dist_normal = Distinct::new(candidates.iter().map(|c| &c.normal).collect());
    let mut dominated = 0;
    for &ci in &alternatives {
        if cards.len() + dominated >= 3 {
            break;
        }
        let mut all = true;
        for q in &cards {
            if !dist_normal.get(ci, q.candidate)? {
                all = false;
                break;
            }
        }
        if !all {
            continue;
        }
        let c = &candidates[ci];
        let active = c.balanced.clone().unwrap_or_else(|| c.normal.clone());
        let (l, t) = (fuel(&active), active.seconds);
        let cost = cost_breakdown(&active, p);
        if cost.complete
            && anchor_price.complete
            && t > anchor_c.normal.seconds
            && cost.total_euros.unwrap_or(f64::NAN) >= anchor_price.total_euros.unwrap_or(f64::NAN)
        {
            dominated += 1;
            continue;
        }
        let reason = if cost.complete && anchor_price.complete {
            "distinct-alternative-no-certified-saving"
        } else {
            "distinct-alternative-price-incomplete"
        };
        cards.push(Card {
            candidate: ci,
            role: Role::Variant,
            active,
            liters: l,
            seconds: t,
            cost,
            time_tradeoff: None,
            reason: vec![reason],
            strategy: None,
            choice: None,
            savings: Savings { total: fuel(&anchor_c.normal) - l, driving: 0.0, routing: fuel(&anchor_c.normal) - l },
        });
    }
    let selection = Selection {
        complete: cards.len() + dominated >= 3,
        cards,
        reference: Some(anchor),
        hidden_dominated_variants: dominated,
        quality_rejected,
        reason: joint.reason,
        comfort_limit: Some(comfort_limit),
        joint_regret: joint.score,
        partial_toll_coverage: idx.iter().any(|&i| !cost_breakdown(&candidates[i].normal, p).complete),
        compromise_options: Vec::new(),
    };
    apply(selection, candidates, &pool, p)
}

/// `HCCompromise.apply(selection, pool, p)` : ajoute les variantes et la carte Compromis recommandée.
fn apply(mut selection: Selection, candidates: &[Candidate], pool: &[usize], p: &Profile) -> Res<Selection> {
    if p.extreme {
        return Ok(selection);
    }
    let eco = selection.cards.iter().find(|c| c.role == Role::Economy).map(|c| c.active.clone());
    let fast = selection.reference.map(|i| &candidates[i].normal);
    let items: Vec<Item> = pool
        .iter()
        .map(|&i| {
            let c = &candidates[i];
            Item { route: c.balanced.clone().unwrap_or_else(|| c.normal.clone()), selection_name: c.name.clone(), routing_strategy: None }
        })
        .collect();
    let options = choices(&items, fast, eco.as_ref(), p)?;
    let recommended = options.iter().find(|o| o.choice.recommended);
    match recommended {
        None => {
            selection.reason = Some("no-verified-central-compromise");
            for c in &mut selection.cards {
                if c.role == Role::Compromise {
                    c.role = Role::Variant;
                    c.reason = vec!["near-anchor-not-balanced"];
                }
            }
        }
        Some(rec) => {
            selection.reason = None;
            let ci = pool.iter().copied().find(|&i| candidates[i].name == rec.selection_name);
            let (l, t) = (fuel(&rec.route), rec.route.seconds);
            let fast = fast.map_or(f64::NAN, fuel);
            let card = Card {
                candidate: ci.unwrap_or(usize::MAX),
                role: Role::Compromise,
                active: rec.route.clone(),
                liters: l,
                seconds: t,
                cost: cost_breakdown(&rec.route, p),
                time_tradeoff: None,
                reason: vec!["soft-half-toll-target"],
                savings: Savings { total: fast - l, driving: 0.0, routing: fast - l },
                strategy: Some(rec.routing_strategy.clone()),
                choice: Some(rec.choice.clone()),
            };
            if let Some(i) = selection.cards.iter().position(|c| c.role == Role::Compromise) {
                selection.cards[i] = card;
            } else {
                if let Some(v) = selection.cards.iter().position(|c| c.role == Role::Variant) {
                    selection.cards.remove(v);
                }
                let at = selection.cards.len().saturating_sub(1);
                selection.cards.insert(at, card);
            }
        }
    }
    selection.complete = selection.cards.len() + selection.hidden_dominated_variants >= 3;
    selection.compromise_options = options;
    Ok(selection)
}

/// Raison d'une carte qui reprend une route déjà proposée : l'interface doit le dire en toutes lettres.
pub const SAME_AS_FAST: &str = "same-road-as-fast";
pub const SAME_AS_ECO: &str = "same-road-as-eco";

/// Règle produit de Théo (docs/MOTEUR-PROCHAINE-SESSION.md) : toujours de vrais modes. Le rendement (€/h) sert à
/// bien choisir la route d'un mode, jamais à supprimer le mode. Ordre de préférence pour chaque rôle : une autre
/// route utile, sinon la même route à une autre allure, annoncée comme telle.
///
/// `gentle` : la route du Rapide rejouée à allure douce (70 sur route, 110 sur autoroute), quand elle est connue.
pub fn select_modes(candidates: &[Candidate], p: &Profile, gentle: Option<&Route>) -> Res<Selection> {
    let mut sel = select(candidates, p)?;
    let (Some(anchor), false) = (sel.reference, p.extreme) else { return Ok(sel) };
    // Bretelle puis rond-point d'un échangeur : la « boucle » d'un détour est imposée par la route, pas une erreur.
    let forced = |q: &(String, Vec<&str>)| q.0.starts_with(crate::planner::MIX) && q.1 == ["boucle"];
    let rejected: HashSet<&str> = sel.quality_rejected.iter().filter(|q| !forced(q)).map(|q| q.0.as_str()).collect();
    let comfort = sel.comfort_limit.unwrap_or(f64::INFINITY);
    let mut pool: Vec<usize> = (0..candidates.len())
        .filter(|&i| !closed(&candidates[i]) && !rejected.contains(candidates[i].name.as_str()))
        .filter(|&i| i == anchor || local_share(&candidates[i].active) <= comfort)
        .collect();
    if p.force_main_axes {
        let with_route = pool.iter().map(|&i| (i, &candidates[i].active)).collect();
        pool = crate::main_axes::filter(with_route, p, |x| x.1).into_iter().map(|x| x.0).collect();
    }
    let fast = &candidates[anchor].normal;
    let fast_price = price(fast, p);
    if !fast_price.complete {
        return Ok(sel);
    }
    let mut dist = Distinct::new(candidates.iter().map(|c| &c.normal).collect());
    let card = |c: usize, role: Role, active: Route, reason: &'static str| Card {
        candidate: c,
        role,
        liters: fuel(&active),
        seconds: active.seconds,
        cost: cost_breakdown(&active, p),
        time_tradeoff: None,
        reason: vec![reason],
        savings: Savings { total: fuel(fast) - fuel(&active), driving: 0.0, routing: fuel(fast) - fuel(&active) },
        strategy: None,
        choice: None,
        active,
    };

    if !sel.cards.iter().any(|c| c.role == Role::Economy) {
        let mut best: Option<(f64, usize)> = None;
        for &i in &pool {
            let (r, q) = (&candidates[i].active, price(&candidates[i].active, p));
            let useful = q.complete && q.total <= fast_price.total - 0.1 && r.seconds <= objectives::eco::duration_cap(fast.seconds);
            let g = objectives::generalized(q.total, r.seconds, objectives::eco::VALUE_OF_TIME);
            if useful && best.is_none_or(|b| g < b.0) && dist.get(i, anchor)? {
                best = Some((g, i));
            }
        }
        let eco = match best {
            Some((_, i)) => Some(card(i, Role::Economy, candidates[i].active.clone(), "distinct-route-low-yield")),
            // Une seule bonne route : l'Éco est la même, conduite plus doucement.
            None => {
                let slower = |r: &Route, least: f64| {
                    let q = price(r, p);
                    q.complete && q.total <= fast_price.total - least && r.seconds >= fast.seconds
                };
                let at_110 = Some(&candidates[anchor].active).filter(|r| slower(r, 0.25));
                at_110.or(gentle.filter(|r| slower(r, 0.01))).map(|r| card(anchor, Role::Economy, r.clone(), SAME_AS_FAST))
            }
        };
        sel.cards.retain(|c| eco.as_ref().is_none_or(|e| c.role == Role::Fast || c.candidate != e.candidate));
        sel.cards.extend(eco);
    }
    let Some(eco) = sel.cards.iter().find(|c| c.role == Role::Economy).map(|c| (c.candidate, c.active.clone())) else { return Ok(sel) };
    let eco_price = price(&eco.1, p);
    if !sel.cards.iter().any(|c| c.role == Role::Compromise) && eco_price.complete {
        let middle = |r: &Route, q: &Price| -> Option<f64> {
            let t = (r.seconds - fast.seconds) / (eco.1.seconds - fast.seconds).max(1.0);
            let c = (q.total - eco_price.total) / (fast_price.total - eco_price.total).max(0.01);
            let between =
                q.complete && q.total <= fast_price.total - 0.2 && r.seconds < eco.1.seconds - 60.0 && t.is_finite() && c.is_finite();
            // Un Compromis paie moins de péage que le Rapide dès que celui-ci en paie.
            (between && (fast_price.toll <= 0.005 || q.toll < fast_price.toll - 0.005))
                .then_some(t.max(0.0).max(c.max(0.0)) + 0.1 * (t + c))
        };
        let mut best: Option<(f64, usize)> = None;
        for &i in &pool {
            let r = &candidates[i].normal;
            if let Some(score) = middle(r, &price(r, p))
                && best.is_none_or(|b| score < b.0)
                && dist.get(i, anchor)?
                && dist.get(i, eco.0)?
            {
                best = Some((score, i));
            }
        }
        let balanced = |i: usize| candidates[i].balanced.clone().unwrap_or_else(|| candidates[i].normal.clone());
        let pick = match best {
            Some((_, i)) => Some(card(i, Role::Compromise, balanced(i), "nearest-middle-route")),
            // Pas de troisième route : celle de l'Éco à allure normale, si elle change vraiment quelque chose.
            None if eco.0 != anchor && middle(&candidates[eco.0].normal, &price(&candidates[eco.0].normal, p)).is_some_and(|s| s < 1.0) => {
                Some(card(eco.0, Role::Compromise, balanced(eco.0), SAME_AS_ECO))
            }
            None => None,
        };
        sel.cards.extend(pick);
    }
    // « Rapide + 2 Variantes » n'aide personne : une variante ne reste que s'il manque un mode et qu'elle fait gagner.
    let modes = sel.cards.iter().filter(|c| c.role != Role::Variant).count();
    let mut room = 3usize.saturating_sub(modes);
    sel.cards.retain(|c| {
        if c.role != Role::Variant {
            return true;
        }
        let beaten = |t: f64| eco_price.complete && eco_price.total <= t && eco.1.seconds <= c.seconds;
        let useful = room > 0 && c.cost.total_euros.is_some_and(|t| t < fast_price.total - 0.1 && !beaten(t));
        room -= usize::from(useful);
        useful
    });
    sel.complete = sel.cards.len() >= 2;
    Ok(sel)
}

/// Branche Extremiling : filtre de qualité, puis Rapide + le moins cher au rendement.
fn select_extreme(candidates: &[Candidate], p: &Profile) -> Res<Selection> {
    let mut idx: Vec<usize> = (0..candidates.len()).collect();
    if idx.len() > 1 {
        let fastest = *idx
            .iter()
            .min_by(|&&a, &&b| candidates[a].normal.seconds.partial_cmp(&candidates[b].normal.seconds).unwrap_or(Ordering::Equal))
            .expect("candidats");
        idx.retain(|&c| c == fastest || quality::check(&candidates[c].normal, Some(&candidates[fastest].normal)).ok);
    }
    let live: Vec<usize> = idx.iter().copied().filter(|&i| !closed(&candidates[i])).collect();
    if live.is_empty() {
        return Ok(Selection { reason: Some("no complete legal route"), ..Selection::default() });
    }
    let shares: Vec<f64> = live.iter().map(|&i| local_share(&candidates[i].active)).collect();
    let comfort_limit = 0.1f64.max(shares.iter().copied().fold(f64::INFINITY, f64::min) + 0.05);
    let comfortable: Vec<usize> = live.iter().zip(&shares).filter(|&(_, &s)| s <= comfort_limit).map(|(&c, _)| c).collect();
    let pool = if comfortable.is_empty() { live.clone() } else { comfortable };
    let by_time = |a: &usize, b: &usize| {
        let (ca, cb) = (&candidates[*a], &candidates[*b]);
        chain(&[ca.normal.seconds - cb.normal.seconds, ca.d - cb.d])
    };
    let reference = *pool.iter().min_by(|a, b| by_time(a, b)).expect("pool");
    let ref_c = &candidates[reference];
    let eligible: Vec<(usize, f64, f64, CostBreakdown)> = pool
        .iter()
        .map(|&i| {
            let r = &candidates[i].active;
            (i, fuel(r), r.seconds, cost_breakdown(r, p))
        })
        .collect();
    let priced: Vec<&(usize, f64, f64, CostBreakdown)> = eligible.iter().filter(|e| e.3.complete).collect();
    let economy = if priced.len() == eligible.len() {
        let g = |e: &&(usize, f64, f64, CostBreakdown)| {
            objectives::generalized(e.3.total_euros.unwrap_or(f64::NAN), e.2, objectives::extremiling::VALUE_OF_TIME)
        };
        let mut v = priced.clone();
        v.sort_by(|a, b| chain(&[g(a) - g(b), a.1 - b.1]));
        v.first().copied()
    } else {
        let mut v: Vec<&(usize, f64, f64, CostBreakdown)> = eligible.iter().collect();
        v.sort_by(|a, b| chain(&[a.1 - b.1, a.2 - b.2]));
        v.first().copied()
    };
    let mut cards: Vec<Card> = Vec::new();
    let fast_l = fuel(&ref_c.normal);
    let eco_ref_l = fuel(&ref_c.active);
    if let Some(e) = economy {
        let c = &candidates[e.0];
        cards.push(Card {
            candidate: e.0,
            role: Role::Economy,
            active: c.active.clone(),
            liters: e.1,
            seconds: e.2,
            cost: e.3.clone(),
            time_tradeoff: None,
            reason: vec!["extremiling_separate"],
            savings: Savings { total: fast_l - e.1, driving: fast_l - eco_ref_l, routing: eco_ref_l - e.1 },
            strategy: None,
            choice: None,
        });
    }
    cards.push(Card {
        candidate: reference,
        role: Role::Fast,
        active: ref_c.normal.clone(),
        liters: fast_l,
        seconds: ref_c.normal.seconds,
        cost: cost_breakdown(&ref_c.normal, p),
        time_tradeoff: None,
        reason: vec!["lowest_elapsed_seconds_among_evaluated"],
        savings: Savings { total: 0.0, driving: 0.0, routing: 0.0 },
        strategy: None,
        choice: None,
    });
    // Seul Rapide ou une carte distincte de Rapide reste (create.select, branche extreme).
    let mut kept = Vec::new();
    for c in cards {
        if c.role == Role::Fast || distinct(&c.active, &candidates[reference].normal)? {
            kept.push(c);
        }
    }
    Ok(Selection {
        complete: kept.len() >= 2,
        cards: kept,
        reference: Some(reference),
        reason: Some("insufficient distinct useful corridors"),
        comfort_limit: Some(comfort_limit),
        partial_toll_coverage: eligible.iter().any(|e| !e.3.complete),
        ..Selection::default()
    })
}
