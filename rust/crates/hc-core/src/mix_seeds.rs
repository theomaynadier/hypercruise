//! Graines de « mélange » péage/gratuit (`mix-seeds.js`) : zones interdites au milieu des sections
//! payantes les plus chères, pour faire sortir la recherche avant la barrière.

use crate::geo::project;
use crate::route::Route;
use crate::tolls::data::DATA;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct MixSeed {
    pub label: String,
    pub nogo: String,
    pub progress: f64,
    pub span: f64,
    pub cents: f64,
    pub from: String,
    pub to: String,
}

/// `seeds(route, max)`.
pub fn seeds(route: &Route, max: usize) -> Vec<MixSeed> {
    if route.geom.coordinates.is_empty() || route.km < 35.0 {
        return Vec::new();
    }
    let pts = &route.geom.coordinates;
    let cum = &route.geom.cumulative;
    // (clé, libellé, mètres, progression) dans l'ordre d'insertion d'une Map JS.
    let mut stations: Vec<(String, String, f64, f64)> = Vec::new();
    for s in &DATA.stations {
        if s.kind != "closed" {
            continue;
        }
        let mut nearest: Option<(f64, f64)> = None;
        for i in 1..pts.len() {
            let (a, b) = (pts[i - 1], pts[i]);
            if s.lat < a[0].min(b[0]) - 0.025
                || s.lat > a[0].max(b[0]) + 0.025
                || s.lon < a[1].min(b[1]) - 0.035
                || s.lon > a[1].max(b[1]) + 0.035
            {
                continue;
            }
            let q = project([s.lat, s.lon], a, b);
            if q.meters > 2500.0 || nearest.is_some_and(|n| n.0 <= q.meters) {
                continue;
            }
            nearest = Some((q.meters, cum[i - 1] + q.t * (cum[i] - cum[i - 1])));
        }
        if let Some((m, prog)) = nearest {
            match stations.iter_mut().find(|x| x.0 == s.key) {
                Some(x) => {
                    if m < x.2 {
                        *x = (s.key.clone(), s.label.clone(), m, prog);
                    }
                }
                None => stations.push((s.key.clone(), s.label.clone(), m, prog)),
            }
        }
    }
    stations.sort_by(|a, b| a.3.partial_cmp(&b.3).unwrap());
    let total = *cum.last().unwrap();
    let mut list = Vec::new();
    for w in stations.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let span = b.3 - a.3;
        let mut ks = [a.0.clone(), b.0.clone()];
        ks.sort_by(|x, y| crate::js::utf16_cmp(x, y));
        let price = DATA.prices_cents.get(&ks.join("~")).copied().unwrap_or(f64::NAN);
        if !(2000.0..=60000.0).contains(&span) || !price.is_finite() || price <= 0.0 {
            continue;
        }
        let progress = (a.3 + b.3) / 2.0;
        if progress < 4000.0 || progress > total - 4000.0 {
            continue;
        }
        let seg = route.roads.segments.iter().find(|s| progress >= s.from && progress <= s.to);
        if !seg.is_some_and(|s| s.road_class == "motorway" && s.toll) {
            continue;
        }
        let p = route.geom.point_at(progress);
        use crate::js::number_to_string as n;
        list.push(MixSeed {
            label: format!("{} / {}", a.1, b.1),
            nogo: format!("{},{},150", n(p[1]), n(p[0])),
            progress,
            span,
            cents: price,
            from: a.0.clone(),
            to: b.0.clone(),
        });
    }
    list.sort_by(|a, b| b.cents.partial_cmp(&a.cents).unwrap().then(a.span.partial_cmp(&b.span).unwrap()));
    let mut chosen: Vec<MixSeed> = Vec::new();
    for s in list {
        if chosen.iter().all(|q| (q.progress - s.progress).abs() > 5000.0) {
            chosen.push(s);
            if chosen.len() == max {
                break;
            }
        }
    }
    chosen
}
