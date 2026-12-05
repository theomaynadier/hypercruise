//! Estimation locale et partielle du trafic (port de `traffic-engine.js`). Les observations courantes
//! ne sont pas une prévision : leur poids décroît avec l'âge et la distance dans le temps.
//! L'estimation ne change jamais le modèle physique, seulement `seconds` et `route.traffic`.

use crate::build::{angle_delta, bearing};
use crate::geo::{LatLon, distance, project};
use crate::profile::Profile;
use crate::route::{Route, TrafficEffect, TrafficSection};
use std::collections::HashMap;

/// Âge maximal d'une observation (ms).
pub const MAX_AGE: f64 = 900_000.0;
const HORIZON: f64 = 3600.0;
const G: f64 = 9.80665;

/// Mesure de vitesse sur un tronçon de route (`[lat, lon]` dans l'ordre du tracé).
#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    pub line: Vec<LatLon>,
    /// ms depuis l'époque.
    pub observed_at: f64,
    pub confidence: f64,
    pub current_speed: Option<f64>,
    pub free_flow_speed: Option<f64>,
    pub speed_ratio: Option<f64>,
    pub road_closure: bool,
}

impl Observation {
    /// Rapport vitesse actuelle / vitesse libre, s'il est connu (`route-traffic.js`).
    pub fn ratio(&self) -> Option<f64> {
        self.speed_ratio.or_else(|| match (self.current_speed, self.free_flow_speed) {
            (Some(c), Some(f)) if f > 0.0 => Some(c / f),
            _ => None,
        })
    }

    /// Classement d'affichage : `Some(true)` = bouchon, `Some(false)` = ralenti, `None` = fluide.
    pub fn jam(&self) -> Option<bool> {
        if self.road_closure {
            return Some(true);
        }
        match self.ratio() {
            Some(r) if (0.0..0.35).contains(&r) => Some(true),
            Some(r) if (0.35..0.5).contains(&r) => Some(false),
            _ => None,
        }
    }
}

fn finite(x: f64) -> bool {
    x.is_finite()
}

/// Observation exploitable : géométrie bornée, assez récente, confiance ≥ 0,5, vitesses plausibles.
pub fn valid(o: &Observation, now: f64) -> bool {
    let speeds = matches!((o.current_speed, o.free_flow_speed), (Some(c), Some(f)) if finite(c) && (0.0..=250.0).contains(&c) && finite(f) && f > 0.0 && f <= 250.0);
    let ratio = o.speed_ratio.is_some_and(|r| finite(r) && (0.0..=1.0).contains(&r));
    (2..=2500).contains(&o.line.len())
        && o.line.iter().all(|q| finite(q[0]) && finite(q[1]) && q[0].abs() <= 85.0 && q[1].abs() <= 180.0)
        && finite(o.observed_at)
        && now - o.observed_at <= MAX_AGE
        && o.observed_at <= now + 2000.0
        && finite(o.confidence)
        && (0.5..=1.0).contains(&o.confidence)
        && (speeds || ratio)
}

/// Poids d'une observation selon le temps écoulé avant d'atteindre le tronçon.
pub fn persistence(seconds: f64) -> f64 {
    if seconds >= HORIZON { 0.0 } else { (-(seconds - 300.0).max(0.0) / 1000.0).exp() }
}

/// Durée de base cumulée (s) le long du trajet, tronçon par tronçon (`baseTimeAt`).
struct Timeline {
    rows: Vec<(f64, f64, f64, f64)>, // from, to, start, seconds
    sum: f64,
    base: f64,
    total: f64,
}

impl Timeline {
    fn new(r: &Route) -> Self {
        let base = r.traffic.as_ref().and_then(|t| t.base_seconds).unwrap_or(if r.original_seconds != 0.0 {
            r.original_seconds
        } else {
            r.seconds
        });
        let mut sum = 0.0;
        let rows = r
            .roads
            .segments
            .iter()
            .map(|s| {
                let row = (s.from, s.to, sum, s.base_seconds);
                sum += s.base_seconds;
                row
            })
            .collect();
        Self { rows, sum, base, total: r.geom.cumulative.last().copied().unwrap_or(0.0) }
    }

    fn at(&self, progress: f64) -> f64 {
        if self.sum == 0.0 || self.rows.is_empty() {
            return self.base * (progress / self.total.max(1.0)).clamp(0.0, 1.0);
        }
        let (mut lo, mut hi) = (0usize, self.rows.len() - 1);
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if self.rows[mid].1 < progress {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let (from, to, start, seconds) = self.rows[lo];
        (start + seconds * ((progress - from) / (to - from).max(1.0)).clamp(0.0, 1.0)) * self.base / self.sum
    }
}

const GRID: f64 = 0.002;

struct Index {
    grid: HashMap<(i64, i64), Vec<usize>>,
}

impl Index {
    fn new(coords: &[LatLon]) -> Self {
        let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for i in 0..coords.len().saturating_sub(1) {
            let (a, b) = (coords[i], coords[i + 1]);
            let y0 = (a[0].min(b[0]) / GRID).floor() as i64;
            let y1 = (a[0].max(b[0]) / GRID).floor() as i64;
            let x0 = (a[1].min(b[1]) / GRID).floor() as i64;
            let x1 = (a[1].max(b[1]) / GRID).floor() as i64;
            if (y1 - y0 + 1) * (x1 - x0 + 1) > 4000 {
                continue;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    grid.entry((y, x)).or_default().push(i);
                }
            }
        }
        Self { grid }
    }
}

#[derive(Clone, Copy)]
struct Match {
    index: usize,
    progress: f64,
}

fn match_point(r: &Route, idx: &Index, p: LatLon) -> Option<Match> {
    let (y, x) = ((p[0] / GRID).floor() as i64, (p[1] / GRID).floor() as i64);
    let c = &r.geom.coordinates;
    let mut best: Option<(f64, Match)> = None;
    for dy in -1..=1 {
        for dx in -1..=1 {
            for &i in idx.grid.get(&(y + dy, x + dx)).map(Vec::as_slice).unwrap_or(&[]) {
                let q = project(p, c[i], c[i + 1]);
                if q.meters <= 35.0 && best.as_ref().is_none_or(|(m, _)| q.meters < *m) {
                    best = Some((q.meters, Match { index: i, progress: r.geom.cumulative[i] + distance(c[i], q.pos) }));
                }
            }
        }
    }
    best.map(|(_, m)| m)
}

/// Portion du trajet couverte par une observation (distances depuis le départ).
#[derive(Clone, Copy, Debug)]
pub struct Interval {
    pub from: f64,
    pub to: f64,
    pub obs: usize,
}

/// Recale chaque observation sur le trajet (même sens, écart < 250 m, cap à moins de 40°).
pub fn intervals(r: &Route, observations: &[Observation], now: f64) -> Vec<Interval> {
    let idx = Index::new(&r.geom.coordinates);
    let c = &r.geom.coordinates;
    let mut out = Vec::new();
    for (oi, o) in observations.iter().enumerate() {
        if !valid(o, now) {
            continue;
        }
        let mut previous: Option<(Match, LatLon)> = None;
        let mut budget: i32 = 600;
        for i in 1..o.line.len() {
            if budget <= 0 {
                break;
            }
            let (a, b) = (o.line[i - 1], o.line[i]);
            let length = distance(a, b);
            let n = ((length / 100.0).ceil() as usize).max(1);
            if length > 10000.0 {
                previous = None;
                continue;
            }
            for j in 0..=n {
                if budget <= 0 {
                    break;
                }
                budget -= 1;
                let point = [a[0] + (b[0] - a[0]) * j as f64 / n as f64, a[1] + (b[1] - a[1]) * j as f64 / n as f64];
                let q = match_point(r, &idx, point);
                if let (Some((pq, ppoint)), Some(q)) = (previous, q)
                    && q.progress > pq.progress + 1.0
                {
                    let span = q.progress - pq.progress;
                    let ground = distance(ppoint, point);
                    let heading = bearing(c[q.index], c[q.index + 1]);
                    if span < 250.0 && span <= ground * 1.35 + 10.0 && angle_delta(bearing(ppoint, point), heading).abs() < 40.0 {
                        out.push(Interval { from: pq.progress, to: q.progress, obs: oi });
                    }
                }
                previous = q.map(|q| (q, point));
            }
        }
    }
    out
}

fn calibrated_efficiency(p: &Profile) -> f64 {
    let v = 75.0 / 3.6;
    let force = p.calibration_mass * G * p.crr + 0.5 * p.air_density * p.cd_a * v * v;
    let energy = force * 100_000.0 + p.aux_power * 100_000.0 / v;
    energy / (p.base * p.fuel_energy)
}

/// Effet du trafic à partir de `progress` (m) : retard, surconsommation, tronçons touchés.
pub fn estimate(r: &Route, observations: &[Observation], p: &Profile, now: f64, progress: f64) -> TrafficEffect {
    let tl = Timeline::new(r);
    let total = tl.total;
    let base_seconds = tl.base;
    let remaining_base = (base_seconds - tl.at(progress)).max(0.0);
    let raw: Vec<Interval> = intervals(r, observations, now).into_iter().filter(|s| s.to > progress).collect();
    let mut cuts: Vec<f64> = vec![progress, total];
    for s in &raw {
        cuts.push(s.from.max(progress));
        cuts.push(s.to);
    }
    for s in &r.roads.segments {
        if s.to > progress {
            cuts.push(s.from.max(progress));
            cuts.push(s.to.min(total));
        }
    }
    cuts.retain(|x| *x >= progress && *x <= total);
    cuts.sort_by(f64::total_cmp);
    cuts.dedup();
    let (mut delay_seconds, mut extra_liters, mut observed_m, mut uncertain_m) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut closures = 0u32;
    let mut sections = Vec::new();
    let mut closure_seen: Vec<usize> = Vec::new();
    let mut events: Vec<(f64, bool, usize)> = Vec::new();
    for (i, s) in raw.iter().enumerate() {
        events.push((s.from, true, i));
        events.push((s.to, false, i));
    }
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut active: Vec<usize> = Vec::new();
    let mut ei = 0;
    let denom = calibrated_efficiency(p) * p.fuel_energy;
    for w in cuts.windows(2) {
        let (from, to) = (w[0], w[1]);
        let mid = (from + to) / 2.0;
        while ei < events.len() && events[ei].0 <= mid {
            let (_, add, i) = events[ei];
            ei += 1;
            if add {
                if !active.contains(&i) {
                    active.push(i);
                }
            } else {
                active.retain(|x| *x != i);
            }
        }
        if active.is_empty() {
            continue;
        }
        let mut options = active.clone();
        options.sort_by(|&a, &b| {
            let (oa, ob) = (&observations[raw[a].obs], &observations[raw[b].obs]);
            ob.confidence.total_cmp(&oa.confidence).then(ob.observed_at.total_cmp(&oa.observed_at))
        });
        let oi = raw[options[0]].obs;
        let o = &observations[oi];
        let base = (tl.at(to) - tl.at(from)).max(0.01);
        let speed = (to - from) / base * 3.6;
        let arrival = tl.at(from) - tl.at(progress) + delay_seconds;
        let weight = o.confidence * persistence(((now - o.observed_at) / 1000.0 + arrival).max(0.0));
        observed_m += to - from;
        if arrival > 900.0 {
            uncertain_m += to - from;
        }
        let ratio_in = o.speed_ratio.unwrap_or(1.0);
        let current = o.current_speed.filter(|c| finite(*c)).unwrap_or(speed * ratio_in);
        let free = o.free_flow_speed.filter(|f| finite(*f)).unwrap_or(speed);
        let ratio = (current / free.max(1.0)).clamp(0.0, 1.0);
        let target = (speed - (speed - current).max(0.0) * weight).max(2.0);
        let mut delay = ((to - from) / (target / 3.6) - base).max(0.0);
        let closed = o.road_closure && arrival < 1800.0 && o.confidence >= 0.7 && weight > 0.2;
        if closed {
            closures += 1;
            if !closure_seen.contains(&oi) {
                delay += 900.0 * weight;
                closure_seen.push(oi);
            }
        }
        let stop_rate = if ratio < 0.25 {
            1.5
        } else if ratio < 0.5 {
            0.5
        } else if ratio < 0.75 {
            0.15
        } else {
            0.0
        };
        let stops = (to - from) / 1000.0 * stop_rate * weight;
        let launch = 0.5 * p.mass * (speed.min(35.0) / 3.6).powi(2) * stops / denom.max(1.0);
        let idle = p.idle_rate * delay / 3600.0;
        let fuel = idle + launch;
        delay_seconds += delay;
        extra_liters += fuel;
        if delay > 0.0 || closed {
            sections.push(TrafficSection {
                from,
                to,
                delay_seconds: delay,
                extra_liters: fuel,
                arrival_seconds: arrival,
                confidence: o.confidence,
                closed,
            });
        }
    }
    TrafficEffect {
        extra_liters: Some(extra_liters),
        closed_ahead: closures > 0,
        delay_seconds: Some(delay_seconds),
        base_seconds: Some(base_seconds),
        remaining_seconds: remaining_base + delay_seconds,
        observed_km: observed_m / 1000.0,
        coverage: (observed_m / (total - progress).max(1.0)).clamp(0.0, 1.0),
        uncertain_km: uncertain_m / 1000.0,
        sections,
        updated_at: now,
        range_seconds: [(delay_seconds * 0.35).max(0.0), delay_seconds * 1.8],
        range_liters: [extra_liters * 0.35, extra_liters * 1.8],
    }
}

/// Applique l'estimation au trajet : `traffic` et durée totale `seconds` (`apply`).
pub fn apply(r: &mut Route, observations: &[Observation], p: &Profile, now: f64) {
    let t = estimate(r, observations, p, now, 0.0);
    r.seconds = t.base_seconds.unwrap_or(r.seconds) + t.delay_seconds.unwrap_or(0.0);
    r.traffic = Some(t);
}

/// Points « À éviter » (`lon,lat,rayon`) : tronçons très ralentis ou fermés, proches dans le temps (`avoid`).
pub fn avoid(r: &Route) -> Vec<String> {
    let Some(t) = &r.traffic else { return Vec::new() };
    let mut groups: Vec<TrafficSection> = Vec::new();
    for s in &t.sections {
        match groups.last_mut() {
            Some(last) if s.from - last.to < 150.0 => {
                last.to = s.to;
                last.delay_seconds += s.delay_seconds;
                last.closed |= s.closed;
            }
            _ => groups.push(s.clone()),
        }
    }
    let total = r.geom.cumulative.last().copied().unwrap_or(0.0);
    let mut kept: Vec<TrafficSection> = groups
        .into_iter()
        .filter(|s| (s.delay_seconds > 90.0 || s.closed) && s.arrival_seconds < 1800.0 && s.from > 500.0 && total - s.to > 500.0)
        .collect();
    kept.sort_by(|a, b| b.delay_seconds.total_cmp(&a.delay_seconds));
    kept.into_iter()
        .take(2)
        .map(|s| {
            let p = r.geom.point_at((s.from + s.to) / 2.0);
            format!("{},{},120", p[1], p[0])
        })
        .collect()
}

/// Points du trajet à interroger : positions atteintes dans 2, 7, 15, 25, 40 puis 1 minutes (`sample`).
pub fn sample(routes: &[&Route], progress: f64, max: usize) -> Vec<LatLon> {
    let mut out: Vec<LatLon> = Vec::new();
    let timelines: Vec<Timeline> = routes.iter().map(|r| Timeline::new(r)).collect();
    for minute in [2.0, 7.0, 15.0, 25.0, 40.0, 1.0] {
        for (r, tl) in routes.iter().zip(&timelines) {
            let begin = if routes.len() == 1 { progress } else { 0.0 };
            let at = tl.at(begin) + minute * 60.0;
            if at > tl.at(tl.total) {
                continue;
            }
            let (mut lo, mut hi) = (begin, tl.total);
            for _ in 0..18 {
                let mid = (lo + hi) / 2.0;
                if tl.at(mid) < at {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let p = r.geom.point_at((lo + hi) / 2.0);
            if out.iter().all(|q| distance(*q, p) > 200.0) {
                out.push(p);
            }
            if out.len() >= max {
                return out;
            }
        }
    }
    out
}

/// Tronçons du trajet traversés par un bouchon (`true`) ou un ralentissement (`false`), fusionnés par état
/// (`route-traffic.js`, affichage seulement : aucune durée n'en dépend).
pub fn jam_runs(r: &Route, observations: &[Observation], now: f64) -> Vec<(f64, f64, bool)> {
    let shown: Vec<Observation> = observations
        .iter()
        .filter_map(|o| {
            let jam = o.jam()?;
            let ratio = o.ratio().map_or(if jam { 0.2 } else { 0.6 }, |x| x.clamp(0.0, 1.0));
            Some(Observation { speed_ratio: Some(ratio), ..o.clone() })
        })
        .collect();
    let jams: Vec<bool> = shown.iter().map(|o| o.jam().unwrap_or(false)).collect();
    let mut iv = intervals(r, &shown, now);
    iv.sort_by(|a, b| a.from.total_cmp(&b.from).then(a.to.total_cmp(&b.to)));
    let mut runs: Vec<(f64, f64, bool)> = Vec::new();
    for s in iv {
        let jam = jams[s.obs];
        match runs.last_mut() {
            Some(last) if last.2 == jam && s.from <= last.1 + 1.0 => last.1 = last.1.max(s.to),
            _ => runs.push((s.from, s.to, jam)),
        }
    }
    runs.sort_by_key(|r| r.2);
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persistence_decays_then_vanishes() {
        assert_eq!(persistence(0.0), 1.0);
        assert_eq!(persistence(300.0), 1.0);
        assert!((persistence(1300.0) - (-1.0f64).exp()).abs() < 1e-12);
        assert_eq!(persistence(3600.0), 0.0);
    }

    #[test]
    fn validity_rules() {
        let ok = Observation {
            line: vec![[43.0, 0.0], [43.001, 0.0]],
            observed_at: 1_000_000.0,
            confidence: 0.9,
            current_speed: Some(30.0),
            free_flow_speed: Some(90.0),
            speed_ratio: None,
            road_closure: false,
        };
        assert!(valid(&ok, 1_000_500.0));
        assert!(!valid(&ok, 1_000_000.0 + MAX_AGE + 1.0));
        assert!(!valid(&Observation { confidence: 0.4, ..ok.clone() }, 1_000_500.0));
        assert!(!valid(&Observation { current_speed: None, ..ok.clone() }, 1_000_500.0));
        assert_eq!(ok.jam(), Some(true));
        assert_eq!(Observation { current_speed: Some(40.0), ..ok.clone() }.jam(), Some(false));
        assert_eq!(Observation { current_speed: Some(80.0), ..ok.clone() }.jam(), None);
    }
}
