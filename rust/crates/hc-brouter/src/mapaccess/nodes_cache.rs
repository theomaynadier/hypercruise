//! Chargement à la demande des cases RD5 dans le graphe (`NodesCache.java`, tissage direct).
//!
//! Avec le tissage direct (mode par défaut de BRouter), une case décodée n'est jamais redécodée
//! dans le même graphe, et chaque nouveau `NodesCache` repart d'un graphe vide : les compteurs de
//! mémoire des micro-caches de Java restent à zéro et ne déclenchent jamais de ménage.

use super::graph::{Graph, LinkMatcher, NodeId};
use super::rd5::{DecodedCell, OsmFile, PhysicalFile};
use super::waypoint::{MatchedWaypoint, NodePairSet, Pos, WAYPOINT_TYPE_DIRECT, WaypointMatcher};
use crate::expressions::ExpressionContext;
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const RETRY_RANGE: f64 = 250.0;
const MAX_DYNAMIC_CATCHES: i32 = 20;

/// Fichiers RD5 ouverts, partagés d'un `NodesCache` au suivant (`fileCache`), et cases décodées
/// (immuables, partagées entre les passes de recherche et entre les jobs : une case n'est décodée qu'une fois).
#[derive(Default, Clone)]
pub struct FileCache {
    files: HashMap<String, Option<Arc<PhysicalFile>>>,
    cells: Arc<Mutex<CellCache>>,
}

/// Clé d'une case décodée : empreinte du profil, indices de la case, transferts voulus, mode détaillé.
type CellKey = (u64, i32, i32, bool, bool);

/// Plafond mémoire par défaut des cases décodées (octets).
pub const CELL_CACHE_BYTES: usize = 256 << 20;

impl FileCache {
    /// Plafond mémoire (octets) des cases décodées conservées d'un calcul à l'autre.
    pub fn set_cell_budget(&self, bytes: usize) {
        self.cells.lock().unwrap().budget = bytes;
    }
}

pub struct CellCache {
    map: HashMap<CellKey, (Option<Arc<DecodedCell>>, u64)>,
    bytes: usize,
    clock: u64,
    pub budget: usize,
}

impl Default for CellCache {
    fn default() -> Self {
        Self { map: HashMap::default(), bytes: 0, clock: 0, budget: CELL_CACHE_BYTES }
    }
}

fn cell_bytes(c: &DecodedCell) -> usize {
    use std::mem::size_of;
    c.nodes.len() * size_of::<super::rd5::DecodedNode>()
        + c.links.len() * size_of::<super::rd5::DecodedLink>()
        + c.restrictions.len() * size_of::<super::rd5::TurnRestriction>()
        + c.geom.len()
        + c.transfer.len() * 8
        + 64
}

impl CellCache {
    fn get(&mut self, k: &CellKey) -> Option<Option<Arc<DecodedCell>>> {
        self.clock += 1;
        let clock = self.clock;
        self.map.get_mut(k).map(|e| {
            e.1 = clock;
            e.0.clone()
        })
    }

    fn put(&mut self, k: CellKey, v: Option<Arc<DecodedCell>>) {
        self.clock += 1;
        self.bytes += v.as_ref().map_or(64, |c| cell_bytes(c));
        // Réécriture d'une clé existante : retirer l'ancienne taille, sinon le budget dérive vers le haut.
        if let Some((old, _)) = self.map.insert(k, (v, self.clock)) {
            self.bytes = self.bytes.saturating_sub(old.as_ref().map_or(64, |c| cell_bytes(c)));
        }
        while self.bytes > self.budget && self.map.len() > 1 {
            let oldest = self.map.iter().min_by_key(|(_, e)| e.1).map(|(k, _)| *k).expect("cache non vide");
            if let Some((c, _)) = self.map.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(c.as_ref().map_or(64, |c| cell_bytes(c)));
            }
        }
    }
}

pub struct NodesCache {
    segment_dir: PathBuf,
    pub file_cache: FileCache,
    osm_files: HashMap<(i32, i32), Option<Arc<OsmFile>>>,
    decoded: HashSet<(i32, i32)>,
    pub graph: Graph,
    lookup_version: i16,
    /// Empreinte du profil des voies (clé du cache de cases décodées).
    signature: u64,
    pub detailed: bool,
    pub waypoint_matcher: Option<WaypointMatcher>,
    raw: Vec<u8>,
    pub first_file_access_failed: bool,
    pub first_file_access_name: Option<String>,
}

impl NodesCache {
    /// `maxmem` en octets (`memoryclass * 1 Mo`).
    pub fn new(segment_dir: PathBuf, way_ctx: &mut ExpressionContext, maxmem: i64, old: Option<NodesCache>, detailed: bool) -> Self {
        let lookup_version = way_ctx.lookup_version;
        way_ctx.set_decode_forbidden(detailed);
        let mut graph = Graph::default();
        graph.maxmem = 2 * maxmem / 3;
        Self {
            segment_dir,
            file_cache: old.map(|o| o.file_cache).unwrap_or_default(),
            osm_files: HashMap::default(),
            decoded: HashSet::default(),
            graph,
            lookup_version,
            signature: way_ctx.signature(),
            detailed,
            waypoint_matcher: None,
            raw: Vec::new(),
            first_file_access_failed: false,
            first_file_access_name: None,
        }
    }

    fn file_for_segment(&mut self, lon_degree: i32, lat_degree: i32) -> io::Result<Option<Arc<OsmFile>>> {
        let lon = lon_degree - 180 - lon_degree % 5;
        let lat = lat_degree - 90 - lat_degree % 5;
        let slon = if lon < 0 { format!("W{}", -lon) } else { format!("E{lon}") };
        let slat = if lat < 0 { format!("S{}", -lat) } else { format!("N{lat}") };
        let base = format!("{slon}_{slat}");
        if !self.file_cache.files.contains_key(&base) {
            let path = self.segment_dir.join(format!("{base}.rd5"));
            let pf = if path.exists() { Some(Arc::new(PhysicalFile::open(&path, Some(self.lookup_version))?)) } else { None };
            self.file_cache.files.insert(base.clone(), pf);
        }
        let pf = self.file_cache.files[&base].clone();
        let osmf = match pf {
            Some(pf) => Some(Arc::new(OsmFile::new(pf, lon_degree, lat_degree)?)),
            None => None,
        };
        if self.first_file_access_name.is_none() {
            self.first_file_access_name = Some(format!("{base}.rd5"));
            self.first_file_access_failed = osmf.is_none();
        }
        Ok(osmf)
    }

    /// `getSegmentFor` : décode et tisse la case qui contient la position si besoin.
    /// Renvoie faux si aucune donnée n'existe pour ce degré.
    pub fn load_segment_for(&mut self, ilon: i32, ilat: i32, way_ctx: &mut ExpressionContext) -> io::Result<bool> {
        // Hors du globe (précharge près des pôles ou de l'antiméridien) : pas de fichier, pas d'index négatif.
        if ilon < 0 || ilat < 0 {
            return Ok(false);
        }
        let key = (ilon / 1_000_000, ilat / 1_000_000);
        if !self.osm_files.contains_key(&key) {
            let f = self.file_for_segment(key.0, key.1)?;
            self.osm_files.insert(key, f);
        }
        let Some(osmf) = self.osm_files[&key].clone() else { return Ok(false) };
        if !osmf.has_data() {
            return Ok(false);
        }
        let cell = (ilon / osmf.cellsize, ilat / osmf.cellsize);
        let dynamic = self.waypoint_matcher.as_ref().is_some_and(|m| m.use_dynamic_range);
        if self.decoded.contains(&cell) && !dynamic {
            return Ok(true);
        }
        self.decoded.insert(cell);
        let want_transfer = self.waypoint_matcher.is_some();
        let key = (self.signature, cell.0, cell.1, want_transfer, self.detailed);
        let cached = self.file_cache.cells.lock().unwrap().get(&key);
        let arc = match cached {
            Some(c) => c,
            None => {
                let _ph = crate::stats::Phase::enter(crate::stats::PH_DECODE);
                let t0 = std::time::Instant::now();
                let mut fresh = DecodedCell::default();
                let decoded = osmf.decode_cell_into(cell.0, cell.1, Some(way_ctx), want_transfer, &mut self.raw, &mut fresh)?;
                crate::stats::DECODE_NS.fetch_add(t0.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                crate::stats::DECODE_CELLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let arc = decoded.then(|| Arc::new(fresh));
                self.file_cache.cells.lock().unwrap().put(key, arc.clone());
                arc
            }
        };
        if let Some(arc) = arc {
            let matcher = self.waypoint_matcher.as_mut().map(|m| m as &mut dyn LinkMatcher);
            let _ph = crate::stats::Phase::enter(crate::stats::PH_WEAVE);
            let t1 = std::time::Instant::now();
            self.graph.weave(&arc, matcher);
            crate::stats::WEAVE_NS.fetch_add(t1.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
        }
        Ok(true)
    }

    pub fn obtain_non_hollow_node(&mut self, node: NodeId, way_ctx: &mut ExpressionContext) -> io::Result<bool> {
        if !self.graph.node(node).is_hollow() {
            return Ok(true);
        }
        let (ilon, ilat) = (self.graph.node(node).ilon, self.graph.node(node).ilat);
        if !self.load_segment_for(ilon, ilat, way_ctx)? {
            return Ok(false);
        }
        Ok(!self.graph.node(node).is_hollow())
    }

    pub fn expand_hollow_link_targets(&mut self, n: NodeId, way_ctx: &mut ExpressionContext) -> io::Result<()> {
        let mut l = self.graph.node(n).firstlink;
        while let Some(li) = l {
            let t = self.graph.link(li).target(Some(n)).expect("cible");
            self.obtain_non_hollow_node(t, way_ctx)?;
            l = self.graph.link(li).next_for(Some(n));
        }
        Ok(())
    }

    pub fn has_hollow_link_targets(&self, n: NodeId) -> bool {
        self.graph.links_of(n).any(|l| {
            let t = self.graph.link(l).target(Some(n)).expect("cible");
            self.graph.node(t).is_hollow()
        })
    }

    /// `getGraphNode` : nœud creux unique pour une position.
    pub fn get_graph_node(&mut self, p: Pos) -> NodeId {
        let n = self.graph.new_hollow_node(p.ilon, p.ilat);
        match self.graph.hmap_put(n) {
            None => n,
            Some(existing) => {
                self.graph.hmap_put(existing);
                existing
            }
        }
    }

    pub fn get_start_node(&mut self, id: i64, way_ctx: &mut ExpressionContext) -> io::Result<Option<NodeId>> {
        let p = Pos::from_id(id);
        let n = self.graph.new_hollow_node(p.ilon, p.ilat);
        self.graph.hmap_put(n);
        if !self.obtain_non_hollow_node(n, way_ctx)? {
            return Ok(None);
        }
        self.expand_hollow_link_targets(n, way_ctx)?;
        Ok(Some(n))
    }

    /// `matchWaypointsToNodes`. Les points appariés sont réécrits dans `waypoints`.
    pub fn match_waypoints_to_nodes(
        &mut self,
        waypoints: &mut Vec<MatchedWaypoint>,
        max_distance: f64,
        island_pairs: &NodePairSet,
        way_ctx: &mut ExpressionContext,
    ) -> io::Result<Result<bool, String>> {
        let matcher = WaypointMatcher::new(std::mem::take(waypoints), max_distance, island_pairs.clone(), way_ctx.start_way_checker());
        self.waypoint_matcher = Some(matcher);
        let n = self.waypoint_matcher.as_ref().unwrap().waypoints.len();
        for i in 0..n {
            let wp = self.waypoint_matcher.as_ref().unwrap().waypoints[i].waypoint;
            self.preload_position(wp, 12_500, 1, false, way_ctx)?;
            let m = &self.waypoint_matcher.as_ref().unwrap().waypoints[i];
            if m.crosspoint.is_none() || m.radius > RETRY_RANGE {
                let scale = if max_distance < 0.0 { MAX_DYNAMIC_CATCHES } else { 2 };
                self.preload_position(wp, 1_000_000 / 32, scale, max_distance < 0.0, way_ctx)?;
            }
        }
        let mut list = self.waypoint_matcher.take().unwrap().waypoints;
        if self.first_file_access_failed {
            *waypoints = list;
            return Ok(Err(format!("datafile {} not found", self.first_file_access_name.clone().unwrap_or_default())));
        }
        let len = list.len();
        for i in 0..len {
            let prev_direct = len > 1 && i == len - 1 && list[i - 1].wpttype == WAYPOINT_TYPE_DIRECT;
            if list[i].crosspoint.is_none() {
                if prev_direct {
                    list[i].crosspoint = Some(list[i].waypoint);
                    list[i].wpttype = WAYPOINT_TYPE_DIRECT;
                } else {
                    *waypoints = list;
                    return Ok(Ok(false));
                }
            }
            if prev_direct {
                list[i].crosspoint = Some(list[i].waypoint);
                list[i].wpttype = WAYPOINT_TYPE_DIRECT;
            }
        }
        *waypoints = list;
        Ok(Ok(true))
    }

    fn preload_position(&mut self, n: Pos, d: i32, maxscale: i32, dynamic: bool, way_ctx: &mut ExpressionContext) -> io::Result<()> {
        self.first_file_access_failed = false;
        self.first_file_access_name = None;
        self.load_segment_for(n.ilon, n.ilat, way_ctx)?;
        if self.first_file_access_failed {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("datafile {} not found", self.first_file_access_name.clone().unwrap_or_default()),
            ));
        }
        let mut scale = 1;
        while scale < maxscale {
            for idx_lat in -scale..=scale {
                for idx_lon in -scale..=scale {
                    if idx_lon != 0 || idx_lat != 0 {
                        self.load_segment_for(n.ilon + d * idx_lon, n.ilat + d * idx_lat, way_ctx)?;
                    }
                }
            }
            if dynamic && self.waypoint_matcher.as_ref().is_some_and(|m| m.has_match(n.ilon, n.ilat)) {
                break;
            }
            scale += 1;
        }
        Ok(())
    }

    /// `getElevationType` : 3 par défaut.
    pub fn elevation_type(&self, ilon: i32, ilat: i32) -> i8 {
        self.osm_files.get(&(ilon / 1_000_000, ilat / 1_000_000)).and_then(|f| f.as_ref()).map_or(3, |f| f.elevation_type())
    }
}
