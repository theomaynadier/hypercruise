//! Péages (`toll-cost.js`) : gares physiques rapprochées du tracé réellement roulé, puis
//! tarification par les règles de `toll-rules.js`. Un péage inconnu reste inconnu (jamais 0).

pub mod data;
pub mod rules;

use crate::route::Route;
use data::{DATA, Station, TollData};
use rules::{Billing, Charge, EvalOptions};

/// Gare rapprochée du tracé (`{...station, distance, meters}` en JS).
#[derive(Clone, Debug, PartialEq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlazaEvent {
    #[serde(flatten)]
    pub st: Station,
    pub distance: f64,
    pub meters: f64,
    pub position_match: Option<&'static str>,
    #[serde(rename = "virtual")]
    pub is_virtual: bool,
    pub transition: Option<String>,
    pub sequence: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TollQuote {
    pub status: &'static str,
    pub complete: bool,
    pub euros: Option<f64>,
    pub cents: Option<f64>,
    pub reason: Option<String>,
    pub version: String,
    pub vehicle_class: i32,
    pub source: String,
    pub events: Option<Vec<PlazaEvent>>,
    pub charges: Option<Vec<Charge>>,
    pub location_source: Option<String>,
    pub checked_at: Option<String>,
    pub time_dependent: bool,
    pub estimate: bool,
}

#[derive(Clone, Debug, Default)]
pub struct QuoteOptions {
    pub as_of: Option<String>,
    pub vehicle_class: i32,
    pub departure_time: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Proj {
    pub meters: f64,
    pub t: f64,
}

/// `projection(p, a, b)` : plan local en mètres.
pub fn projection(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> Proj {
    let x = 111_320.0 * crate::geo::m::cos(p[0] * std::f64::consts::PI / 180.0);
    let y = 111_320.0;
    let ax = (a[1] - p[1]) * x;
    let ay = (a[0] - p[0]) * y;
    let bx = (b[1] - p[1]) * x;
    let by = (b[0] - p[0]) * y;
    let dx = bx - ax;
    let dy = by - ay;
    let den = dx * dx + dy * dy;
    let den = if den == 0.0 || den.is_nan() { 1.0 } else { den };
    let t = (0.0f64).max((1.0f64).min(-(ax * dx + ay * dy) / den));
    Proj { meters: libm::hypot(ax + t * dx, ay + t * dy), t }
}

fn heading(a: [f64; 2], b: [f64; 2]) -> f64 {
    let pi = std::f64::consts::PI;
    (crate::geo::m::atan2((b[1] - a[1]) * crate::geo::m::cos(a[0] * pi / 180.0), b[0] - a[0]) * 180.0 / pi + 360.0) % 360.0
}

fn motorway_or_trunk(c: &str) -> bool {
    c.starts_with("motorway") || c.starts_with("trunk")
}

fn unknown(reason: &str, vehicle_class: i32, d: &TollData) -> TollQuote {
    TollQuote {
        status: "unknown",
        complete: false,
        euros: None,
        reason: Some(reason.to_string()),
        version: d.version.clone(),
        vehicle_class,
        source: d.price_source.clone(),
        ..TollQuote::default()
    }
}

fn today() -> String {
    crate::clock::iso_date(crate::clock::now_ms())
}

/// `computeQuote(route, options)`.
pub fn compute_quote(route: &Route, opts: &QuoteOptions) -> TollQuote {
    let d: &TollData = &DATA;
    let vc = opts.vehicle_class;
    let as_of = opts.as_of.clone().unwrap_or_else(today);
    if vc != 1 {
        return unknown("Classe de véhicule non couverte", vc, d);
    }
    if as_of < d.valid_from || as_of >= d.valid_until {
        return unknown("Tarifs à actualiser", vc, d);
    }
    let points = &route.geom.coordinates;
    let cum = &route.geom.cumulative;
    let segs = &route.roads.segments;
    if points.len() < 2 || route.roads.status != "ready" {
        return unknown("Tracé routier incomplet", vc, d);
    }
    let mut bx = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
    for p in points {
        bx[0] = bx[0].min(p[0]);
        bx[1] = bx[1].max(p[0]);
        bx[2] = bx[2].min(p[1]);
        bx[3] = bx[3].max(p[1]);
    }
    let tev = &route.toll_events;
    let mut hits: Vec<PlazaEvent> = Vec::new();
    for s in &d.stations {
        if s.lat < bx[0] - 0.0005 || s.lat > bx[1] + 0.0005 || s.lon < bx[2] - 0.0007 || s.lon > bx[3] + 0.0007 {
            continue;
        }
        let mut best: Option<PlazaEvent> = None;
        for i in 1..points.len() {
            let (a, b) = (points[i - 1], points[i]);
            if s.lat < a[0].min(b[0]) - 0.0005
                || s.lat > a[0].max(b[0]) + 0.0005
                || s.lon < a[1].min(b[1]) - 0.0007
                || s.lon > a[1].max(b[1]) + 0.0007
            {
                continue;
            }
            if let Some(h) = s.heading.filter(|h| h.is_finite())
                && (((heading(a, b) - h + 540.0) % 360.0) - 180.0).abs() > 80.0
            {
                continue;
            }
            let q = projection([s.lat, s.lon], a, b);
            if q.meters > 40.0 || best.as_ref().is_some_and(|b| q.meters >= b.meters) {
                continue;
            }
            let distance = cum[i - 1] + (cum[i] - cum[i - 1]) * q.t;
            let seg = segs.iter().find(|x| distance >= x.from - 8.0 && distance <= x.to + 8.0);
            let near_event = |r: f64| tev.iter().any(|e| (e.distance - distance).abs() < r);
            let detect = ((tev.is_empty() || s.detect_without_node) && q.meters <= 15.0)
                || (s.osm_node.is_some_and(|n| n != 0.0)
                    && q.meters <= 3.0
                    && seg.is_some_and(|g| g.toll && motorway_or_trunk(&g.road_class)));
            if !detect && !near_event(if s.barrier { 800.0 } else { 400.0 }) {
                continue;
            }
            match seg {
                None => continue,
                Some(g) if !g.toll && !motorway_or_trunk(&g.road_class) && !near_event(60.0) => continue,
                _ => {}
            }
            best = Some(PlazaEvent { st: s.clone(), distance, meters: q.meters, ..PlazaEvent::default() });
        }
        if let Some(mut b) = best {
            let r = if s.barrier { 800.0 } else { 400.0 };
            let mut near: Vec<_> = tev.iter().filter(|e| (e.distance - b.distance).abs() < r).collect();
            near.sort_by(|x, y| (x.distance - b.distance).abs().partial_cmp(&(y.distance - b.distance).abs()).unwrap());
            if let Some(n) = near.first() {
                b.distance = n.distance;
                b.meters = projection(n.point, [s.lat, s.lon], [s.lat, s.lon]).meters;
            }
            hits.push(b);
        }
    }
    for e in tev {
        if hits.iter().any(|h| (h.distance - e.distance).abs() < 110.0) {
            continue;
        }
        let mut grouped: Vec<(String, PlazaEvent)> = Vec::new();
        for st in &d.stations {
            let dd = projection(e.point, [st.lat, st.lon], [st.lat, st.lon]).meters;
            if dd > 550.0 {
                continue;
            }
            if let Some(h) = st.heading.filter(|h| h.is_finite()) {
                let mut i = 1;
                while i < cum.len() - 1 && cum[i] < e.distance {
                    i += 1;
                }
                if (((heading(points[i - 1], points[i]) - h + 540.0) % 360.0) - 180.0).abs() > 80.0 {
                    continue;
                }
            }
            let ev = PlazaEvent {
                st: st.clone(),
                meters: dd,
                distance: e.distance,
                position_match: Some("nearby-published-plaza"),
                ..PlazaEvent::default()
            };
            match grouped.iter_mut().find(|(k, _)| *k == st.key) {
                Some((_, old)) => {
                    if dd < old.meters {
                        *old = ev;
                    }
                }
                None => grouped.push((st.key.clone(), ev)),
            }
        }
        let mut near: Vec<PlazaEvent> = grouped.into_iter().map(|(_, v)| v).collect();
        near.sort_by(|a, b| a.meters.partial_cmp(&b.meters).unwrap());
        if let Some(n0) = near.first()
            && near.get(1).is_none_or(|n1| n1.meters > n0.meters + 150.0)
        {
            hits.push(n0.clone());
        }
    }
    if !tev.is_empty() {
        let mut resolved = Vec::new();
        for e in tev {
            let mut logical: Vec<(String, PlazaEvent)> = Vec::new();
            for h in hits.iter().filter(|h| (h.distance - e.distance).abs() < 110.0) {
                match logical.iter_mut().find(|(k, _)| *k == h.st.key) {
                    Some((_, old)) => {
                        if h.meters < old.meters {
                            *old = h.clone();
                        }
                    }
                    None => logical.push((h.st.key.clone(), h.clone())),
                }
            }
            let mut choices: Vec<PlazaEvent> = logical.into_iter().map(|(_, v)| v).collect();
            choices.sort_by(|a, b| a.meters.partial_cmp(&b.meters).unwrap());
            if choices.len() > 1 && choices[1].meters - choices[0].meters < 8.0 {
                return TollQuote { events: Some(choices), ..unknown("Gare de péage ambiguë entre chaussée et bretelle", vc, d) };
            }
            if let Some(c) = choices.into_iter().next() {
                resolved.push(c);
            }
        }
        let projected: Vec<PlazaEvent> =
            hits.iter().filter(|h| !tev.iter().any(|e| (h.distance - e.distance).abs() < 110.0)).cloned().collect();
        hits = resolved;
        hits.extend(projected);
    }
    hits.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap());
    let mut events: Vec<PlazaEvent> = Vec::new();
    for h in hits {
        if let Some(prev) = events.last_mut()
            && prev.st.key == h.st.key
            && h.distance - prev.distance < h.st.dedupe_meters.filter(|v| *v != 0.0).unwrap_or(250.0)
        {
            if h.meters < prev.meters {
                *prev = h;
            }
        } else {
            events.push(h);
        }
    }
    for e in tev {
        if !events.iter().any(|h| (h.distance - e.distance).abs() < 110.0) {
            return TollQuote { events: Some(events), ..unknown("Gare de péage non identifiée", vc, d) };
        }
    }
    for t in &d.tariff_transitions {
        let mut passages: Vec<Option<(f64, f64, bool)>> = Vec::new();
        for point in &t.witnesses {
            let mut near: Vec<(f64, f64, bool)> = Vec::new();
            for i in 1..points.len() {
                let (a, b) = (points[i - 1], points[i]);
                if (a[0] - point[0]).abs() > 0.03 && (b[0] - point[0]).abs() > 0.03 {
                    continue;
                }
                let q = projection(*point, a, b);
                if q.meters > t.radius {
                    continue;
                }
                let dd = cum[i - 1] + (cum[i] - cum[i - 1]) * q.t;
                let dy = (b[0] - a[0]) * 111_320.0;
                let dx = (b[1] - a[1]) * 111_320.0 * crate::geo::m::cos(point[0] * std::f64::consts::PI / 180.0);
                if dy.abs() < dx.abs() * 1.5
                    || !segs.iter().any(|s| s.road_class == "motorway" && s.toll && dd >= s.from - 35.0 && dd <= s.to + 35.0)
                {
                    continue;
                }
                near.push((dd, q.meters, dy > 0.0));
            }
            near.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            let mut groups: Vec<Vec<(f64, f64, bool)>> = Vec::new();
            for n in near {
                if groups.last().is_none_or(|g| n.0 - g.last().unwrap().0 > 250.0) {
                    groups.push(Vec::new());
                }
                groups.last_mut().unwrap().push(n);
            }
            if groups.len() > 1 {
                return TollQuote { events: Some(events), ..unknown("Interconnexion tarifaire traversée plusieurs fois", vc, d) };
            }
            passages.push(groups.first().map(|g| g.iter().copied().reduce(|a, b| if a.1 < b.1 { a } else { b }).unwrap()));
        }
        if passages.iter().any(Option::is_none) {
            continue;
        }
        let (a, b) = (passages[0].unwrap(), passages[1].unwrap());
        let span = (b.0 - a.0).abs();
        if a.2 != b.2 || !(700.0..=2200.0).contains(&span) || (b.0 > a.0) != a.2 {
            continue;
        }
        let distance = (a.0 + b.0) / 2.0;
        let mut keys = t.north_keys.clone();
        let mut labels = t.labels.clone();
        if !a.2 {
            keys.reverse();
            labels.reverse();
        }
        for i in 0..2 {
            events.push(PlazaEvent {
                st: Station { key: keys[i].clone(), label: labels[i].clone(), kind: "closed".into(), ..Station::default() },
                distance,
                meters: 0.0,
                is_virtual: true,
                transition: Some(t.id.clone()),
                sequence: Some(i as i32),
                position_match: None,
            });
        }
    }
    events.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap().then_with(|| a.sequence.unwrap_or(0).cmp(&b.sequence.unwrap_or(0))));
    let billing: Billing =
        rules::evaluate(&events, route, &EvalOptions { departure_time: opts.departure_time, as_of: opts.as_of.clone() }, d);
    let Billing { error, charges, covered } = billing;
    if let Some(e) = error {
        return TollQuote { events: Some(events), charges: Some(charges), ..unknown(&e, vc, d) };
    }
    let open_scope = |c: &Charge, a: f64, b: f64| -> bool {
        let facility = match c.key.as_deref() {
            Some("TUNNEL|MAURICE-LEMAIRE") => Some([48.23, 48.31, 7.08, 7.22, 11000.0]),
            Some("TUNNEL|MONTBLANC") => Some([45.78, 45.92, 6.84, 7.03, 16000.0]),
            Some("TUNNEL|FREJUS") => Some([45.06, 45.21, 6.65, 6.76, 16000.0]),
            Some("TUNNEL|PUYMORENS") => Some([42.53, 42.62, 1.79, 1.84, 8000.0]),
            _ => None,
        };
        let point_at = |dd: f64| {
            let mut i = 1;
            while i < cum.len() - 1 && cum[i] < dd {
                i += 1;
            }
            let span = cum[i] - cum[i - 1];
            let t = (0.0f64).max((1.0f64).min((dd - cum[i - 1]) / if span == 0.0 { 1.0 } else { span }));
            (points[i - 1][0] + t * (points[i][0] - points[i - 1][0]), points[i - 1][1] + t * (points[i][1] - points[i - 1][1]))
        };
        let (bbox, span) = match facility {
            Some([s, n, w, e, sp]) => ([s, n, w, e], sp),
            None => {
                if c.key.as_deref() != Some("A68|TOULOUSE EST") {
                    return false;
                }
                ([43.62, 43.72, 1.47, 1.68], 25000.0)
            }
        };
        if a < c.from - span || b > c.from + span {
            return false;
        }
        for dd in [a, (a + b) / 2.0, b] {
            let (lat, lon) = point_at(dd);
            if lat < bbox[0] || lat > bbox[1] || lon < bbox[2] || lon > bbox[3] {
                return false;
            }
        }
        true
    };
    let mut runs: Vec<[f64; 2]> = Vec::new();
    for s in segs.iter().filter(|s| s.toll) {
        match runs.last_mut() {
            Some(prev) if s.from - prev[1] < 250.0 => prev[1] = s.to,
            _ => runs.push([s.from, s.to]),
        }
    }
    for [a, b] in runs {
        if covered.iter().any(|q| a >= q[0] - 150.0 && b <= q[1] + 150.0) {
            continue;
        }
        let opens = charges.iter().any(|c| c.kind == "open" && c.from >= a - 250.0 && c.from <= b + 250.0);
        let closed = charges.iter().any(|c| c.kind == "closed" && c.from <= b && c.to >= a);
        if !opens && !closed && !charges.iter().any(|c| c.kind == "open" && open_scope(c, a, b)) {
            return TollQuote { events: Some(events), charges: Some(charges), ..unknown("Portion payante sans tarif identifiable", vc, d) };
        }
    }
    let cents: f64 = charges.iter().map(|c| c.cents).sum();
    TollQuote {
        status: if cents != 0.0 { "priced" } else { "no-mapped-toll" },
        complete: true,
        euros: Some(cents / 100.0),
        cents: Some(cents),
        time_dependent: charges.iter().any(|c| c.time_dependent),
        charges: Some(charges),
        events: Some(events),
        source: d.price_source.clone(),
        location_source: Some(d.location_source.clone()),
        checked_at: Some(d.checked_at.clone()),
        version: d.version.clone(),
        vehicle_class: vc,
        estimate: true,
        reason: None,
    }
}

/// `quote(route, options)`. Le cache JS (`route._tollCache`) n'a pas d'effet sur le résultat.
pub fn quote(route: &Route, opts: &QuoteOptions) -> TollQuote {
    compute_quote(route, opts)
}
