//! Trajet (objet `route` du JS) : structure commune à tous les modules métier.
//! Construit par `planner::route` (portage de `HCLocalPlanner.route`).

use crate::geo::{Geometry, LatLon};
use crate::speed_limit::SpeedSegment;
use crate::tolls::TollQuote;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TollEvent {
    pub distance: f64,
    pub point: LatLon,
}

/// Tronçon homogène (une ligne de messages BRouter).
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoadSegment {
    pub base_seconds: f64,
    pub base_liters: f64,
    pub from: f64,
    pub to: f64,
    pub km: f64,
    pub road_class: String,
    pub road_ref: String,
    pub through: bool,
    pub toll_tag: Option<String>,
    pub urban: bool,
    pub toll: bool,
    pub expressway: bool,
    pub rough: bool,
    pub narrow: bool,
    pub limit: f64,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Roads {
    pub status: String,
    pub version: i32,
    pub segments: Vec<RoadSegment>,
    pub km: f64,
    pub urban_km: f64,
    pub small_km: f64,
    pub rough_km: f64,
    pub toll: bool,
    pub expressway: bool,
    pub urban_known: bool,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub begin: usize,
    pub end: usize,
    #[serde(rename = "type")]
    pub kind: i32,
    pub instruction: String,
    pub length: Option<f64>,
    pub turn_angle: Option<f64>,
    pub exit: Option<i64>,
    pub source_type: Option<i32>,
    pub source_instruction: Option<String>,
    pub guidance_angle: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ElevationSample {
    pub distance: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Elevation {
    pub status: String,
    pub interpolated_samples: usize,
    pub version: i32,
    pub samples: Vec<ElevationSample>,
    pub ascent: f64,
    pub descent: f64,
    pub min: f64,
    pub max: f64,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeFuel {
    pub liters: f64,
    pub physical_key: String,
    pub version: i32,
}

/// `plan` : règles du profil (`HC.rules`) et allure du trajet.
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub extreme: bool,
    pub no_highways: bool,
    pub no_tolls: bool,
    /// Absent du JS quand faux (`...(p.forceMainAxes ? { forceMainAxes: true } : {})`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub force_main_axes: bool,
    pub cruise: f64,
    pub key: String,
    pub habitual: bool,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    /// Kilomètres par classe de voie, dans l'ordre d'apparition (objet JS).
    #[serde(serialize_with = "crate::route::pairs_as_object")]
    pub classes: Vec<(String, f64)>,
    pub signals: u32,
    pub stops: u32,
    pub modeled_ascent: f64,
    pub displayed_ascent: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub toll_events: Vec<TollEvent>,
    pub speed_limits: Vec<SpeedSegment>,
    pub label: String,
    pub mode: String,
    #[serde(flatten)]
    pub geom: Geometry,
    pub km: f64,
    pub seconds: f64,
    pub original_seconds: f64,
    pub steps: Vec<Step>,
    pub toll: bool,
    pub highway: bool,
    pub ferry: bool,
    pub model_version: i32,
    pub plan: Plan,
    pub roads: Roads,
    pub elevation: Elevation,
    pub native_fuel: NativeFuel,
    pub diagnostic: Diagnostic,
    pub toll_quote: Option<TollQuote>,
    pub guidance_policy: i32,
    /// `route.traffic` : effet du trafic sur ce trajet (absent sans données).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub traffic: Option<TrafficEffect>,
}

/// Partie de `route.traffic` lue par le choix des modes.
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficEffect {
    pub extra_liters: Option<f64>,
    pub closed_ahead: bool,
    /// Retard dû au trafic (s), pour classer les trajets les plus congestionnés.
    pub delay_seconds: Option<f64>,
    /// Durée sans trafic (s) : conservée d'une estimation à la suivante.
    pub base_seconds: Option<f64>,
    pub remaining_seconds: f64,
    pub observed_km: f64,
    pub coverage: f64,
    pub uncertain_km: f64,
    pub sections: Vec<TrafficSection>,
    pub updated_at: f64,
    pub range_seconds: [f64; 2],
    pub range_liters: [f64; 2],
}

/// Tronçon ralenti (ou fermé) d'un trajet : distances depuis le départ (m).
#[derive(Clone, Debug, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSection {
    pub from: f64,
    pub to: f64,
    pub delay_seconds: f64,
    pub extra_liters: f64,
    pub arrival_seconds: f64,
    pub confidence: f64,
    pub closed: bool,
}

impl Route {
    pub fn coordinates(&self) -> &[LatLon] {
        &self.geom.coordinates
    }

    pub fn cumulative(&self) -> &[f64] {
        &self.geom.cumulative
    }
}

pub fn pairs_as_object<S: serde::Serializer>(v: &[(String, f64)], s: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeMap;
    let mut m = s.serialize_map(Some(v.len()))?;
    for (k, x) in v {
        m.serialize_entry(k, x)?;
    }
    m.end()
}
