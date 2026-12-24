//! Recalcul d'itinéraire en route (`reroute-policy.js` et `reroute` de `local-planner.js`).

use crate::build;
use crate::costs::{self, cost_breakdown};
use crate::geo::{LatLon, distance};
use crate::js::number_to_string as n;
use crate::planner::{Native, PlanError, Planner, Traffic, profile_json};
use crate::profile::Profile;
use crate::route::Route;
use crate::selector::CompromiseChoice;
use serde_json::{Map, Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// `intent(route)` : mode voulu par l'utilisateur pour ce trajet.
pub fn intent(is_baseline: bool, route: &Route, selection_role: Option<&str>) -> &'static str {
    if is_baseline {
        "fast"
    } else if route.plan.extreme || route.mode == "extreme" {
        "extreme"
    } else if selection_role == Some("compromise") || route.mode == "compromise" {
        "compromise"
    } else {
        "eco"
    }
}

/// `strategy(value)` : stratégie de recalcul d'un Compromis (jamais d'exclusions rejouées).
pub fn strategy(value: Option<&Map<String, Value>>) -> Map<String, Value> {
    let kind = value.and_then(|v| v.get("kind")).and_then(Value::as_str).unwrap_or("");
    let choice = matches!(kind, "compromise_choice" | "compromise_navigation_choice");
    let tw = value.and_then(|v| v.get("timeWeight")).and_then(Value::as_f64);
    let time_weight = if choice && tw.is_some_and(|t| [4.0, 8.0, 12.0].contains(&t)) { tw.unwrap() } else { 8.0 };
    let td = value.and_then(|v| v.get("tollDisutility")).and_then(Value::as_f64);
    let toll = match td {
        Some(t) if t.is_finite() && (t > 0.0 || (choice && t == 0.0)) && t <= 0.16 => t,
        _ => 0.03,
    };
    let mut m = Map::new();
    m.insert("kind".into(), json!(if choice { "compromise_navigation_choice" } else { "compromise_navigation" }));
    m.insert("timeWeight".into(), json!(time_weight));
    m.insert("tollDisutility".into(), json!(toll));
    m.insert("nogo".into(), json!(""));
    if choice {
        let t = value.and_then(|v| v.get("targetTollRatio")).and_then(Value::as_f64);
        m.insert("targetTollRatio".into(), json!(t.filter(|t| [0.25, 0.5, 0.75].contains(t))));
    }
    m
}

#[derive(Clone, Debug)]
pub struct Corridor {
    pub points: String,
    pub anchors: Vec<LatLon>,
    pub distances: Vec<f64>,
    pub nearest_meters: f64,
}

/// Trajet en cours de guidage et distance déjà parcourue (`context`).
pub struct RerouteContext<'a> {
    pub route: &'a Route,
    pub progress: f64,
    /// Le conducteur garde son mode : on rejoint ce tracé. Faux quand il vient d'en demander un autre.
    pub keep: bool,
    pub compromise_choice: Option<&'a CompromiseChoice>,
}

/// `corridor(context, from, to)` : points d'ancrage vers l'avant pour garder le tracé Compromis.
pub fn corridor(context: Option<&RerouteContext>, from: &Value, to: &Value) -> Option<Corridor> {
    let c = context?;
    let r = c.route;
    let total = r.cumulative().last().copied()?;
    let progress = c.progress;
    let dest = [to["lat"].as_f64()?, to["lon"].as_f64()?];
    if r.coordinates().is_empty()
        || !total.is_finite()
        || total < 2500.0
        || !progress.is_finite()
        || progress < 0.0
        || progress >= total - 2500.0
        || distance(*r.coordinates().last()?, dest) > 100.0
    {
        return None;
    }
    let a = [from["lat"].as_f64()?, from["lon"].as_f64()?];
    let mut nearest: Option<(f64, f64)> = None;
    let first = (progress - 100.0).max(0.0);
    let step = (250.0f64).max((total - first) / 1500.0);
    let mut d = first;
    while d < total - 1000.0 {
        let meters = distance(a, r.geom.point_at(d));
        if nearest.is_none_or(|(_, m)| meters < m) {
            nearest = Some((d, meters));
        }
        d += step;
    }
    let (nd, nm) = nearest?;
    if nm > 3000.0 {
        return None;
    }
    let begin = progress.max(nd) + (1500.0f64).max(nm * 1.5);
    let span = total - begin;
    if span < 1200.0 {
        return None;
    }
    let spacing = (25000.0f64).max(span / 10.0);
    let mut spaced = Vec::new();
    let mut d = begin;
    while d < total - 1000.0 && spaced.len() < 11 {
        spaced.push(d);
        d += spacing;
    }
    // Un point au milieu de chaque tronçon payant ou gratuit : sinon le recalcul reste sur l'autoroute
    // entre deux points éloignés et repasse par le péage que la route choisie contournait.
    let mut distances = toll_runs(r, begin, total - 1000.0);
    distances.truncate(18);
    for d in spaced {
        if distances.iter().all(|x| (x - d).abs() > 4000.0) {
            distances.push(d);
        }
    }
    distances.sort_by(f64::total_cmp);
    let anchors: Vec<LatLon> = distances.iter().map(|&d| r.geom.point_at(d)).collect();
    let pt = |lon: f64, lat: f64| format!("{},{}", n(lon), n(lat));
    let mut parts = vec![pt(from["lon"].as_f64()?, a[0])];
    parts.extend(anchors.iter().map(|p| pt(p[1], p[0])));
    parts.push(pt(dest[1], dest[0]));
    Some(Corridor { points: parts.join("|"), anchors, distances, nearest_meters: nm })
}

/// Milieux des tronçons d'autoroute (payants, gratuits) et des détours qui les séparent, entre `begin` et `end`.
/// Les détours comptent : une barrière de péage peut se trouver sur une autoroute notée gratuite.
fn toll_runs(r: &Route, begin: f64, end: f64) -> Vec<f64> {
    let mut runs: Vec<((bool, bool), f64, f64)> = Vec::new();
    for s in &r.roads.segments {
        let key = (s.toll, s.road_class == "motorway");
        match runs.last_mut() {
            Some(l) if l.0 == key => l.2 = s.to,
            _ => runs.push((key, s.from, s.to)),
        }
    }
    if runs.iter().all(|x| x.0 == (false, false)) {
        return Vec::new();
    }
    runs.iter()
        .map(|&(_, from, to)| (from.max(begin), to.min(end)))
        .filter(|(from, to)| to - from >= 800.0)
        .map(|(from, to)| (from + to) / 2.0)
        .collect()
}

/// Reste-t-il une portion payante devant le véhicule ?
fn toll_ahead(c: &RerouteContext) -> bool {
    c.route.roads.segments.iter().any(|s| s.toll && s.to > c.progress)
}

/// `score(route, p, weight)` : coût total + valeur du temps (pondérée).
pub fn score(route: &Route, p: &Profile, weight: f64) -> f64 {
    let c = cost_breakdown(route, p);
    if c.complete { c.total_euros.unwrap_or(f64::NAN) + weight * p.price * route.seconds / 3600.0 } else { f64::INFINITY }
}

/// `localShare(route)` de la politique de recalcul (part des petites voies, en proportion de `km`).
pub fn local_share(route: &Route) -> f64 {
    let small = |c: &str| matches!(c, "residential" | "living_street" | "service" | "unclassified");
    route.roads.segments.iter().fold(0.0, |n, s| n + if small(&s.road_class) || s.narrow { s.km } else { 0.0 }) / (0.001f64).max(route.km)
}

/// `betterTraffic(candidate, current, p)`.
pub fn better_traffic(candidate: &Route, current: &Route, strategy_of_current: Option<&Map<String, Value>>, p: &Profile) -> bool {
    let weight = strategy(strategy_of_current)["timeWeight"].as_f64().unwrap_or(8.0);
    let (sc, sn) = (score(candidate, p, weight), score(current, p, weight));
    sc.is_finite() && sc < sn - 0.05 && local_share(candidate) <= (0.1f64).max(local_share(current) + 0.05)
}

#[derive(Clone, Debug)]
pub struct Rerouted {
    pub route: Route,
    pub routing_strategy: Option<Map<String, Value>>,
    pub preserved: bool,
    pub anchor_count: usize,
    pub fallback_reason: Option<String>,
    pub time_weight: Option<f64>,
    pub is_baseline: bool,
    pub compromise_choice: Option<CompromiseChoice>,
    pub selection_role: Option<&'static str>,
}

impl Planner {
    /// `reroute(from, to, profile, habitual, heading, drivingMode, strategy, context)`.
    #[allow(clippy::too_many_arguments)]
    pub fn reroute(
        &mut self,
        native: &mut dyn Native,
        mut traffic: Option<&mut dyn Traffic>,
        from: &Value,
        to: &Value,
        profile: &Profile,
        habitual: bool,
        heading: Option<f64>,
        driving_mode: &str,
        strat: Option<&Map<String, Value>>,
        context: Option<&RerouteContext>,
    ) -> Result<Rerouted, PlanError> {
        // On vise la fin du tracé suivi : le calcul de départ l'a déjà déplacée si l'adresse tombait sur un îlot
        // de voies isolé. L'adresse brute, elle, ferait échouer tous les recalculs.
        let end = context.and_then(|c| c.route.coordinates().last()).map(|e| json!({ "lat": e[0], "lon": e[1], "label": to["label"] }));
        let to = end.as_ref().unwrap_or(to);
        if profile.extreme {
            let mut p = profile.clone();
            p.extreme = true;
            let mut sink = |_: &str| {};
            let result = self.plan(native, traffic, from, to, &p, heading, Arc::new(AtomicBool::new(false)), &mut sink, None)?;
            let out = result.routes.into_iter().next().ok_or_else(|| PlanError::from("Recalcul Extremiling indisponible.".to_string()))?;
            return Ok(Rerouted {
                routing_strategy: out.routing_strategy.or_else(|| strat.cloned()),
                route: out.route,
                preserved: false,
                anchor_count: 0,
                fallback_reason: None,
                time_weight: None,
                is_baseline: false,
                compromise_choice: None,
                selection_role: None,
            });
        }
        let compromise = !habitual && driving_mode == "compromise";
        // Les exclusions n'ont servi qu'à découvrir le trajet initial : aucun mode ne les garde au recalcul.
        let navigation_strategy: Option<Map<String, Value>> = if compromise {
            Some(strategy(strat))
        } else {
            strat.map(|s| {
                let mut s = s.clone();
                s.insert("nogo".into(), json!(""));
                s
            })
        };
        let p = profile.clone();
        let speed = if habitual || compromise { 130.0 } else { 110.0 };
        let points = format!(
            "{},{}|{},{}",
            n(from["lon"].as_f64().unwrap_or(f64::NAN)),
            n(from["lat"].as_f64().unwrap_or(f64::NAN)),
            n(to["lon"].as_f64().unwrap_or(f64::NAN)),
            n(to["lat"].as_f64().unwrap_or(f64::NAN))
        );
        let session = native.request("localBegin", json!({ "from": from, "to": to, "profile": profile_json(&p) }))?["session"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| String::from("Session de calcul indisponible"))?
            .to_string();
        let result = self.reroute_session(
            native,
            match traffic {
                Some(ref mut t) => Some(&mut **t),
                None => None,
            },
            &session,
            &p,
            &points,
            speed,
            habitual,
            heading,
            driving_mode,
            compromise,
            navigation_strategy,
            context,
            from,
            to,
            strat,
        );
        let _ = native.request("localEnd", json!({ "session": session }));
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn reroute_session(
        &mut self,
        native: &mut dyn Native,
        traffic: Option<&mut dyn Traffic>,
        session: &str,
        p: &Profile,
        points: &str,
        speed: f64,
        habitual: bool,
        heading: Option<f64>,
        driving_mode: &str,
        compromise: bool,
        nav: Option<Map<String, Value>>,
        context: Option<&RerouteContext>,
        from: &Value,
        to: &Value,
        _strat: Option<&Map<String, Value>>,
    ) -> Result<Rerouted, PlanError> {
        let nav_kind = nav.as_ref().and_then(|s| s.get("kind")).and_then(Value::as_str).unwrap_or("");
        let nogo = if nav_kind == "traffic_mix" {
            String::new()
        } else {
            nav.as_ref().and_then(|s| s.get("nogo")).and_then(Value::as_str).unwrap_or("").to_string()
        };
        let time_weight = nav
            .as_ref()
            .and_then(|s| s.get("timeWeight"))
            .and_then(Value::as_f64)
            .unwrap_or(if driving_mode == "compromise" { 8.0 } else { 0.0 });
        let toll_disutility =
            nav.as_ref().and_then(|s| s.get("tollDisutility")).and_then(Value::as_f64).filter(|t| *t != 0.0).unwrap_or(0.0);
        let mode = if habitual {
            "fast"
        } else if driving_mode == "compromise" {
            "compromise"
        } else {
            "thermal"
        };
        let (label, route_mode) = if habitual {
            ("Le plus rapide", "reference")
        } else if driving_mode == "compromise" {
            ("Compromis", "compromise")
        } else {
            ("Éco", "eco")
        };
        let traffic_on = traffic.as_deref().is_some_and(|t| t.enabled());
        let common = |extra: Value| -> Value {
            let mut m = json!({
                "session": session, "points": points, "speed": speed, "avoid": p.no_highways, "toll": p.no_tolls,
                "penalty": 1, "last": "", "nogo": nogo, "timeWeight": time_weight, "tollDisutility": toll_disutility,
            });
            for (k, v) in extra.as_object().unwrap() {
                m[k] = v.clone();
            }
            m
        };
        let candidate = |native: &mut dyn Native,
                         nogo_arg: &str,
                         tag: &str,
                         preserve: Option<&Corridor>,
                         no_tolls: bool|
         -> Result<Rerouted, PlanError> {
            let no_tolls = no_tolls || p.no_tolls;
            let mut job = json!({
                "nogo": nogo_arg, "op": if preserve.is_some() { "corridor" } else { "single" }, "tag": tag, "mode": mode,
                "maxMs": if preserve.is_some() { 24000 } else if traffic_on { 14000 } else { 18000 },
                "heading": heading, "toll": no_tolls,
            });
            if let Some(c) = preserve {
                job["points"] = json!(c.points);
            }
            let q = native.request("localJob", common(job))?;
            let Some(raw) = q["routes"].get(0).filter(|r| !r.is_null()) else {
                return Err(q["error"].as_str().unwrap_or("Recalcul non terminé dans le délai.").to_string().into());
            };
            let replay = if preserve.is_some() {
                json!({ "routes": q["routes"] })
            } else {
                native.request(
                    "localJob",
                    common(json!({ "op": "fixed", "tag": format!("{tag}-replay"), "mode": mode, "maxMs": 4000, "last": raw["name"], "toll": no_tolls })),
                )?
            };
            if preserve.is_some() && q["evaluation"] != "native-complete-legs" {
                return Err("Évaluation du parcours Compromis indisponible.".to_string().into());
            }
            let checked = replay["routes"].get(0).filter(|r| !r.is_null());
            let same = checked.is_some_and(|c| {
                raw["data"]["features"][0]["geometry"]["coordinates"] == c["data"]["features"][0]["geometry"]["coordinates"]
            });
            if !same {
                return Err("Évaluation du nouveau trajet indisponible.".to_string().into());
            }
            let out = build::route(&checked.unwrap()["data"], label, p, route_mode, None)?;
            if !costs::allowed(&out, p) {
                return Err("Nouveau trajet incompatible avec les options.".to_string().into());
            }
            Ok(Rerouted {
                route: out,
                routing_strategy: nav.clone(),
                preserved: preserve.is_some(),
                anchor_count: preserve.map_or(0, |c| c.anchors.len()),
                fallback_reason: None,
                time_weight: None,
                is_baseline: false,
                compromise_choice: None,
                selection_role: None,
            })
        };
        let eco = !compromise && !habitual;
        let kept = context.filter(|c| c.keep);
        // Un Éco sans péage devant lui le reste.
        let free = eco && kept.is_some_and(|c| !toll_ahead(c));
        let continuity = if habitual { None } else { corridor(kept, from, to) };
        let mut continuity_error: Option<String> = None;
        let mut out: Option<Rerouted> = None;
        if let Some(c) = &continuity {
            match candidate(native, "", "nav-corridor", Some(c), free) {
                Ok(r) => out = Some(r),
                Err(e) => continuity_error = Some(e.message),
            }
        }
        let mut out = match out {
            Some(o) => o,
            None if eco => {
                // La recherche Éco ne compte que le carburant : on lui oppose toujours la route sans péage.
                let best = candidate(native, &nogo, "nav-free", None, true);
                if free && best.is_ok() {
                    best?
                } else {
                    let other = candidate(native, &nogo, "nav-route", None, false);
                    match (best, other) {
                        (Ok(a), Ok(b)) => {
                            if score(&b.route, p, 0.0) < score(&a.route, p, 0.0) {
                                b
                            } else {
                                a
                            }
                        }
                        (Ok(x), Err(_)) | (Err(_), Ok(x)) => x,
                        (Err(_), Err(e)) => return Err(e),
                    }
                }
            }
            None => candidate(native, &nogo, "nav-route", None, false)?,
        };
        if let Some(t) = traffic {
            // Le trafic est facultatif : une panne ne doit pas faire échouer le recalcul.
            let _ = t.refresh(&[&out.route], 0, 6);
            t.apply(&mut out.route, p, None);
            let avoids = t.avoid(&out.route);
            if let Some(first) = avoids.first()
                && let Ok(mut alt) = candidate(native, first, "nav-traffic", None, free)
            {
                t.apply(&mut alt.route, p, None);
                let (base_cost, alt_cost) = (cost_breakdown(&out.route, p), cost_breakdown(&alt.route, p));
                let closed = |r: &Route| r.traffic.as_ref().is_some_and(|t| t.closed_ahead);
                let better = if habitual {
                    alt.route.seconds < out.route.seconds - 30.0
                } else if compromise {
                    better_traffic(&alt.route, &out.route, nav.as_ref(), p)
                } else {
                    base_cost.complete
                        && alt_cost.complete
                        && alt_cost.total_euros.unwrap_or(f64::NAN) < base_cost.total_euros.unwrap_or(f64::NAN) - 0.05
                };
                if !closed(&alt.route) && (closed(&out.route) || better) {
                    out = alt;
                }
            }
            if out.route.traffic.as_ref().is_some_and(|t| t.closed_ahead) {
                return Err("Fermeture signalée sur le trajet. Aucune déviation vérifiée disponible pour le moment.".to_string().into());
            }
        }
        out.routing_strategy = nav;
        if compromise {
            out.selection_role = Some("compromise");
            if let Some(ch) = context.and_then(|c| c.compromise_choice) {
                let mut ch = ch.clone();
                ch.reference_toll_euros = f64::NAN;
                ch.actual_toll_ratio = None;
                out.compromise_choice = Some(ch);
            }
            out.fallback_reason = continuity_error;
            out.time_weight = Some(time_weight);
        }
        out.is_baseline = habitual;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route::RoadSegment;

    #[test]
    fn anchors_cover_the_toll_bypass() {
        let seg =
            |from: f64, to: f64, class: &str, toll: bool| RoadSegment { from, to, road_class: class.into(), toll, ..Default::default() };
        let mut r = Route::default();
        assert!(toll_runs(&r, 0.0, 50_000.0).is_empty());
        r.roads.segments = vec![
            seg(0.0, 20_000.0, "motorway", true),
            seg(20_000.0, 26_000.0, "primary", false),
            seg(26_000.0, 50_000.0, "motorway", false),
        ];
        // Un point sur le détour (km 23) : sans lui, le recalcul resterait sur l'autoroute et paierait la barrière.
        assert_eq!(toll_runs(&r, 10_000.0, 49_000.0), vec![15_000.0, 23_000.0, 37_500.0]);
    }

    #[test]
    fn strategy_accepts_missing_fields() {
        let s = strategy(Some(&Map::new()));
        assert_eq!((s["timeWeight"].as_f64(), s["tollDisutility"].as_f64()), (Some(8.0), Some(0.03)));
    }
}
