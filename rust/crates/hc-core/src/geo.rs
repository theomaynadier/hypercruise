//! Géométrie des trajets (partie utilisée de `core.js` : `distance`, `cumulative`, `project`,
//! `indexAt`, `pointAt`, `sampleRoute`, `nearRoute`, `overlap`, `distinctCorridor`).
//!
//! Les points sont `[lat, lon]` en degrés, comme dans le JS.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

pub type LatLon = [f64; 2];

/// Fonctions transcendantes de V8 : `Math.sin`/`Math.cos` viennent de la glibc (V8 ≥ 11,
/// `--use-libm-trig-functions`), `Math.atan2` de fdlibm (crate `libm`, issue de musl/fdlibm).
/// Sous Linux, `f64::sin`/`f64::cos` appellent la glibc : mêmes bits que Node.
pub mod m {
    pub use libm::{atan2, cos, sin};
}

/// `distance` : haversine, rayon 6 371 km.
pub fn distance(a: LatLon, b: LatLon) -> f64 {
    let r = std::f64::consts::PI / 180.0;
    let dy = (b[0] - a[0]) * r;
    let dx = (b[1] - a[1]) * r;
    let s1 = m::sin(dy / 2.0);
    let s2 = m::sin(dx / 2.0);
    let h = s1 * s1 + m::cos(a[0] * r) * m::cos(b[0] * r) * (s2 * s2);
    6_371_000.0 * 2.0 * m::atan2(h.sqrt(), (0.0f64).max(1.0 - h).sqrt())
}

pub fn cumulative(points: &[LatLon]) -> Vec<f64> {
    let mut c = Vec::with_capacity(points.len());
    c.push(0.0);
    for i in 1..points.len() {
        c.push(c[i - 1] + distance(points[i - 1], points[i]));
    }
    c
}

fn clamp(n: f64, a: f64, b: f64) -> f64 {
    a.max(b.min(n))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projection {
    pub t: f64,
    pub pos: LatLon,
    pub meters: f64,
}

/// `project` : projection d'un point sur un segment (plan local).
pub fn project(point: LatLon, a: LatLon, b: LatLon) -> Projection {
    let scale = m::cos(point[0] * std::f64::consts::PI / 180.0);
    let x = (point[1] - a[1]) * scale;
    let y = point[0] - a[0];
    let dx = (b[1] - a[1]) * scale;
    let dy = b[0] - a[0];
    let den = dx * dx + dy * dy;
    let den = if den == 0.0 || den.is_nan() { 1.0 } else { den };
    let t = clamp((x * dx + y * dy) / den, 0.0, 1.0);
    let pos = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
    Projection { t, pos, meters: distance(point, pos) }
}

/// `indexAt` : dernier index `i` tel que `c[i] <= d`, borné à `len - 2`.
pub fn index_at(c: &[f64], d: f64) -> usize {
    let (mut lo, mut hi) = (0usize, c.len() - 1);
    while lo < hi {
        let mid = (lo + hi + 1) >> 1;
        if c[mid] <= d {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    lo.min(c.len().saturating_sub(2))
}

/// Géométrie d'un trajet, avec la grille de proximité calculée à la demande (`r._grid`).
#[derive(Debug, Default)]
pub struct Geometry {
    pub coordinates: Vec<LatLon>,
    pub cumulative: Vec<f64>,
    grid: OnceLock<Result<Grid, String>>,
}

impl serde::Serialize for Geometry {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut st = s.serialize_struct("Geometry", 2)?;
        st.serialize_field("coordinates", &self.coordinates)?;
        st.serialize_field("cumulative", &self.cumulative)?;
        st.end()
    }
}

impl Clone for Geometry {
    fn clone(&self) -> Self {
        Self { coordinates: self.coordinates.clone(), cumulative: self.cumulative.clone(), grid: OnceLock::new() }
    }
}

impl PartialEq for Geometry {
    fn eq(&self, o: &Self) -> bool {
        self.coordinates == o.coordinates && self.cumulative == o.cumulative
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub distance: f64,
    pub lat: f64,
    pub lon: f64,
}

const GRID: f64 = 0.005;

/// Cases de 0,005° → index des segments qui les traversent.
type Grid = HashMap<(i64, i64), Vec<usize>>;

impl Geometry {
    pub fn new(coordinates: Vec<LatLon>) -> Self {
        let cumulative = cumulative(&coordinates);
        Self { coordinates, cumulative, grid: OnceLock::new() }
    }

    pub fn with_cumulative(coordinates: Vec<LatLon>, cumulative: Vec<f64>) -> Self {
        Self { coordinates, cumulative, grid: OnceLock::new() }
    }

    pub fn length(&self) -> f64 {
        *self.cumulative.last().unwrap_or(&0.0)
    }

    /// `pointAt`.
    pub fn point_at(&self, d: f64) -> LatLon {
        let c = &self.cumulative;
        let i = index_at(c, clamp(d, 0.0, self.length()));
        let span = c[i + 1] - c[i];
        let span = if span == 0.0 || span.is_nan() { 1.0 } else { span };
        let t = clamp((d - c[i]) / span, 0.0, 1.0);
        let (a, b) = (self.coordinates[i], self.coordinates[i + 1]);
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }

    /// `sampleRoute(r, max, spacing)`.
    pub fn samples(&self, max: usize, spacing: f64) -> Vec<Sample> {
        let total = self.length();
        let n = ((max - 1) as f64).min((1.0f64).max((total / spacing).ceil())) as usize;
        (0..=n)
            .map(|i| {
                let d = total * i as f64 / n as f64;
                let p = self.point_at(d);
                Sample { distance: d, lat: p[0], lon: p[1] }
            })
            .collect()
    }

    fn grid(&self) -> Result<&Grid, String> {
        self.grid
            .get_or_init(|| {
                let mut grid: Grid = HashMap::new();
                for i in 0..self.coordinates.len().saturating_sub(1) {
                    let (a, b) = (self.coordinates[i], self.coordinates[i + 1]);
                    let ys = [(a[0].min(b[0]) / GRID).floor() as i64, (a[0].max(b[0]) / GRID).floor() as i64];
                    let xs = [(a[1].min(b[1]) / GRID).floor() as i64, (a[1].max(b[1]) / GRID).floor() as i64];
                    if (ys[1] - ys[0] + 1) * (xs[1] - xs[0] + 1) > 20000 {
                        return Err("Géométrie trop discontinue".into());
                    }
                    for y in ys[0]..=ys[1] {
                        for x in xs[0]..=xs[1] {
                            grid.entry((y, x)).or_default().push(i);
                        }
                    }
                }
                Ok(grid)
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// `nearRoute` : un segment du trajet passe-t-il à moins de `radius` m du point ?
    pub fn near(&self, point: LatLon, radius: f64) -> Result<bool, String> {
        let grid = self.grid()?;
        let dy = radius / 110_000.0;
        let dx = dy / (0.1f64).max(m::cos(point[0] * std::f64::consts::PI / 180.0));
        let mut seen = HashSet::new();
        for y in ((point[0] - dy) / GRID).floor() as i64..=((point[0] + dy) / GRID).floor() as i64 {
            for x in ((point[1] - dx) / GRID).floor() as i64..=((point[1] + dx) / GRID).floor() as i64 {
                if let Some(list) = grid.get(&(y, x)) {
                    for &i in list {
                        if !seen.insert(i) {
                            continue;
                        }
                        if project(point, self.coordinates[i], self.coordinates[i + 1]).meters <= radius {
                            return Ok(true);
                        }
                    }
                }
            }
        }
        Ok(false)
    }
}

/// `overlap(a, b, radius)` : part des échantillons de `a` à moins de `radius` m de `b`.
pub fn overlap(a: &Geometry, b: &Geometry, radius: f64) -> Result<f64, String> {
    let pts = a.samples(700, 350.0);
    let mut hits = 0;
    for p in &pts {
        if b.near([p.lat, p.lon], radius)? {
            hits += 1;
        }
    }
    Ok(hits as f64 / pts.len() as f64)
}

/// `distinctCorridor(a, b)` (`km` : longueur annoncée de chaque trajet).
pub fn distinct_corridor(a: &Geometry, a_km: f64, b: &Geometry, b_km: f64) -> Result<bool, String> {
    let shared = overlap(a, b, 100.0)?.min(overlap(b, a, 100.0)?);
    let m = a_km.min(b_km);
    let divergence = m * (1.0 - shared);
    Ok(shared < 0.9 && divergence > (0.4f64).max((6.0f64).min(0.04 * m)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_et_echantillons() {
        let pau = [43.318236, -0.356401];
        let nay = [43.1798, -0.2522];
        let d = distance(pau, nay);
        assert_eq!(d, 17_555.088_268_002_542, "même valeur que core.js sous Node");
        let g = Geometry::new(vec![pau, nay]);
        let s = g.samples(1600, 80.0);
        assert_eq!(s.len(), (d / 80.0).ceil() as usize + 1);
        assert!(g.near([43.25, -0.30], 2000.0).unwrap());
    }
}
