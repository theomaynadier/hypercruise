//! Extremiling (`extreme-optimizer.js`) : graines à rejouer en allure adaptée et choix final face
//! à la solution Éco (règle de rendement à 5 €/h).

use crate::costs::{allowed, consumption, cost_breakdown};
use crate::js::chain;
use crate::main_axes;
use crate::objectives;
use crate::profile::Profile;
use crate::quality;
use crate::route::Route;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub liters: f64,
    pub seconds: f64,
    pub cost: Option<f64>,
    pub complete: bool,
}

pub fn metrics(r: &Route, p: &Profile) -> Metrics {
    let e = consumption(r, p);
    let c = cost_breakdown(r, p);
    Metrics {
        liters: e.liters,
        seconds: r.seconds,
        cost: if c.complete { c.total_euros } else { None },
        complete: e.complete && c.complete,
    }
}

/// `compare(a, b, p)` : coût, puis durée, puis litres.
pub fn compare(a: &Route, b: &Route, p: &Profile) -> std::cmp::Ordering {
    let (x, y) = (metrics(a, p), metrics(b, p));
    chain(&[x.cost.unwrap_or(f64::INFINITY) - y.cost.unwrap_or(f64::INFINITY), x.seconds - y.seconds, x.liters - y.liters])
}

fn axis_pool<'a>(routes: &[&'a Route], p: &Profile) -> Vec<&'a Route> {
    main_axes::filter(routes.to_vec(), p, |r| r)
}

fn contains(list: &[&Route], r: &Route) -> bool {
    list.iter().any(|x| std::ptr::eq(*x, r))
}

/// `cheapest(routes, p)`.
pub fn cheapest<'a>(routes: &[&'a Route], p: &Profile) -> Option<&'a Route> {
    let mut pool: Vec<&Route> = axis_pool(routes, p).into_iter().filter(|r| allowed(r, p) && consumption(r, p).complete).collect();
    pool.sort_by(|a, b| compare(a, b, p));
    pool.first().copied()
}

/// `seeds(routes, eco, p, limit)` : couloirs distincts à rejouer (coût, carburant, péage).
pub fn seeds<'a>(routes: &[&'a Route], eco: Option<&'a Route>, p: &Profile, limit: usize) -> Vec<&'a Route> {
    let pool: Vec<&Route> = axis_pool(routes, p)
        .into_iter()
        .filter(|r| allowed(r, p) && !r.traffic.as_ref().is_some_and(|t| t.closed_ahead) && metrics(r, p).complete)
        .collect();
    let mut ordered = pool.clone();
    ordered.sort_by(|a, b| compare(a, b, p));
    let mut by_fuel = pool.clone();
    by_fuel.sort_by(|a, b| chain(&[metrics(a, p).liters - metrics(b, p).liters]).then_with(|| compare(a, b, p)));
    let mut by_toll = pool.clone();
    by_toll.sort_by(|a, b| {
        let ta = cost_breakdown(a, p).toll_euros.unwrap_or(0.0);
        let tb = cost_breakdown(b, p).toll_euros.unwrap_or(0.0);
        chain(&[ta - tb]).then_with(|| compare(a, b, p))
    });
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let head = [eco, ordered.first().copied(), by_fuel.first().copied(), by_toll.first().copied()];
    for r in head.into_iter().chain(ordered.iter().map(|r| Some(*r))) {
        let Some(r) = r else { continue };
        if !contains(&pool, r) {
            continue;
        }
        let geometry = serde_json::to_string(&r.geom.coordinates).unwrap();
        if !seen.insert(geometry) {
            continue;
        }
        out.push(r);
        if out.len() >= limit {
            break;
        }
    }
    out
}

fn clean(r: &Route) -> bool {
    if r.geom.coordinates.is_empty() {
        return true;
    }
    let d = quality::defects(r);
    d.u_turns.is_empty() && d.loops.is_empty()
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceDiagnostic {
    pub fallback: bool,
    pub comparison_complete: bool,
    pub eco: Metrics,
    pub selected: Metrics,
    pub extra_saving_euros: Option<f64>,
    pub extra_saving_liters: f64,
    pub driving_policy: &'static str,
    pub reason: &'static str,
}

pub struct Choice<'a> {
    pub route: &'a Route,
    pub fallback: bool,
    pub diagnostic: ChoiceDiagnostic,
}

/// `choose(routes, eco, p)`.
pub fn choose<'a>(routes: &[&'a Route], eco: &'a Route, p: &Profile) -> Choice<'a> {
    let routes: Vec<&Route> = axis_pool(routes, p).into_iter().filter(|r| std::ptr::eq(*r, eco) || clean(r)).collect();
    let base = metrics(eco, p);
    let mut route = eco;
    let mut eligible: Vec<&Route> = routes
        .iter()
        .copied()
        .filter(|r| {
            if !allowed(r, p) || r.traffic.as_ref().is_some_and(|t| t.closed_ahead) {
                return false;
            }
            let q = metrics(r, p);
            if !base.complete || !q.complete {
                return std::ptr::eq(*r, eco);
            }
            let (qc, bc) = (q.cost.unwrap_or(f64::NAN), base.cost.unwrap_or(f64::NAN));
            qc <= bc + 1e-9 && q.liters <= base.liters + 1e-9 && (qc < bc - 0.005 || (q.seconds < base.seconds - 1.0 && qc <= bc + 1e-9))
        })
        .collect();
    if !eligible.is_empty() && base.complete {
        let g = |r: &Route| {
            let q = metrics(r, p);
            objectives::generalized(q.cost.unwrap_or(f64::NAN), q.seconds, objectives::extremiling::VALUE_OF_TIME)
        };
        let mut list = vec![eco];
        list.extend(eligible.iter().copied().filter(|r| !std::ptr::eq(*r, eco)));
        list.sort_by(|a, b| chain(&[g(a) - g(b)]).then_with(|| compare(a, b, p)));
        route = list[0];
    } else if !eligible.is_empty() {
        eligible.sort_by(|a, b| compare(a, b, p));
        route = eligible[0];
    }
    let chosen = metrics(route, p);
    let fallback = std::ptr::eq(route, eco);
    let complete = base.complete && chosen.complete;
    Choice {
        route,
        fallback,
        diagnostic: ChoiceDiagnostic {
            fallback,
            comparison_complete: complete,
            extra_saving_euros: if complete {
                Some((0.0f64).max(base.cost.unwrap_or(f64::NAN) - chosen.cost.unwrap_or(f64::NAN)))
            } else {
                None
            },
            extra_saving_liters: (0.0f64).max(base.liters - chosen.liters),
            driving_policy: if route.mode == "extreme" { "adaptive-70" } else { "eco" },
            reason: if fallback {
                "Aucun gain supplémentaire vérifié : solution Éco conservée."
            } else {
                "Coût et carburant vérifiés face à la solution Éco."
            },
            eco: base,
            selected: chosen,
        },
    }
}
