//! Recherche d'adresses et de lieux (géocodeur de la Géoplateforme, France).

use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub label: String,
    pub lat: f64,
    pub lon: f64,
}

/// Nature d'un résultat, pour choisir l'icône.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Address,
    Town,
    Poi,
}

/// Un résultat de recherche prêt à afficher : titre (rue, lieu) et sous-titre (code postal, commune).
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub place: Place,
    pub title: String,
    pub sub: String,
    pub kind: Kind,
}

fn client() -> Result<reqwest::blocking::Client, String> {
    hc_map::net::client_builder().user_agent("Hypercruise").timeout(std::time::Duration::from_secs(10)).build().map_err(|e| e.to_string())
}

/// Cherche des adresses ; `near` (lat, lon) favorise les résultats proches.
pub fn search(query: &str, near: Option<(f64, f64)>) -> Result<Vec<Suggestion>, String> {
    let mut params: Vec<(&str, String)> = vec![("q", query.to_string()), ("limit", "6".into())];
    if let Some((lat, lon)) = near {
        params.push(("lat", format!("{lat:.5}")));
        params.push(("lon", format!("{lon:.5}")));
    }
    let v: Value = client()?
        .get("https://data.geopf.fr/geocodage/search")
        .query(&params)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;
    Ok(parse(&v))
}

/// Adresse la plus proche d'un point (pour nommer un point choisi sur la carte).
pub fn reverse(lat: f64, lon: f64) -> Option<String> {
    let v: Value = client()
        .ok()?
        .get("https://data.geopf.fr/geocodage/reverse")
        .query(&[("lat", format!("{lat:.6}")), ("lon", format!("{lon:.6}")), ("limit", "1".into())])
        .send()
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .ok()?;
    parse(&v).into_iter().next().map(|s| s.place.label)
}

fn parse(v: &Value) -> Vec<Suggestion> {
    v["features"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let p = &f["properties"];
            let label = p["label"].as_str()?.to_string();
            let kind = match p["type"].as_str() {
                Some("municipality") | Some("locality") => Kind::Town,
                Some("poi") => Kind::Poi,
                _ => Kind::Address,
            };
            let city = p["city"].as_str().unwrap_or_default();
            let postcode = p["postcode"].as_str().unwrap_or_default();
            let name = p["name"].as_str().unwrap_or_default();
            let (title, sub) = if name.is_empty() || (city.is_empty() && postcode.is_empty()) {
                // Pas de détail : on coupe le libellé complet à la première virgule ou au premier code postal.
                match label.split_once(", ") {
                    Some((a, b)) => (a.to_string(), b.to_string()),
                    None => (label.clone(), String::new()),
                }
            } else {
                (name.to_string(), format!("{postcode} {city}").trim().to_string())
            };
            Some(Suggestion {
                place: Place { label, lon: f["geometry"]["coordinates"][0].as_f64()?, lat: f["geometry"]["coordinates"][1].as_f64()? },
                title,
                sub,
                kind,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_splits_title_and_subtitle() {
        let v = serde_json::json!({ "features": [
            { "properties": { "label": "12 Rue de la Paix 75002 Paris", "name": "12 Rue de la Paix", "city": "Paris", "postcode": "75002", "type": "housenumber" },
              "geometry": { "coordinates": [2.33, 48.87] } },
            { "properties": { "label": "Pau", "type": "municipality" }, "geometry": { "coordinates": [-0.37, 43.29] } },
            { "properties": { "label": "sans coordonnées" } }
        ]});
        let r = parse(&v);
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].title.as_str(), r[0].sub.as_str(), r[0].kind), ("12 Rue de la Paix", "75002 Paris", Kind::Address));
        assert_eq!((r[1].title.as_str(), r[1].sub.as_str(), r[1].kind), ("Pau", "", Kind::Town));
    }
}
