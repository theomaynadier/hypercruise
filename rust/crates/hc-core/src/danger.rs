//! Zones de contrôle possibles le long d'un trajet (port de `danger-zones.js`). Les radars fixes publiés
//! (data.gouv.fr, Licence Ouverte 2.0) ne servent jamais d'adresse précise : on annonce une zone large
//! autour de chacun, plus étendue sur autoroute, plus courte en ville.

use crate::geo::LatLon;
use crate::route::Route;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

const MAX_DISTANCE: f64 = 250.0;
const DIRECT_DISTANCE: f64 = 30.0;
const CELL: f64 = 0.02;

struct Entry {
    id: String,
    lat: f64,
    lon: f64,
    speed: Option<i64>,
}

pub struct Data {
    entries: Vec<Entry>,
    uncertainty: HashMap<String, f64>,
    pub version: String,
}

static DATA: LazyLock<Data> = LazyLock::new(|| Data::parse(include_str!("../data/danger-data.json")).expect("danger-data.json"));

impl Data {
    pub fn parse(json: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(json).ok()?;
        let entries = v["entries"]
            .as_array()?
            .iter()
            .filter_map(|r| {
                Some(Entry {
                    id: r[0].as_str()?.to_string(),
                    lat: r[1].as_f64()?,
                    lon: r[2].as_f64()?,
                    speed: r[4].as_i64().filter(|s| (5..=150).contains(s)),
                })
            })
            .collect();
        let uncertainty = v["coordinateUncertainty"]
            .as_object()
            .map(|m| m.iter().filter_map(|(k, x)| Some((k.clone(), x.as_f64()?))).collect())
            .unwrap_or_default();
        Some(Self { entries, uncertainty, version: v["version"].as_str().unwrap_or("").to_string() })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Zone sur le trajet (distances en m depuis le départ).
#[derive(Clone, Debug, PartialEq)]
pub struct Zone {
    pub from: f64,
    pub to: f64,
    /// Vrai si l'emplacement publié est éloigné du tracé ou peu précis.
    pub approximate: bool,
    pub speed: Option<i64>,
}

/// Zone devant (ou sous) le véhicule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notice {
    pub active: bool,
    pub meters: f64,
    pub approximate: bool,
}

/// Distance et paramètre `t` du point `p` sur le segment `a`-`b` (plan local, comme le JS).
fn projection(p: LatLon, a: LatLon, b: LatLon) -> (f64, f64) {
    let x = 111320.0 * (p[0] * std::f64::consts::PI / 180.0).cos();
    let y = 111320.0;
    let (ax, ay) = ((a[1] - p[1]) * x, (a[0] - p[0]) * y);
    let (dx, dy) = ((b[1] - a[1]) * x, (b[0] - a[0]) * y);
    let den = dx * dx + dy * dy;
    let t = (-(ax * dx + ay * dy) / if den == 0.0 { 1.0 } else { den }).clamp(0.0, 1.0);
    ((ax + t * dx).hypot(ay + t * dy), t)
}

struct Hit {
    distance: f64,
    meters: f64,
    speed: Option<i64>,
}

/// Zones du trajet avec les radars publiés.
pub fn prepare(route: &Route) -> Vec<Zone> {
    prepare_with(route, &DATA)
}

pub fn prepare_with(route: &Route, data: &Data) -> Vec<Zone> {
    let (points, cum) = (route.coordinates(), route.cumulative());
    let total = cum.last().copied().unwrap_or(0.0);
    if points.len() < 2 || points.len() != cum.len() || !total.is_finite() || total <= 0.0 {
        return Vec::new();
    }
    let mut grid: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (k, e) in data.entries.iter().enumerate() {
        grid.entry(((e.lat / CELL).floor() as i64, (e.lon / CELL).floor() as i64)).or_default().push(k);
    }
    let mut order: Vec<&str> = Vec::new();
    let mut hits: HashMap<&str, Vec<Hit>> = HashMap::new();
    for i in 1..points.len() {
        let (a, b) = (points[i - 1], points[i]);
        if !(a[0].is_finite() && a[1].is_finite() && b[0].is_finite() && b[1].is_finite() && cum[i] > cum[i - 1]) {
            continue;
        }
        let lat_margin = MAX_DISTANCE / 111320.0;
        let lon_margin = lat_margin / (a[0].abs().max(b[0].abs()) * std::f64::consts::PI / 180.0).cos().max(0.1);
        let (south, north) = (a[0].min(b[0]) - lat_margin, a[0].max(b[0]) + lat_margin);
        let (west, east) = (a[1].min(b[1]) - lon_margin, a[1].max(b[1]) + lon_margin);
        let (s, n) = ((south / CELL).floor() as i64, (north / CELL).floor() as i64);
        let (w, e) = ((west / CELL).floor() as i64, (east / CELL).floor() as i64);
        let candidates: Vec<usize> = if (n - s + 1) * (e - w + 1) > 200 {
            (0..data.entries.len())
                .filter(|&k| {
                    let r = &data.entries[k];
                    r.lat >= south && r.lat <= north && r.lon >= west && r.lon <= east
                })
                .collect()
        } else {
            let mut v = Vec::new();
            for lat in s..=n {
                for lon in w..=e {
                    v.extend(grid.get(&(lat, lon)).map(Vec::as_slice).unwrap_or(&[]));
                }
            }
            v
        };
        for k in candidates {
            let row = &data.entries[k];
            let (meters, t) = projection([row.lat, row.lon], a, b);
            if meters > MAX_DISTANCE {
                continue;
            }
            let distance = cum[i - 1] + t * (cum[i] - cum[i - 1]);
            if !hits.contains_key(row.id.as_str()) {
                order.push(&row.id);
            }
            let list = hits.entry(&row.id).or_default();
            match list.iter_mut().find(|h| (h.distance - distance).abs() <= MAX_DISTANCE * 2.0 + 100.0) {
                None => list.push(Hit { distance, meters, speed: row.speed }),
                Some(near) if meters < near.meters => {
                    near.distance = distance;
                    near.meters = meters;
                }
                Some(_) => {}
            }
        }
    }
    let mut zones: Vec<Zone> = Vec::new();
    for id in order {
        for h in &hits[id] {
            let road = route.roads.segments.iter().find(|s| h.distance >= s.from && h.distance < s.to);
            let motorway = road.is_some_and(|s| s.road_class == "motorway");
            let urban = road.is_some_and(|s| s.urban);
            let (span, quantum) = if motorway {
                (4000.0, 1000.0)
            } else if urban {
                (500.0, 250.0)
            } else {
                (2000.0, 500.0)
            };
            let uncertainty = data.uncertainty.get(id).copied().unwrap_or(0.0);
            zones.push(Zone {
                from: (((h.distance - span / 2.0) / quantum).floor() * quantum).max(0.0),
                to: (((h.distance + span / 2.0) / quantum).ceil() * quantum).min(total),
                approximate: h.meters > DIRECT_DISTANCE || uncertainty > DIRECT_DISTANCE,
                speed: h.speed,
            });
        }
    }
    zones.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut merged: Vec<Zone> = Vec::new();
    for z in zones {
        match merged.last_mut() {
            Some(prev) if z.from <= prev.to + 50.0 => {
                prev.to = prev.to.max(z.to);
                prev.approximate |= z.approximate;
                if prev.speed != z.speed {
                    prev.speed = None;
                }
            }
            _ => merged.push(z),
        }
    }
    merged
}

/// Zone à signaler pour un point GPS fiable calé sur le trajet : à moins de 500 m devant, ou en cours.
/// `accuracy` (m), `age_ms` = âge du point, `progress`/`off_route` (m) = position calée.
pub fn current(zones: &[Zone], accuracy: f64, age_ms: f64, progress: f64, off_route: f64) -> Option<Notice> {
    if !accuracy.is_finite() || accuracy > 25.0 || !(-2000.0..=6000.0).contains(&age_ms) || !progress.is_finite() || !off_route.is_finite()
    {
        return None;
    }
    if off_route > 10.0_f64.max(25.0_f64.min(accuracy * 1.5)) {
        return None;
    }
    for z in zones {
        if progress > z.to {
            continue;
        }
        if progress < z.from - 500.0 {
            return None;
        }
        let active = progress >= z.from;
        return Some(Notice {
            active,
            meters: ((if active { z.to } else { z.from }) - progress).round().max(0.0),
            approximate: z.approximate,
        });
    }
    None
}

/// « Dans 500 m » / « 1,2 km restants » (`label`).
pub fn label(n: &Notice) -> String {
    let d = if n.meters >= 1000.0 {
        {
            let km = (n.meters / 100.0).ceil() / 10.0;
            format!("{} km", if km.fract() == 0.0 { format!("{km:.0}") } else { format!("{km:.1}").replace('.', ",") })
        }
    } else {
        format!("{} m", ((n.meters / 50.0).ceil() * 50.0).max(0.0))
    };
    if n.active { format!("{d} restants") } else { format!("Dans {d}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_is_embedded() {
        assert!(DATA.len() > 3000);
        assert!(!DATA.version.is_empty());
    }

    #[test]
    fn labels() {
        assert_eq!(label(&Notice { active: false, meters: 2000.0, approximate: false }), "Dans 2 km");
        assert_eq!(label(&Notice { active: false, meters: 480.0, approximate: false }), "Dans 500 m");
        assert_eq!(label(&Notice { active: true, meters: 1150.0, approximate: true }), "1,2 km restants");
    }

    #[test]
    fn notice_rules() {
        let z = [Zone { from: 1000.0, to: 3000.0, approximate: false, speed: Some(80) }];
        assert_eq!(current(&z, 5.0, 0.0, 400.0, 3.0), None);
        let n = current(&z, 5.0, 0.0, 700.0, 3.0).unwrap();
        assert!(!n.active && n.meters == 300.0);
        assert!(current(&z, 5.0, 0.0, 1500.0, 3.0).unwrap().active);
        assert_eq!(current(&z, 5.0, 0.0, 3500.0, 3.0), None);
        assert_eq!(current(&z, 40.0, 0.0, 1500.0, 3.0), None);
        assert_eq!(current(&z, 5.0, 9000.0, 1500.0, 3.0), None);
    }
}
