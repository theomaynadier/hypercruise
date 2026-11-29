//! Sortie GeoJSON de BRouter (`FormatJson.java`, avec les aides de `Formatter.java`), au caractère
//! près pour les parties qu'utilise Hypercruise.

use super::engine::RoutingEngine;
use super::track::OsmTrack;
use super::voice::json_command_index;

const MESSAGES_HEADER: &str =
    "Longitude\tLatitude\tElevation\tDistance\tCostPerKm\tElevCost\tTurnCost\tNodeCost\tInitialCost\tWayTags\tNodeTags\tTime\tEnergy";

/// `Double.toString` de Java (algorithme du plus court aller-retour, JDK 19+).
pub fn java_double_to_string(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let a = v.abs();
    if a != 0.0 && !(1e-3..1e7).contains(&a) {
        let s = format!("{v:e}");
        let (mant, exp) = s.split_once('e').expect("format {:e}");
        let mant = if mant.contains('.') { mant.to_string() } else { format!("{mant}.0") };
        return format!("{mant}E{exp}");
    }
    let s = format!("{v}");
    if s.contains('.') { s } else { format!("{s}.0") }
}

/// `Formatter.formatPos` : six décimales, sans zéros de tête superflus.
pub fn format_pos(p: i32) -> String {
    let neg = p < 0;
    let p = p.unsigned_abs();
    let int = p / 1_000_000;
    let frac = p % 1_000_000;
    format!("{}{int}.{frac:06}", if neg { "-" } else { "" })
}

pub fn format_ilon(ilon: i32) -> String {
    format_pos(ilon - 180_000_000)
}

pub fn format_ilat(ilat: i32) -> String {
    format_pos(ilat - 90_000_000)
}

/// `DecimalFormat("0.###")` (arrondi au pair le plus proche sur la valeur binaire exacte).
fn decimal_0_3(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    if s == "-0" { "0".into() } else { s }
}

pub fn format(engine: &RoutingEngine, t: &OsmTrack) -> String {
    let elems = &engine.elems;
    let tim = t.voice_hints.as_ref().map_or(0, |v| v.turn_instruction_mode);
    let mut sb = String::with_capacity(8192);
    sb.push_str("{\n  \"type\": \"FeatureCollection\",\n  \"features\": [\n    {\n      \"type\": \"Feature\",\n      \"properties\": {\n");
    sb.push_str("        \"creator\": \"BRouter-null\",\n");
    sb.push_str(&format!("        \"name\": \"{}\",\n", t.name));
    sb.push_str(&format!("        \"track-length\": \"{}\",\n", t.distance));
    sb.push_str(&format!("        \"filtered ascend\": \"{}\",\n", t.ascend));
    sb.push_str(&format!("        \"plain-ascend\": \"{}\",\n", t.plain_ascend));
    sb.push_str(&format!("        \"total-time\": \"{}\",\n", t.total_seconds(elems)));
    sb.push_str(&format!("        \"total-energy\": \"{}\",\n", t.energy));
    sb.push_str(&format!("        \"thermal-curve-plan-points\": {},\n", t.thermal_curve_plan_points));
    if t.modeled_ascent.is_finite() {
        sb.push_str(&format!("        \"modeled-ascent\": {},\n", java_double_to_string(t.modeled_ascent)));
    }
    if let Some(a) = &t.thermal_accounting {
        let body: Vec<String> = a.fields().iter().map(|(k, v)| format!("\"{k}\":{}", java_double_to_string(*v))).collect();
        sb.push_str(&format!("        \"thermal-accounting\": {{{}}},\n", body.join(",")));
    }
    sb.push_str(&format!("        \"cost\": \"{}\",\n", t.cost));
    if let Some(vh) = &t.voice_hints
        && !vh.list.is_empty()
    {
        sb.push_str("        \"voicehints\": [\n");
        let lines: Vec<String> = vh
            .list
            .iter()
            .map(|h| {
                format!(
                    "          [{},{},{},{},{}]",
                    h.index_in_track,
                    json_command_index(h.cmd, tim),
                    h.roundabout_exit,
                    java_double_to_string(h.distance_to_next),
                    h.angle as i32
                )
            })
            .collect();
        sb.push_str(&lines.join(",\n"));
        sb.push_str("\n        ],\n");
    }
    if t.show_speed_profile {
        let sp = t.aggregate_speed_profile(elems);
        if !sp.is_empty() {
            sb.push_str("        \"speedprofile\": [\n");
            for i in (0..sp.len()).rev() {
                sb.push_str(&format!("          [{}{}", sp[i], if i > 0 { "],\n" } else { "]\n" }));
            }
            sb.push_str("        ],\n");
        }
    }
    sb.push_str("        \"messages\": [\n");
    let mut msgs = vec![format!("          [\"{}\"]", MESSAGES_HEADER.replace('\t', "\", \""))];
    for m in t.aggregate_messages(elems) {
        msgs.push(format!("          [\"{}\"]", m.replace('\t', "\", \"")));
    }
    sb.push_str(&msgs.join(",\n"));
    sb.push_str("\n        ],\n");
    if t.total_seconds(elems) > 0 {
        let times: Vec<String> = t.nodes.iter().map(|&n| decimal_0_3(elems.get(n).time() as f64)).collect();
        sb.push_str(&format!("        \"times\": [{}]\n", times.join(",")));
    } else {
        // Java retire la dernière virgule écrite (celle qui suit les messages).
        let cut = sb.rfind(',').expect("virgule");
        sb.remove(cut);
    }
    sb.push_str("      },\n      \"geometry\": {\n        \"type\": \"LineString\",\n        \"coordinates\": [\n");
    let mut coords = Vec::with_capacity(t.nodes.len());
    let mut prev: Option<u32> = None;
    for &n in &t.nodes {
        let e = elems.get(n);
        let mut sele = if e.selev == i16::MIN { String::new() } else { format!(", {}", java_double_to_string(e.selev as f64 / 4.0)) };
        if t.showspeed {
            let mut speed = 0.0f64;
            if let Some(p) = prev {
                let pe = elems.get(p);
                let dist = e.calc_distance(pe.ilon, pe.ilat);
                let dt = e.time() - pe.time();
                if dt != 0.0 {
                    speed = ((3.6f32 * dist as f32) / dt) as f64 + 0.5;
                }
            }
            sele = format!(", {}", crate::expressions::lookup::java_float_to_string(((speed * 10.0) as i32) as f32 / 10.0));
        }
        coords.push(format!("          [{}, {}{sele}]", format_ilon(e.ilon), format_ilat(e.ilat)));
        prev = Some(n);
    }
    sb.push_str(&coords.join(",\n"));
    sb.push_str("\n        ]\n      }\n    }\n  ]\n}\n");
    sb
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_et_nombres_comme_java() {
        assert_eq!(format_pos(-356401), "-0.356401");
        assert_eq!(format_pos(43_318_236), "43.318236");
        assert_eq!(format_pos(0), "0.000000");
        assert_eq!(java_double_to_string(211.25), "211.25");
        assert_eq!(java_double_to_string(3.0), "3.0");
        assert_eq!(decimal_0_3(12.0), "12");
        assert_eq!(decimal_0_3(0.0625), "0.062");
        assert_eq!(decimal_0_3(1.23456), "1.235");
    }
}
