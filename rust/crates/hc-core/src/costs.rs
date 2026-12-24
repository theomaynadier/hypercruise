//! Coûts d'un trajet (`core.js` : `rules`, `allowed`, `consumption`, `costBreakdown`,
//! `comparisonRoutes` ; `toll-cost.js` : `total`). Seul le calcul de carburant natif (BRouter) est
//! porté : l'ancienne simulation JS n'est plus atteinte depuis le moteur local.

use crate::js::number_to_string as n;
use crate::profile::Profile;
use crate::route::{Plan, Route};
use crate::tolls::{QuoteOptions, TollQuote, quote};

pub const VERSION: i32 = 13;

/// `rules(p)` : règles du profil et clé de cache du plan.
pub fn rules(p: &Profile) -> Plan {
    let mut key = format!(
        "[{VERSION},{},{},{},{},{},{},{},{}",
        p.extreme,
        p.no_highways,
        p.no_tolls,
        n(p.mass),
        n(p.base),
        n(p.calibration_mass),
        n(p.price),
        n(if p.toll_class == 0.0 || p.toll_class.is_nan() { 1.0 } else { p.toll_class })
    );
    if p.force_main_axes {
        key.push_str(",\"main-axes\"");
    }
    key.push(']');
    Plan {
        extreme: p.extreme,
        no_highways: p.no_highways,
        no_tolls: p.no_tolls,
        force_main_axes: p.force_main_axes,
        cruise: if p.extreme { 70.0 } else { 110.0 },
        key,
        habitual: false,
    }
}

/// `allowed(route, p)` : le trajet respecte-t-il les interdits du profil ?
pub fn allowed(route: &Route, p: &Profile) -> bool {
    if route.roads.status != "ready" {
        return false;
    }
    // Un tronçon concédé dont le tarif publié est 0 € (A64 entre Tarbes-Est et Capvern) n'est pas un péage ;
    // sans devis complet, le doute interdit le trajet.
    let quote = route.toll_quote.as_ref();
    let free = quote.is_some_and(|q| q.complete && q.euros.is_some_and(|e| e <= 0.0));
    if p.no_tolls && (quote.and_then(|q| q.euros).unwrap_or(0.0) > 0.0 || ((route.toll || route.roads.toll) && !free)) {
        return false;
    }
    if p.no_highways && route.roads.segments.iter().any(|s| s.road_class == "motorway") {
        return false;
    }
    !(route.ferry || route.roads.rough_km > 0.05)
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Consumption {
    pub complete: bool,
    pub liters: f64,
    pub traffic_liters: f64,
    pub cost: f64,
    pub per100: f64,
    pub seconds: f64,
    pub estimated_stops: f64,
    pub reason: Option<&'static str>,
}

/// `consumption(route, p)` (carburant natif du moteur, plus le surcoût de trafic).
pub fn consumption(route: &Route, p: &Profile) -> Consumption {
    let nf = &route.native_fuel;
    if nf.version != VERSION || nf.physical_key != p.physical_key() {
        return Consumption {
            complete: false,
            liters: f64::NAN,
            reason: Some("Profil modifié : recalcule le trajet"),
            ..Consumption::default()
        };
    }
    let traffic = route.traffic.as_ref().and_then(|t| t.extra_liters).filter(|x| x.is_finite()).map_or(0.0, |x| x.max(0.0));
    let liters = nf.liters + traffic;
    Consumption {
        complete: true,
        liters,
        traffic_liters: traffic,
        cost: liters * p.price,
        per100: liters / route.km * 100.0,
        seconds: route.seconds,
        estimated_stops: (route.diagnostic.stops + route.diagnostic.signals) as f64,
        reason: None,
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct CostBreakdown {
    pub complete: bool,
    pub fuel_euros: Option<f64>,
    pub toll_euros: Option<f64>,
    pub total_euros: Option<f64>,
    pub toll: TollQuote,
}

/// `HCTolls.total(route, p)` (= `costBreakdown`).
pub fn cost_breakdown(route: &Route, p: &Profile) -> CostBreakdown {
    let fuel = consumption(route, p).liters;
    let price = p.price;
    let q = quote(route, &QuoteOptions { vehicle_class: p.vehicle_class(), ..QuoteOptions::default() });
    if !fuel.is_finite() || fuel < 0.0 || !price.is_finite() || price <= 0.0 {
        return CostBreakdown { complete: false, fuel_euros: None, toll_euros: q.euros, total_euros: None, toll: q };
    }
    CostBreakdown {
        complete: q.complete,
        fuel_euros: Some(fuel * price),
        toll_euros: q.euros,
        total_euros: if q.complete { Some(fuel * price + q.euros.unwrap_or(0.0)) } else { None },
        toll: q,
    }
}
