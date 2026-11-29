//! Préférence « forcer les gros axes » (`main-axes.js`).

use crate::profile::Profile;
use crate::route::Route;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AxesMetrics {
    pub weighted_km: f64,
    pub minor_km: f64,
    pub access_meters: f64,
}

/// `metrics(route)` : kilomètres pondérés de petites voies hors accès aux extrémités.
pub fn metrics(route: &Route) -> AxesMetrics {
    let last = route.geom.cumulative.last().copied().unwrap_or(0.0);
    let total = if last != 0.0 && !last.is_nan() { last } else { route.km * 1000.0 };
    let access = (900.0f64).min(total * 0.15);
    let (mut burden, mut minor_km) = (0.0, 0.0);
    for s in &route.roads.segments {
        let km = (0.0f64).max(s.to.min(total - access) - s.from.max(access)) / 1000.0;
        if km == 0.0 || km.is_nan() {
            continue;
        }
        let c = s.road_class.as_str();
        let service = c == "service" || c == "service_other";
        let local = matches!(c, "residential" | "living_street") || service;
        let unknown = c == "unclassified";
        let through = s.through || s.limit >= 50.0;
        let weight = if s.rough {
            8.0
        } else if s.narrow {
            6.0
        } else if service {
            8.0
        } else if local {
            4.0
        } else if unknown {
            if through { 1.0 } else { 3.0 }
        } else {
            0.0
        };
        burden += km * weight;
        if weight != 0.0 {
            minor_km += km;
        }
    }
    AxesMetrics { weighted_km: burden, minor_km, access_meters: access }
}

/// `filter(items, p, routeOf)` : garde les candidats proches du moins chargé en petites voies.
pub fn filter<T>(items: Vec<T>, p: &Profile, route_of: impl Fn(&T) -> &Route) -> Vec<T> {
    if !p.force_main_axes || items.len() < 2 {
        return items;
    }
    let scores: Vec<f64> = items.iter().map(|i| metrics(route_of(i)).weighted_km).collect();
    let best = scores.iter().copied().fold(f64::INFINITY, f64::min);
    let tolerance = (0.5f64).max(best * 0.1);
    items.into_iter().zip(scores).filter(|(_, s)| *s <= best + tolerance + 1e-9).map(|(i, _)| i).collect()
}
