//! Parité du graphe avec le Java : appariement d'un point au réseau, puis parcours en largeur
//! depuis le nœud apparié (cases chargées à la demande, nettoyage des impasses en mode 2), avec
//! l'ordre exact des liens. Oracle : rust/oracle/graph/*.jsonl (GraphOracle.java).

use hc_brouter::expressions::load_profile;
use hc_brouter::mapaccess::nodes_cache::NodesCache;
use hc_brouter::mapaccess::waypoint::{MatchedWaypoint, NodePairSet, Pos};
use hc_brouter::util::crc32;
use serde_json::Value;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn run(name: &str, lon: f64, lat: f64) {
    let segments = root().join("data/maps/benchmark-data");
    if !segments.join("W5_N40.rd5").exists() {
        eprintln!("tuiles absentes : test ignoré");
        return;
    }
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
    let routing = root().join("app/assets/routing");
    let (mut way, _node) =
        load_profile(&read(routing.join("lookups.dat")), &read(routing.join("hypercruise-306-thermal.brf")), &[]).unwrap();
    let lines: Vec<Value> =
        read(root().join(format!("rust/oracle/graph/{name}.jsonl"))).lines().map(|l| serde_json::from_str(l).unwrap()).collect();

    let maxmem = 64 * 1024 * 1024;
    let mut nc = NodesCache::new(segments.clone(), &mut way, maxmem, None, false);
    let wp = Pos::new(((lon + 180.0) * 1e6 + 0.5) as i32, ((lat + 90.0) * 1e6 + 0.5) as i32);
    let mut wps = vec![MatchedWaypoint::new(wp, "from")];
    let ok = nc.match_waypoints_to_nodes(&mut wps, 250.0, &NodePairSet::new(100), &mut way).unwrap().unwrap();
    let m = &wps[0];
    let j = &lines[0];
    let pos = |v: &Value| Pos::new(v[0].as_i64().unwrap() as i32, v[1].as_i64().unwrap() as i32);
    assert_eq!(ok, j["ok"].as_bool().unwrap());
    assert_eq!(m.crosspoint, Some(pos(&j["crosspoint"])), "crosspoint");
    assert_eq!(m.node1, Some(pos(&j["node1"])), "node1");
    assert_eq!(m.node2, Some(pos(&j["node2"])), "node2");
    assert_eq!(m.radius.to_bits(), j["radius"].as_i64().unwrap() as u64, "radius");
    assert_eq!(m.direction_diff.to_bits(), j["directionDiff"].as_i64().unwrap() as u64, "directionDiff");

    let mut nc = NodesCache::new(segments, &mut way, maxmem, Some(nc), false);
    nc.graph.cleanup_mode = 2;
    let start = nc.get_graph_node(m.node1.unwrap());
    nc.obtain_non_hollow_node(start, &mut way).unwrap();
    let mut queue = VecDeque::from([start]);
    let mut seen = HashSet::from([nc.graph.node(start).id_from_pos()]);
    let mut k = 1;
    while let Some(n) = queue.pop_front() {
        if k >= lines.len() - 1 {
            break;
        }
        let exp = &lines[k];
        k += 1;
        let nd = nc.graph.node(n).clone();
        assert_eq!(nd.id_from_pos(), exp["n"].as_i64().unwrap(), "nœud n°{k}");
        assert_eq!(nd.selev as i64, exp["e"].as_i64().unwrap());
        assert_eq!(nd.description.as_deref().map_or(0, crc32::crc) as i64, exp["d"].as_i64().unwrap());
        assert_eq!(!nd.restrictions.is_empty(), exp["tr"].as_bool().unwrap());
        let links: Vec<_> = nc.graph.links_of(n).collect();
        let exp_links = exp["l"].as_array().unwrap();
        assert_eq!(links.len(), exp_links.len(), "nombre de liens du nœud {}", nd.id_from_pos());
        for (li, el) in links.iter().zip(exp_links) {
            let t = nc.graph.link(*li).target(Some(n)).unwrap();
            nc.obtain_non_hollow_node(t, &mut way).unwrap();
            let lk = nc.graph.link(*li);
            let tn = nc.graph.node(t);
            let got = [
                tn.id_from_pos(),
                lk.is_reverse(Some(n)) as i64,
                lk.description.as_deref().map_or(0, crc32::crc) as i64,
                lk.geometry.as_ref().map_or(0, |g| g.len()) as i64,
                tn.is_hollow() as i64,
            ];
            let want: Vec<i64> = el.as_array().unwrap().iter().map(|v| v.as_i64().unwrap()).collect();
            assert_eq!(got.as_slice(), want.as_slice(), "lien du nœud {}", nd.id_from_pos());
            if !tn.is_hollow() && seen.insert(tn.id_from_pos()) {
                queue.push_back(t);
            }
        }
    }
    assert_eq!(nc.graph.nodes_created as i64, lines.last().unwrap()["nodesCreated"].as_i64().unwrap(), "nodesCreated");
    eprintln!("{name}: appariement et {} nœuds identiques au Java", k - 1);
}

#[test]
fn pau() {
    run("pau", -0.356401, 43.318236);
}

#[test]
fn biarritz() {
    run("biarritz", -1.558755, 43.483364);
}

#[test]
fn toulouse() {
    run("toulouse", 1.444, 43.6045);
}

#[test]
fn gourette() {
    run("gourette", -0.3369, 42.9603);
}
