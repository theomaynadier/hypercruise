//! Guidage : calage du GPS sur le trajet (`nav-motion.js`, `Motion.match`) et état de guidage
//! (prochaine manœuvre, reste à parcourir, route et limitation courantes).

use crate::build::{angle_delta, bearing};
use crate::geo::{LatLon, distance, project};
use crate::route::Route;

#[derive(Clone, Debug)]
pub struct Fix {
    pub lat: f64,
    pub lon: f64,
    pub accuracy: f64,
    /// km/h
    pub speed: f64,
    pub bearing: Option<f64>,
    pub time_ms: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Match {
    pub index: usize,
    pub progress: f64,
    pub meters: f64,
    pub pos: LatLon,
}

fn clamp(x: f64, a: f64, b: f64) -> f64 {
    x.max(a).min(b)
}

/// `HC.match(route, point, null)` : recherche sur tout le trajet.
pub fn full_match(route: &Route, p: LatLon) -> Option<Match> {
    let (c, cum) = (route.coordinates(), route.cumulative());
    if c.len() < 2 {
        return None;
    }
    let mut best: Option<Match> = None;
    for i in 0..c.len() - 1 {
        let q = project(p, c[i], c[i + 1]);
        if best.is_none_or(|b| q.meters < b.meters) {
            best = Some(Match { index: i, progress: cum[i] + distance(c[i], q.pos), meters: q.meters, pos: q.pos });
        }
    }
    best
}

/// Calage d'une suite de positions GPS sur le trajet, avec mémoire de la dernière position calée.
#[derive(Default, Debug)]
pub struct Matcher {
    last: Option<Match>,
    last_fix_time: Option<f64>,
    reacquired_at: Option<f64>,
}

impl Matcher {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// `None` : le véhicule n'est pas sur le trajet (précision insuffisante ou trop loin).
    pub fn match_fix(&mut self, route: &Route, fix: &Fix, heading: Option<f64>) -> Option<Match> {
        if !fix.accuracy.is_finite() || fix.accuracy > 50.0 {
            return None;
        }
        let (c, cum) = (route.coordinates(), route.cumulative());
        if c.len() < 2 {
            return None;
        }
        let time = fix.time_ms;
        let dt = self.last_fix_time.map_or(0.0, |t| clamp((time - t) / 1000.0, 0.0, 15.0));
        if self.last_fix_time.is_some_and(|t| time - t > 20000.0) {
            self.last = None;
        }
        self.last_fix_time = Some(time);
        let (mut begin, mut end) = (0usize, c.len() - 1);
        if let Some(l) = self.last {
            let reach = (110.0f64).max(dt * 55.0 + 10.0);
            let (low, high) = (l.progress - reach, l.progress + reach);
            begin = cum.partition_point(|&x| x < low).saturating_sub(1);
            let upto = cum.partition_point(|&x| x <= high).saturating_sub(1).max(begin);
            end = (upto + 1).min(c.len() - 1);
        }
        let p = [fix.lat, fix.lon];
        let (mut best, mut score): (Option<Match>, f64) = (None, f64::INFINITY);
        for i in begin..end {
            let q = project(p, c[i], c[i + 1]);
            let progress = cum[i] + distance(c[i], q.pos);
            if let Some(l) = self.last
                && (progress - l.progress).abs() > (90.0f64).max(dt * 55.0)
            {
                continue;
            }
            if let Some(h) = heading
                && angle_delta(h, bearing(c[i], c[i + 1])).abs() > 105.0
            {
                continue;
            }
            let mut s = q.meters;
            if let Some(l) = self.last {
                s += (progress - l.progress).abs() * 0.08;
            }
            if s < score {
                score = s;
                best = Some(Match { index: i, progress, meters: q.meters, pos: q.pos });
            }
        }
        let radius = clamp(fix.accuracy * 1.6, 25.0, 50.0);
        // Une fenêtre de progression périmée ne doit pas transformer une position sur le trajet en écart.
        if best.is_none_or(|b| b.meters > radius) && self.reacquired_at.is_none_or(|t| time - t >= 2000.0) {
            self.reacquired_at = Some(time);
            if let Some(q) = full_match(route, p)
                && q.meters <= radius
                && heading.is_none_or(|h| angle_delta(h, bearing(c[q.index], c[q.index + 1])).abs() <= 105.0)
            {
                best = Some(q);
            }
        }
        let best = best.filter(|b| b.meters <= radius)?;
        self.last = Some(best);
        Some(best)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Maneuver {
    /// Type BRouter converti par `build::route` (8 tout droit, 15 gauche, 10 droite, 4 arrivée, 26 rond-point…).
    pub kind: i32,
    pub instruction: String,
    pub distance: f64,
    pub exit: Option<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct Guidance {
    pub progress: f64,
    pub total: f64,
    pub remaining_m: f64,
    pub remaining_s: f64,
    pub next: Option<Maneuver>,
    pub then: Option<Maneuver>,
    pub road_ref: String,
    pub road_class: String,
    pub limit: Option<i64>,
    pub arrived: bool,
}

/// Rayon (m) autour de l'arrivée sous lequel le guidage est terminé.
pub const ARRIVAL_M: f64 = 30.0;

/// État de guidage à `progress` mètres du départ.
pub fn guidance(route: &Route, progress: f64) -> Guidance {
    let total = route.cumulative().last().copied().unwrap_or(0.0);
    let progress = clamp(progress, 0.0, total);
    let remaining_m = total - progress;
    // Durée restante : temps du moteur par tronçon, ramené à la durée annoncée du trajet.
    let segs = &route.roads.segments;
    let base: f64 = segs.iter().map(|s| s.base_seconds).sum();
    let ahead: f64 = segs
        .iter()
        .map(|s| {
            let len = (s.to - s.from).max(1e-9);
            s.base_seconds * clamp((s.to - progress) / len, 0.0, 1.0)
        })
        .sum();
    let remaining_s = if base > 0.0 {
        ahead / base * route.seconds
    } else if total > 0.0 {
        route.seconds * remaining_m / total
    } else {
        0.0
    };
    let cum = route.cumulative();
    let mut maneuvers: Vec<Maneuver> = route
        .steps
        .iter()
        .filter(|s| s.begin > 0 && s.begin < cum.len())
        .map(|s| Maneuver { kind: s.kind, instruction: s.instruction.clone(), distance: cum[s.begin] - progress, exit: s.exit })
        .filter(|m| m.distance >= -12.0)
        .collect();
    maneuvers.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    let seg = segs.iter().find(|s| s.to >= progress).or(segs.last());
    let limit = route.speed_limits.iter().find(|l| l.from <= progress && progress <= l.to).and_then(|l| l.value);
    Guidance {
        progress,
        total,
        remaining_m,
        remaining_s,
        next: maneuvers.first().cloned().map(|mut m| {
            m.distance = m.distance.max(0.0);
            m
        }),
        then: maneuvers.get(1).cloned(),
        road_ref: seg.map(|s| s.road_ref.clone()).unwrap_or_default(),
        road_class: seg.map(|s| s.road_class.clone()).unwrap_or_default(),
        limit,
        arrived: remaining_m <= ARRIVAL_M,
    }
}

/// `HCNavPolicy.target` : vitesse conseillée (km/h) pour une limitation donnée. Éco lève le pied
/// au-dessus de 80 ; Compromis revient à mi-chemin du plafond normal ; Rapide/référence suit la limite.
pub fn speed_target(limit: f64, route: &Route, comfort_cap: f64, expressway: bool) -> Option<f64> {
    if !(limit > 0.0) {
        return None;
    }
    if route.mode == "reference" || route.mode == "fast" {
        return Some(limit);
    }
    let eco = if limit > 120.0 {
        110.0
    } else if limit > 110.0 {
        105.0
    } else if limit > 100.0 {
        100.0
    } else if limit > 90.0 {
        95.0
    } else if limit > 80.0 {
        85.0
    } else {
        limit
    };
    let normal = 130.0f64.min(limit).min(comfort_cap);
    let capped = eco.min(normal);
    if route.plan.extreme || route.mode == "extreme" {
        // `extremiling.drivingPolicy == 'adaptive-70'` (posée par l'optimiseur sur les routes `extreme`) :
        // sur voie rapide on garde le plafond Éco, ailleurs 70 km/h au plus.
        let adaptive_70 = route.mode == "extreme";
        return Some(if adaptive_70 && expressway { capped } else { 70.0f64.min(capped) });
    }
    if route.plan.cruise == crate::planner::GENTLE_CRUISE && !expressway {
        return Some(70.0f64.min(capped));
    }
    Some(if route.mode == "compromise" { normal.min(capped.max(((capped + normal) / 10.0).floor() * 5.0)) } else { capped })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeedState {
    /// Pas de limitation connue ou GPS invalide.
    Neutral,
    Green,
    Orange,
    Red,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpeedAdvice {
    pub state: SpeedState,
    pub limit: Option<f64>,
    /// Conseil (km/h), absent pour Rapide/référence ou limite inconnue.
    pub advice: Option<f64>,
    pub over_limit: bool,
}

/// Conseil de vitesse à `progress` mètres : limitation cartographiée, plafond de confort, voie rapide.
/// `speed` en km/h.
pub fn speed_advice(route: &Route, progress: f64, speed: f64) -> SpeedAdvice {
    let neutral = SpeedAdvice { state: SpeedState::Neutral, limit: None, advice: None, over_limit: false };
    let Some(row) = route
        .speed_limits
        .iter()
        .find(|s| progress >= s.from && progress < s.to)
        .or_else(|| route.speed_limits.last().filter(|s| progress >= s.from && progress <= s.to))
    else {
        return neutral;
    };
    let Some(limit) = row.value.map(|v| v as f64).filter(|v| (5.0..=150.0).contains(v)) else {
        return neutral;
    };
    let expressway = route.roads.segments.iter().find(|s| progress >= s.from && progress < s.to).is_some_and(|s| s.expressway);
    let advice = speed_target(limit, route, row.comfort_cap.filter(|c| c.is_finite()).unwrap_or(f64::INFINITY), expressway);
    let over_limit = speed > limit;
    let state = if !speed.is_finite() || speed < 0.0 {
        SpeedState::Neutral
    } else if speed > limit + 5.0 {
        SpeedState::Red
    } else if over_limit || advice.is_some_and(|a| speed > a) {
        SpeedState::Orange
    } else {
        SpeedState::Green
    };
    let shown = if route.mode == "reference" || route.mode == "fast" { None } else { advice };
    SpeedAdvice { state, limit: Some(limit), advice: shown, over_limit }
}

/// Vitesse (km/h) que suit la démo à `progress` : le conseil du tronçon (comme un conducteur qui suit
/// le guidage), sinon la vitesse moyenne du trajet plafonnée.
pub fn demo_speed(route: &Route, progress: f64) -> f64 {
    let total = route.cumulative().last().copied().unwrap_or(0.0);
    let average = if route.seconds > 0.0 { (total / route.seconds * 3.6).min(if route.plan.extreme { 65.0 } else { 90.0 }) } else { 50.0 };
    let a = speed_advice(route, progress, 0.0);
    match (a.advice, a.limit) {
        (Some(adv), Some(lim)) if adv > 0.0 => adv.min(lim),
        _ => average,
    }
}

/// Coût restant (carburant estimé + péages à venir).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveCost {
    pub liters: f64,
    pub fuel_euros: f64,
    /// Péages encore à payer ; `None` si le tarif du trajet est inconnu (jamais compté comme 0).
    pub toll_euros: Option<f64>,
    pub total_euros: Option<f64>,
}

pub fn live_cost(route: &Route, price: f64, progress: f64) -> LiveCost {
    let total = route.cumulative().last().copied().unwrap_or(0.0).max(1.0);
    let ahead = ((total - progress) / total).clamp(0.0, 1.0);
    let liters = route.native_fuel.liters * ahead;
    let fuel_euros = liters * price;
    let toll_euros = match &route.toll_quote {
        // Devis complet sans montant : inconnu, jamais 0.
        Some(q) if q.complete => {
            q.charges.as_ref().map_or(q.euros, |cs| Some(cs.iter().filter(|c| c.to > progress).map(|c| c.cents).sum::<f64>() / 100.0))
        }
        Some(_) => None,
        None if !route.toll && !route.roads.toll => Some(0.0),
        None => None,
    };
    LiveCost { liters, fuel_euros, toll_euros, total_euros: toll_euros.map(|t| t + fuel_euros) }
}

/// Étape de la liste : manœuvre avec sa distance depuis le départ.
#[derive(Clone, Debug, PartialEq)]
pub struct StepRow {
    pub kind: i32,
    pub instruction: String,
    pub at: f64,
    pub length: f64,
    pub point: LatLon,
}

pub fn step_rows(route: &Route) -> Vec<StepRow> {
    let (cum, c) = (route.cumulative(), route.coordinates());
    route
        .steps
        .iter()
        .filter(|s| s.begin < cum.len() && s.begin < c.len())
        .map(|s| StepRow {
            kind: s.kind,
            instruction: s.instruction.clone(),
            at: cum[s.begin],
            length: s.length.unwrap_or_else(|| cum.get(s.end).copied().unwrap_or(cum[s.begin]) - cum[s.begin]),
            point: c[s.begin],
        })
        .collect()
}

/// Route empruntée sur un tronçon continu (même numéro, ou à défaut même classe).
#[derive(Clone, Debug, PartialEq)]
pub struct RoadRow {
    pub name: String,
    pub class: String,
    pub from: f64,
    pub to: f64,
    pub toll: bool,
}

pub fn road_rows(route: &Route) -> Vec<RoadRow> {
    let mut rows: Vec<RoadRow> = Vec::new();
    for s in &route.roads.segments {
        let name = if s.road_ref.is_empty() { String::new() } else { s.road_ref.clone() };
        match rows.last_mut() {
            Some(r) if r.name == name && (!name.is_empty() || r.class == s.road_class) => {
                r.to = s.to;
                r.toll |= s.toll;
            }
            _ => rows.push(RoadRow { name, class: s.road_class.clone(), from: s.from, to: s.to, toll: s.toll }),
        }
    }
    // Les tronçons très courts sans numéro ne sont que du bruit : on les fond dans le précédent.
    let mut out: Vec<RoadRow> = Vec::new();
    for r in rows {
        match out.last_mut() {
            Some(p) if r.name.is_empty() && r.to - r.from < 300.0 => {
                p.to = r.to;
                p.toll |= r.toll;
            }
            _ => out.push(r),
        }
    }
    out
}

#[cfg(test)]
mod advice_tests {
    use super::*;

    fn route(mode: &str) -> Route {
        Route { mode: mode.into(), ..Route::default() }
    }

    #[test]
    fn eco_advice_matches_js_table() {
        let eco = route("eco");
        for (limit, want) in [(130.0, 110.0), (110.0, 100.0), (100.0, 95.0), (90.0, 85.0), (80.0, 80.0), (50.0, 50.0)] {
            assert_eq!(speed_target(limit, &eco, f64::INFINITY, false), Some(want), "limite {limit}");
        }
        assert_eq!(speed_target(130.0, &eco, 100.0, false), Some(100.0), "plafond de confort");
        assert_eq!(speed_target(0.0, &eco, f64::INFINITY, false), None);
    }

    #[test]
    fn fast_follows_limit_and_compromise_sits_between() {
        assert_eq!(speed_target(130.0, &route("fast"), 90.0, false), Some(130.0));
        // limite 130 : éco 110, normal 130 → max(110, floor(240/10)*5=120) = 120
        assert_eq!(speed_target(130.0, &route("compromise"), f64::INFINITY, false), Some(120.0));
        assert_eq!(
            speed_target(
                130.0,
                &Route { plan: crate::route::Plan { extreme: true, ..Default::default() }, ..route("eco") },
                f64::INFINITY,
                false
            ),
            Some(70.0)
        );
        // Extremiling optimisé (`mode == "extreme"`, adaptive-70) : plafond Éco sur voie rapide, 70 ailleurs.
        let adaptive = Route { plan: crate::route::Plan { extreme: true, ..Default::default() }, ..route("extreme") };
        assert_eq!(speed_target(130.0, &adaptive, f64::INFINITY, true), Some(110.0));
        assert_eq!(speed_target(130.0, &adaptive, f64::INFINITY, false), Some(70.0));
    }

    #[test]
    fn unknown_toll_is_never_zero() {
        let mut r = route("eco");
        r.toll = true;
        assert_eq!(live_cost(&r, 1.75, 0.0).toll_euros, None);
        assert_eq!(live_cost(&r, 1.75, 0.0).total_euros, None);
        r.toll = false;
        assert_eq!(live_cost(&r, 1.75, 0.0).toll_euros, Some(0.0));
    }
}
