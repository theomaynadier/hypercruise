//! Parité du langage de profils avec le Java : jeux de tags filtrés par le validateur sur le degré
//! de Pau (W5_N40, lon −1..0, lat 43..44), sorties des voies et des nœuds bit à bit, descriptions.
//! Oracle : rust/oracle/expressions/*.jsonl (produit par ExprOracle.java, voir rust/oracle/README.md).

use hc_brouter::codec::TagValueValidator;
use hc_brouter::expressions::{ExpressionContext, load_profile};
use hc_brouter::mapaccess::rd5::{OsmFile, PhysicalFile};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const WAY_EXTRA: [&str; 6] =
    ["maxspeed_explicit", "minspeed", "cruise_speedlimit", "thermal_preference_lpkm", "thermal_road_penalty_spkm", "thermal_structure"];
const NODE_EXTRA: [&str; 3] = ["maxspeed", "thermal_wait_seconds", "thermal_signal"];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

fn bits(ctx: &ExpressionContext, n: usize) -> Vec<u32> {
    (0..n).map(|i| ctx.var(i).to_bits()).collect()
}

fn expect_bits(v: &Value) -> Vec<u32> {
    v.as_array().unwrap().iter().map(|x| x.as_i64().unwrap() as i32 as u32).collect()
}

struct Spy<'a> {
    way: &'a mut ExpressionContext,
    access: String,
}

impl TagValueValidator for Spy<'_> {
    fn access_type(&mut self, t: &[u8]) -> i32 {
        let r = self.way.access_type(t);
        self.access.push_str(&r.to_string());
        r
    }
    fn unify(&mut self, t: &[u8]) -> Arc<[u8]> {
        TagValueValidator::unify(self.way, t)
    }
    fn is_lookup_idx_used(&self, i: i32) -> bool {
        TagValueValidator::is_lookup_idx_used(&*self.way, i)
    }
    fn check_start_way(&mut self, ab: &[u8]) -> bool {
        ExpressionContext::check_start_way(self.way, Some(ab))
    }
}

fn run(oracle: &str, profile: &str, kv: &[(&str, &str)]) {
    let rd5 = root().join("data/maps/benchmark-data/W5_N40.rd5");
    if !rd5.exists() {
        eprintln!("{} absente : test ignoré", rd5.display());
        return;
    }
    let read = |p: &Path| std::fs::read_to_string(p).unwrap();
    let routing = root().join("app/assets/routing");
    let kv: Vec<(String, String)> = kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let (mut way, mut node) = load_profile(&read(&routing.join("lookups.dat")), &read(&routing.join(profile)), &kv).unwrap();
    for n in WAY_EXTRA {
        way.output_variable_index(n, false).unwrap();
    }
    for n in NODE_EXTRA {
        node.output_variable_index(n, false).unwrap();
    }
    let (n_way, n_node) = (20 + WAY_EXTRA.len(), 1 + NODE_EXTRA.len());

    let lines: Vec<Value> =
        read(&root().join("rust/oracle/expressions").join(oracle)).lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(way.used_tag_list(), lines[0]["usedTags"].as_str().unwrap(), "tags utilisés");

    let pf = Arc::new(PhysicalFile::open(&rd5, None).unwrap());
    let f = OsmFile::new(pf, 179, 133).unwrap();
    let mut spy = Spy { way: &mut way, access: String::new() };
    for li in 0..f.divisor {
        for la in 0..f.divisor {
            f.decode_cell(179 * f.divisor + li, 133 * f.divisor + la, Some(&mut spy)).unwrap();
        }
    }
    let expected_access = lines[1]["accessTypes"].as_str().unwrap();
    assert_eq!(spy.access.len(), expected_access.len(), "nombre de jeux de tags vus par le validateur");
    assert!(spy.access == expected_access, "types d'accès différents");

    let (mut nw, mut nn) = (0, 0);
    for l in &lines[2..] {
        if let Some(w) = l["way"].as_str() {
            let ab = unhex(w);
            way.evaluate(false, &ab);
            assert_eq!(bits(&way, n_way), expect_bits(&l["fwd"]), "voie {}", l["desc"]);
            way.evaluate(true, &ab);
            assert_eq!(bits(&way, n_way), expect_bits(&l["inv"]), "voie inverse {}", l["desc"]);
            assert_eq!(way.key_value_description(false, &ab), l["desc"].as_str().unwrap());
            nw += 1;
        } else {
            let (nb, wb) = (unhex(l["node"].as_str().unwrap()), unhex(l["afterWay"].as_str().unwrap()));
            way.evaluate(false, &wb);
            node.set_foreign_vars(way.current_outputs());
            node.evaluate(false, &nb);
            assert_eq!(bits(&node, n_node), expect_bits(&l["fwd"]), "nœud {}", l["desc"]);
            node.evaluate(true, &nb);
            assert_eq!(bits(&node, n_node), expect_bits(&l["inv"]), "nœud inverse {}", l["desc"]);
            assert_eq!(node.key_value_description(false, &nb), l["desc"].as_str().unwrap());
            nn += 1;
        }
    }
    eprintln!("{oracle}: {} jeux de tags, {nw} voies et {nn} nœuds identiques au Java", expected_access.len());
}

#[test]
fn profil_thermique() {
    run("hypercruise-306-thermal-pau.jsonl", "hypercruise-306-thermal.brf", &[]);
}

#[test]
fn profil_thermique_avec_reglages() {
    run(
        "hypercruise-306-thermal-pau-kv.jsonl",
        "hypercruise-306-thermal.brf",
        &[("avoid_toll", "1"), ("avoid_motorways", "0"), ("vmax", "110"), ("lab_driving_policy", "1"), ("force_main_axes", "1")],
    );
}

#[test]
fn profil_temps() {
    run("hypercruise-reference-temps-pau.jsonl", "hypercruise-reference-temps.brf", &[]);
}
