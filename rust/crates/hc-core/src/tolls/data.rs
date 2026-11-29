//! Données de péage (`toll-data.js`, exporté en JSON par `rust/oracle/js/export-toll-data.cjs`).

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Clone, Debug, Deserialize, serde::Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Station {
    pub key: String,
    pub label: String,
    /// Absents des gares virtuelles (interconnexion A64/A65).
    #[serde(skip_serializing_if = "is_zero")]
    pub lat: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub lon: f64,
    pub kind: String,
    #[serde(default)]
    pub barrier: bool,
    #[serde(default)]
    pub road: Option<String>,
    #[serde(default)]
    pub cents: Option<f64>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub matrix_network: Option<String>,
    #[serde(default)]
    pub dedupe_meters: Option<f64>,
    #[serde(default)]
    pub default_cents: Option<f64>,
    #[serde(default)]
    pub alternate_keys: Option<Vec<String>>,
    #[serde(default)]
    pub open_cents: Option<f64>,
    #[serde(default)]
    pub schedule: Option<String>,
    #[serde(default)]
    pub summer_cents: Option<f64>,
    #[serde(default)]
    pub duplex_node: Option<String>,
    #[serde(default)]
    pub detect_without_node: bool,
    #[serde(default)]
    pub heading: Option<f64>,
    #[serde(default)]
    pub schedule_facility: Option<String>,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub side: Option<String>,
    #[serde(default)]
    pub west_cents: Option<f64>,
    #[serde(default)]
    pub east_cents: Option<f64>,
    #[serde(default)]
    pub transit_cents: Option<f64>,
    #[serde(default)]
    pub osm_node: Option<f64>,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub id: String,
    pub url: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TariffTransition {
    pub id: String,
    pub witnesses: Vec<[f64; 2]>,
    pub radius: f64,
    pub north_keys: Vec<String>,
    pub labels: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Default)]
pub struct TimeSchedules {
    #[serde(rename = "A86", default)]
    pub a86: Vec<HashMap<String, String>>,
    #[serde(rename = "A355", default)]
    pub a355: Vec<HashMap<String, String>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TollData {
    pub version: String,
    pub checked_at: String,
    pub valid_from: String,
    pub valid_until: String,
    pub price_source: String,
    pub location_source: String,
    pub stations: Vec<Station>,
    pub prices_cents: HashMap<String, f64>,
    pub pair_sources: HashMap<String, String>,
    pub sources: Vec<Source>,
    pub tariff_transitions: Vec<TariffTransition>,
    #[serde(default)]
    pub time_schedules: TimeSchedules,
}

pub static DATA: LazyLock<TollData> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../data/toll-data.json")).expect("toll-data.json valide"));

/// `Math.round(Number(v.replace(',', '.')) * 100)` : NaN si la cellule n'est pas un nombre.
pub fn cell_cents(v: &str) -> f64 {
    let n: f64 = v.replacen(',', ".", 1).trim().parse().unwrap_or(f64::NAN);
    crate::js::round(n * 100.0)
}
