//! Qualité d'un tracé (`route-quality.js`, docs/MOTEUR-MODES.md §4.8) : demi-tours, boucles et
//! contournements locaux dominés face à une référence.

use crate::geo::{LatLon, m};
use crate::route::Route;
use std::collections::HashMap;

const M_LAT: f64 = 111_195.0;

fn rad(x: f64) -> f64 {
    x * std::f64::consts::PI / 180.0
}

fn meters(a: LatLon, b: LatLon) -> f64 {
    let k = m::cos(rad((a[0] + b[0]) / 2.0));
    libm::hypot((b[0] - a[0]) * M_LAT, (b[1] - a[1]) * M_LAT * k)
}

fn bearing(a: LatLon, b: LatLon) -> f64 {
    let k = m::cos(rad((a[0] + b[0]) / 2.0));
    m::atan2((b[1] - a[1]) * k, b[0] - a[0]) * 180.0 / std::f64::consts::PI
}

fn turn(x: f64, y: f64) -> f64 {
    (((y - x + 540.0) % 360.0) - 180.0).abs()
}

fn cumulative(route: &Route) -> Vec<f64> {
    let c = &route.geom.cumulative;
    let pts = &route.geom.coordinates;
    if c.len() == pts.len() {
        return c.clone();
    }
    let mut out = vec![0.0];
    for i in 1..pts.len() {
        out.push(out[i - 1] + meters(pts[i - 1], pts[i]));
    }
    out
}

fn point_at(coords: &[LatLon], cum: &[f64], s: f64) -> LatLon {
    if s <= 0.0 {
        return coords[0];
    }
    if s >= *cum.last().unwrap() {
        return *coords.last().unwrap();
    }
    let (mut lo, mut hi) = (0usize, cum.len() - 1);
    while hi - lo > 1 {
        let mid = (lo + hi) >> 1;
        if cum[mid] <= s {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let f = (s - cum[lo]) / (1e-9f64).max(cum[hi] - cum[lo]);
    [coords[lo][0] + f * (coords[hi][0] - coords[lo][0]), coords[lo][1] + f * (coords[hi][1] - coords[lo][1])]
}

#[derive(Clone, Copy, Debug)]
struct QSample {
    s: f64,
    p: LatLon,
    h: f64,
}

fn samples(route: &Route, step: f64) -> Vec<QSample> {
    let coords = &route.geom.coordinates;
    let cum = cumulative(route);
    let l = *cum.last().unwrap();
    let mut out = Vec::new();
    let mut s = 0.0;
    while s <= l {
        out.push(QSample { s, p: point_at(coords, &cum, s), h: 0.0 });
        s += step;
    }
    if out.last().unwrap().s < l {
        out.push(QSample { s: l, p: *coords.last().unwrap(), h: 0.0 });
    }
    for q in &mut out {
        q.h = bearing(point_at(coords, &cum, q.s - 10.0), point_at(coords, &cum, q.s + 10.0));
    }
    out
}

const CELL_LAT: f64 = 0.0005;
const CELL_LON: f64 = 0.0007;

fn cell_of(p: LatLon) -> (i64, i64) {
    ((p[0] / CELL_LAT).floor() as i64, (p[1] / CELL_LON).floor() as i64)
}

fn near<'a>(g: &'a HashMap<(i64, i64), Vec<QSample>>, p: LatLon) -> impl Iterator<Item = &'a QSample> {
    let (i, j) = cell_of(p);
    (-1..=1).flat_map(move |di| (-1..=1).flat_map(move |dj| g.get(&(i + di, j + dj)).into_iter().flatten()))
}

#[derive(Clone, Debug, PartialEq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Defects {
    pub u_turns: Vec<f64>,
    pub loops: Vec<f64>,
}

/// `defects(route)` : demi-tours et boucles hors des 300 m d'extrémité.
pub fn defects(route: &Route) -> Defects {
    let coords = &route.geom.coordinates;
    let cum = cumulative(route);
    let l = *cum.last().unwrap();
    let mut found = Defects::default();
    let heading = |s: f64| bearing(point_at(coords, &cum, s - 15.0), point_at(coords, &cum, s + 15.0));
    for i in 1..coords.len().saturating_sub(1) {
        let s = cum[i];
        if s < 300.0 || s > l - 300.0 {
            continue;
        }
        let a = point_at(coords, &cum, s - 30.0);
        let b = point_at(coords, &cum, s + 30.0);
        if meters(a, coords[i]) < 10.0 || meters(coords[i], b) < 10.0 {
            continue;
        }
        if turn(bearing(a, coords[i]), bearing(coords[i], b)) > 150.0
            && [80.0, 150.0].iter().all(|&d| meters(point_at(coords, &cum, s - d), point_at(coords, &cum, s + d)) < 30.0)
            && found.u_turns.last().is_none_or(|&u| s - u > 100.0)
        {
            found.u_turns.push(s);
        }
    }
    let pts = samples(route, 20.0);
    let mut g: HashMap<(i64, i64), Vec<QSample>> = HashMap::new();
    for q in &pts {
        if q.s > 300.0 && q.s < l - 300.0 {
            let candidates: Vec<QSample> = near(&g, q.p).copied().collect();
            for o in candidates {
                if q.s - o.s >= 500.0 && meters(q.p, o.p) < 20.0 {
                    let h = turn(heading(q.s), heading(o.s));
                    if (h < 45.0 || h > 135.0) && found.loops.last().is_none_or(|&x| q.s - x > 300.0) {
                        found.loops.push(q.s);
                    }
                }
            }
        }
        g.entry(cell_of(q.p)).or_default().push(*q);
    }
    found
}

fn section_sum(route: &Route, from: f64, to: f64, key: fn(&crate::route::RoadSegment) -> f64) -> Option<f64> {
    let segs = &route.roads.segments;
    if segs.is_empty() || !segs.iter().all(|x| key(x).is_finite()) {
        return None;
    }
    let mut total = 0.0;
    for x in segs {
        let len = x.to - x.from;
        if len <= 0.0 || x.to <= from || x.from >= to {
            continue;
        }
        total += key(x) * (to.min(x.to) - from.max(x.from)) / len;
    }
    Some(total)
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detour {
    pub at: f64,
    pub ref_from: f64,
    pub ref_to: f64,
    pub length: f64,
    pub extra_seconds: Option<f64>,
}

/// `localDetours(route, reference)` : contournements locaux dominés.
pub fn local_detours(route: &Route, reference: &Route) -> Vec<Detour> {
    if std::ptr::eq(route, reference) {
        return Vec::new();
    }
    let step = 25.0;
    let mine = samples(route, step);
    let refs = samples(reference, 15.0);
    let mut ref_grid: HashMap<(i64, i64), Vec<QSample>> = HashMap::new();
    for q in &refs {
        ref_grid.entry(cell_of(q.p)).or_default().push(*q);
    }
    let l = *cumulative(reference).last().unwrap();
    let short_span = (2000.0f64).max(0.05 * l);
    let tolls: Vec<_> = reference.roads.segments.iter().filter(|s| s.toll).collect();
    let mut matched: Vec<Option<f64>> = mine
        .iter()
        .map(|q| {
            let mut best: Option<f64> = None;
            let mut d = f64::INFINITY;
            for o in near(&ref_grid, q.p) {
                let x = meters(q.p, o.p);
                if x < d && turn(q.h, o.h) < 45.0 {
                    d = x;
                    best = Some(o.s);
                }
            }
            if d <= 25.0 { best } else { None }
        })
        .collect();
    let mut i = 0;
    while i < matched.len() {
        if matched[i].is_none() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < matched.len() && matched[j].is_some() {
            j += 1;
        }
        if ((j - i) as f64) * step < 100.0 && i > 0 && j < matched.len() {
            for x in matched.iter_mut().take(j).skip(i) {
                *x = None;
            }
        }
        i = j;
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < mine.len() {
        if matched[i].is_some() {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < mine.len() && matched[j].is_none() {
            j += 1;
        }
        if i > 0 && j < mine.len() && ((j - i) as f64) * step >= 60.0 {
            let (sa, sb) = (matched[i - 1].unwrap(), matched[j].unwrap());
            let off_length = ((j - i + 1) as f64) * step;
            let ref_span = sb - sa;
            let paid = tolls.iter().any(|t| t.to > sa.min(sb) && t.from < sa.max(sb));
            let short = if ref_span < 0.0 { -ref_span < short_span || off_length < short_span } else { ref_span < short_span };
            if !paid && short {
                let (ca, cb) = (mine[i - 1].s, mine[j].s);
                let t1 = section_sum(route, ca, cb, |x| x.base_seconds);
                let t0 = section_sum(reference, sa, sb, |x| x.base_seconds);
                let l1 = section_sum(route, ca, cb, |x| x.base_liters);
                let l0 = section_sum(reference, sa, sb, |x| x.base_liters);
                let dominated = ref_span < 0.0
                    || matches!((t1, t0, l1, l0), (Some(t1), Some(t0), Some(l1), Some(l0)) if t1 >= t0 + (20.0f64).max(0.15 * t0) && l1 >= l0 - 0.005);
                if dominated {
                    use crate::js::round;
                    out.push(Detour {
                        at: round(mine[i].s),
                        ref_from: round(sa),
                        ref_to: round(sb),
                        length: round(off_length),
                        extra_seconds: match (t1, t0) {
                            (Some(a), Some(b)) => Some(round(a - b)),
                            _ => None,
                        },
                    });
                }
            }
        }
        i = j;
    }
    out
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityCheck {
    pub ok: bool,
    pub reasons: Vec<&'static str>,
    pub u_turns: Vec<f64>,
    pub loops: Vec<f64>,
    pub detours: Vec<Detour>,
}

/// `check(route, reference)` : `ok` faux si le candidat ne doit recevoir aucun rôle.
pub fn check(route: &Route, reference: Option<&Route>) -> QualityCheck {
    let d = defects(route);
    let detours = match reference {
        Some(r) if !std::ptr::eq(route, r) => local_detours(route, r),
        _ => Vec::new(),
    };
    let mut reasons = Vec::new();
    if !d.u_turns.is_empty() {
        reasons.push("demi-tour");
    }
    if !d.loops.is_empty() {
        reasons.push("boucle");
    }
    if !detours.is_empty() {
        reasons.push("contournement local");
    }
    QualityCheck { ok: reasons.is_empty(), reasons, u_turns: d.u_turns, loops: d.loops, detours }
}
