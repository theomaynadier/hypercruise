//! Recherche d'adresses et de lieux (géocodeur de la Géoplateforme, France).

use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub label: String,
    pub lat: f64,
    pub lon: f64,
}

pub fn search(query: &str) -> Result<Vec<Place>, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent("Hypercruise")
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let v: Value = client
        .get("https://data.geopf.fr/geocodage/search")
        .query(&[("q", query), ("limit", "6")])
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;
    Ok(v["features"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            Some(Place {
                label: f["properties"]["label"].as_str()?.to_string(),
                lon: f["geometry"]["coordinates"][0].as_f64()?,
                lat: f["geometry"]["coordinates"][1].as_f64()?,
            })
        })
        .collect())
}
