//! Limitations affichées (`speed-limit.js`) : lecture des tags BRouter, découpage du trajet.
//! `at`/`metadataAt` (lecture en navigation) sont portés avec la navigation.

use regex::Regex;
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == ':' || c == '.' || c == '-'
}

/// `tagMap` : « k=v k2=v2 » → table (une valeur s'étend jusqu'au prochain « clé= »).
/// L'expression JS utilise une anticipation ; on la reproduit à la main.
pub fn tag_map(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    // Débuts possibles d'une paire : début de chaîne ou après un blanc, clé valide puis « = ».
    let starts_pair = |i: usize| -> Option<usize> {
        if i > 0 && !chars[i - 1].is_whitespace() {
            return None;
        }
        let mut j = i;
        while j < n && is_key_char(chars[j]) {
            j += 1;
        }
        (j > i && j < n && chars[j] == '=').then_some(j)
    };
    let mut i = 0;
    while i < n {
        let Some(eq) = starts_pair(i) else {
            i += 1;
            continue;
        };
        // Valeur paresseuse sans « = », jusqu'à blancs + clé= ou fin.
        let mut k = eq + 1;
        let mut end = None;
        while k <= n {
            if k == n {
                end = Some(n);
                break;
            }
            if chars[k] == '=' {
                break;
            }
            if chars[k].is_whitespace() {
                let mut w = k;
                while w < n && chars[w].is_whitespace() {
                    w += 1;
                }
                if w < n && starts_pair(w).is_some() {
                    end = Some(k);
                    break;
                }
            }
            k += 1;
        }
        match end {
            Some(e) => {
                let key: String = chars[i..eq].iter().collect();
                let val: String = chars[eq + 1..e].iter().collect();
                out.insert(key, val.trim().to_string());
                i = e;
            }
            None => i += 1,
        }
    }
    out
}

static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(\d+(?:\.\d+)?)\s*(?:_?)(km/h|kmh|kph|mph)?$").unwrap());

fn number(value: &str) -> Option<i64> {
    match value {
        "FR:urban" => return Some(50),
        "FR:zone30" => return Some(30),
        "FR:zone20" => return Some(20),
        _ => {}
    }
    let m = NUM.captures(value)?;
    let mut n: f64 = m[1].parse().ok()?;
    if m.get(2).is_some_and(|u| u.as_str().eq_ignore_ascii_case("mph")) {
        n *= 1.609344;
    }
    (5.0..=150.0).contains(&n).then(|| crate::js::round(n) as i64)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub value: Option<i64>,
    pub direction: &'static str,
    pub rule: Option<String>,
    pub reason: Option<&'static str>,
}

/// `resolve` : limitation affichée d'un tronçon, ou raison de l'ignorance.
pub fn resolve(text: &str) -> Resolved {
    let t = tag_map(text);
    let direction = if t.get("reversedirection").map(String::as_str) == Some("yes") { "backward" } else { "forward" };
    let unknown = |reason| Resolved { value: None, direction, rule: None, reason: Some(reason) };
    let get = |k: &str| t.get(k).map(String::as_str);
    if let Some(v) = get("maxspeed:variable")
        && !v.is_empty()
        && v != "no"
    {
        return unknown("variable");
    }
    let truthy = |k: String| t.get(&k).is_some_and(|v| !v.is_empty());
    if truthy("maxspeed:conditional".into())
        || truthy(format!("maxspeed:{direction}:conditional"))
        || truthy("maxspeed:lanes:conditional".into())
        || truthy(format!("maxspeed:lanes:{direction}:conditional"))
    {
        return unknown("conditional");
    }
    let lanes = t.get(&format!("maxspeed:lanes:{direction}")).or_else(|| t.get("maxspeed:lanes"));
    if let Some(l) = lanes.filter(|l| !l.is_empty()) {
        let values: Vec<Option<i64>> = l.split('|').map(|v| number(v.trim())).collect();
        let first = values[0];
        if values.iter().any(Option::is_none) || values.iter().any(|v| *v != first) {
            return unknown("different-lanes");
        }
        return Resolved { value: first, direction, rule: Some("lanes".into()), reason: None };
    }
    let keys = [
        format!("maxspeed:motorcar:{direction}"),
        format!("maxspeed:motor_vehicle:{direction}"),
        format!("maxspeed:{direction}"),
        "maxspeed:motorcar".into(),
        "maxspeed:motor_vehicle".into(),
        "maxspeed".into(),
    ];
    for key in keys {
        if let Some(v) = t.get(&key) {
            return match number(v) {
                None => unknown("unresolved-value"),
                Some(value) => Resolved { value: Some(value), direction, rule: Some(key), reason: None },
            };
        }
    }
    if let Some(zone) = get("zone:maxspeed").filter(|z| !z.is_empty()) {
        let z = if zone.starts_with("FR:") && zone[3..].starts_with(|c: char| c.is_ascii_digit()) { &zone[3..] } else { zone };
        if let Some(value) = number(z) {
            return Resolved { value: Some(value), direction, rule: Some("zone:maxspeed".into()), reason: None };
        }
    }
    for key in ["maxspeed:type", "source:maxspeed"] {
        if let Some(v) = get(key)
            && ["FR:urban", "FR:zone30", "FR:zone20"].contains(&v)
        {
            return Resolved { value: number(v), direction, rule: Some(key.into()), reason: None };
        }
    }
    unknown("missing")
}

pub fn parse(tags: &str) -> Option<i64> {
    resolve(tags).value
}

macro_rules! re {
    ($name:ident, $pat:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pat).unwrap());
    };
}
re!(ROUNDABOUT, r"(?:^|\s)junction=(?:roundabout|circular)(?:\s|$)");
re!(LIVING, r"(?:^|\s)(?:highway=living_street|living_street=yes)(?:\s|$)");
re!(LANE1, r"(?:^|\s)lanes=(?:1|1\.5)(?:\s|$)");
re!(ONEWAY, r"(?:^|\s)oneway=(?:yes|true|1|-1|reversible)(?:\s|$)");
re!(MOTORWAY, r"(?:^|\s)highway=motorway(?:_link)?(?:\s|$)");
re!(FERRY, r"(?:^|\s)route=ferry(?:\s|$)");
re!(ROUGH, r"(?:^|\s)(?:smoothness=(?:bad|poor|rough)|surface=(?:paving_stones|cobblestone|sett))(?:\s|$)");
re!(TUNNEL, r"^(?:yes|true|1)$");

/// `comfort` : plafond de confort (km/h) du tronçon, ou `None`.
pub fn comfort(tags: &str) -> Option<f64> {
    let mut cap = f64::INFINITY;
    if ROUNDABOUT.is_match(tags) {
        cap = 25.0;
    } else if LIVING.is_match(tags) {
        cap = 20.0;
    } else if LANE1.is_match(tags) && !ONEWAY.is_match(tags) && !MOTORWAY.is_match(tags) {
        cap = 30.0;
    } else if FERRY.is_match(tags) {
        cap = 10.0;
    }
    if ROUGH.is_match(tags) {
        cap = cap.min(30.0);
    }
    cap.is_finite().then_some(cap)
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeedSegment {
    pub from: f64,
    pub to: f64,
    pub value: Option<i64>,
    pub source: &'static str,
    pub direction: &'static str,
    pub rule: Option<String>,
    pub reason: Option<&'static str>,
    pub tunnel: bool,
    pub comfort_cap: Option<f64>,
}

/// `segments(raw, cumulative, messages)` : `raw` = coordonnées BRouter `[lon, lat, ele]`,
/// `messages` = lignes de messages (en-tête compris).
pub fn segments(raw: &[[f64; 3]], cumulative: &[f64], messages: &[Vec<String>]) -> Vec<SpeedSegment> {
    if messages.is_empty() {
        return Vec::new();
    }
    let headers = &messages[0];
    let col = |n: &str| headers.iter().position(|h| h == n);
    let (Some(lon), Some(lat), Some(tags)) = (col("Longitude"), col("Latitude"), col("WayTags")) else { return Vec::new() };
    let key = |x: f64, y: f64| (crate::js::round(x) as i64, crate::js::round(y) as i64);
    let mut indices: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for (i, p) in raw.iter().enumerate() {
        indices.entry(key(p[0] * 1e6, p[1] * 1e6)).or_default().push(i);
    }
    let num = |s: &str| s.trim().parse::<f64>().unwrap_or(f64::NAN);
    let mut cursor = 0usize;
    let mut known = true;
    let mut out = Vec::new();
    for row in &messages[1..] {
        let empty = Vec::new();
        let list = indices.get(&key(num(&row[lon]), num(&row[lat]))).unwrap_or(&empty);
        let lo = list.partition_point(|&x| x < cursor);
        let Some(&end) = list.get(lo) else {
            known = false;
            continue;
        };
        if known && end > cursor {
            let r = resolve(&row[tags]);
            let tm = tag_map(&row[tags]);
            out.push(SpeedSegment {
                from: cumulative[cursor],
                to: cumulative[end],
                value: r.value,
                source: "osm-rd5",
                direction: r.direction,
                rule: r.rule,
                reason: r.reason,
                tunnel: TUNNEL.is_match(tm.get("tunnel").map_or("", String::as_str)),
                comfort_cap: comfort(&row[tags]),
            });
        }
        cursor = end;
        known = true;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_et_limites() {
        let t = tag_map("highway=primary maxspeed=50 name=Rue de la Paix ref=D817");
        assert_eq!(t["name"], "Rue de la Paix");
        assert_eq!(t["ref"], "D817");
        assert_eq!(parse("highway=primary maxspeed=50"), Some(50));
        assert_eq!(parse("reversedirection=yes maxspeed:backward=70 maxspeed=90"), Some(70));
        assert_eq!(resolve("maxspeed=signals").reason, Some("unresolved-value"));
        assert_eq!(parse("zone:maxspeed=FR:30"), Some(30));
        assert_eq!(comfort("highway=residential junction=roundabout"), Some(25.0));
    }
}
