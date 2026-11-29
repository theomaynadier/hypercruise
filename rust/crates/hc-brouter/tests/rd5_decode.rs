//! Décode tous les micro-caches des tuiles du banc (data/maps/benchmark-data, hors git).
//! Ignoré si les tuiles sont absentes ; `HC_RD5_DIR` permet de pointer ailleurs.

use hc_brouter::mapaccess::rd5::{LinkTarget, OsmFile, PhysicalFile};
use std::path::PathBuf;
use std::sync::Arc;

fn rd5_dir() -> PathBuf {
    std::env::var_os("HC_RD5_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../data/maps/benchmark-data"))
}

/// Coin sud-ouest d'une tuile (`W5_N40.rd5`) en degrés entiers BRouter (lon+180, lat+90).
fn tile_origin(name: &str) -> (i32, i32) {
    let stem = name.trim_end_matches(".rd5");
    let (lon, lat) = stem.split_once('_').unwrap();
    let deg = |s: &str| s[1..].parse::<i32>().unwrap();
    let lon = if lon.starts_with('W') { -deg(lon) } else { deg(lon) };
    let lat = if lat.starts_with('S') { -deg(lat) } else { deg(lat) };
    (180 + lon, 90 + lat)
}

#[test]
fn toutes_les_cases_se_decodent_jusqu_au_crc() {
    let dir = rd5_dir();
    let tiles: Vec<_> = ["W5_N40.rd5", "E0_N40.rd5"].iter().map(|t| dir.join(t)).filter(|p| p.exists()).collect();
    if tiles.is_empty() {
        eprintln!("tuiles RD5 absentes de {} : test ignoré", dir.display());
        return;
    }
    for path in tiles {
        let pf = Arc::new(PhysicalFile::open(&path, None).unwrap());
        assert_eq!(pf.divisor, 32);
        let name = pf.file_name.clone();
        let (lon0, lat0) = tile_origin(&name);
        let (mut cells, mut nodes, mut links, mut external) = (0usize, 0usize, 0usize, 0usize);
        let mut idsum = 0i64;
        for dlon in 0..5 {
            for dlat in 0..5 {
                let f = OsmFile::new(pf.clone(), lon0 + dlon, lat0 + dlat).unwrap();
                if !f.has_data() {
                    continue;
                }
                let div = f.divisor;
                for li in 0..div {
                    for la in 0..div {
                        let (lon_idx, lat_idx) = ((lon0 + dlon) * div + li, (lat0 + dlat) * div + la);
                        f.check_cell(lon_idx, lat_idx).unwrap();
                        let raw = f.raw_cell(lon_idx, lat_idx).unwrap();
                        let Some(cell) = f.decode_cell(lon_idx, lat_idx, None).unwrap() else { continue };
                        // Le décodage complet doit consommer exactement le micro-cache (hors CRC).
                        let mut bc = hc_brouter::util::bit_coder::BitReader::new(&raw);
                        let _ = hc_brouter::mapaccess::rd5::decode_cell(&mut bc, lon_idx, lat_idx, div, None);
                        assert_eq!(((bc.reading_bit_position() + 7) >> 3) as usize, raw.len() - 4, "{name} case {lon_idx}/{lat_idx}");
                        cells += 1;
                        nodes += cell.nodes.len();
                        for n in &cell.nodes {
                            let nl = cell.links_of(n);
                            let cs = 1_000_000 / div;
                            assert_eq!((n.ilon / cs, n.ilat / cs), (lon_idx, lat_idx), "nœud hors de sa case");
                            links += nl.len();
                            idsum += (((n.ilon as i64) << 32) | n.ilat as i64) % 1_000_003;
                            external += nl.iter().filter(|l| matches!(l.target, LinkTarget::External { .. })).count();
                        }
                    }
                }
            }
        }
        eprintln!("{name}: {cells} cases, {nodes} nœuds, idsum={idsum}, {links} liens ({external} externes)");
        // Valeurs du décodeur Java (MicroCache2) sur les tuiles du 2026-11-29 (sha256 dans rust/oracle/README.md).
        let java = match name.as_str() {
            "W5_N40.rd5" => (19696, 4_168_493, 2_084_791_449_786),
            _ => (15838, 5_445_802, 2_721_910_236_251),
        };
        if std::env::var_os("HC_RD5_DIR").is_none() {
            assert_eq!((cells, nodes, idsum), java);
        }
        assert!(nodes > 100_000);
    }
}
