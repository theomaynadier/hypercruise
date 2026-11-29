//! Mesure du décodeur RD5 : décode toutes les cases d'une tuile (comme CountNodes.java).
use hc_brouter::mapaccess::rd5::{DecodedCell, OsmFile, PhysicalFile};
use std::sync::Arc;

fn main() {
    let path = std::env::args().nth(1).expect("tuile .rd5");
    let t0 = std::time::Instant::now();
    let pf = Arc::new(PhysicalFile::open(std::path::Path::new(&path), None).unwrap());
    let name = pf.file_name.clone();
    let stem = name.trim_end_matches(".rd5");
    let (lon, lat) = stem.split_once('_').unwrap();
    let deg = |s: &str| s[1..].parse::<i32>().unwrap();
    let lon0 = 180 + if lon.starts_with('W') { -deg(lon) } else { deg(lon) };
    let lat0 = 90 + if lat.starts_with('S') { -deg(lat) } else { deg(lat) };
    let (mut raw, mut cell) = (Vec::new(), DecodedCell::default());
    let mut nodes = 0usize;
    for dlon in 0..5 {
        for dlat in 0..5 {
            let f = OsmFile::new(pf.clone(), lon0 + dlon, lat0 + dlat).unwrap();
            if !f.has_data() {
                continue;
            }
            for li in 0..f.divisor {
                for la in 0..f.divisor {
                    if f.decode_cell_into((lon0 + dlon) * f.divisor + li, (lat0 + dlat) * f.divisor + la, None, false, &mut raw, &mut cell)
                        .unwrap()
                    {
                        nodes += cell.nodes.len();
                    }
                }
            }
        }
    }
    println!("{name}: {nodes} nœuds en {:.2} s", t0.elapsed().as_secs_f64());
}
