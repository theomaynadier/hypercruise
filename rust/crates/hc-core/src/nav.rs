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
