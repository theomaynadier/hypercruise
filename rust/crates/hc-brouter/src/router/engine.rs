//! Moteur de recherche (`RoutingEngine.java`), limité aux chemins qu'emprunte Hypercruise :
//! routage entre points (pas d'aller-retour, pas de point « direct » ni de recalage des points de
//! passage), alternatives (`setAlternativeIdx`), rejeu d'un tracé imposé (`forcedRawTrack`),
//! rejeu des courbes (`lab_route_curve_plan`).

// Portage ligne à ligne de RoutingEngine : structure du Java conservée pour la relecture.
#![allow(clippy::needless_range_loop, clippy::unnecessary_unwrap)]

use super::context::{NamedId, NamedNode, RoutingContext};
use super::path::{self, ElemId, Elements, Path, PathEnv, PathId, ThermalCurvePlan, create_path, create_pre_path, create_start_path};
use super::track::OsmTrack;
use crate::mapaccess::graph::{HolderId, LinkId, NodeId};
use crate::mapaccess::nodes_cache::{FileCache, NodesCache};
use crate::mapaccess::waypoint::{MatchedWaypoint, NodePairSet, Pos, WAYPOINT_TYPE_DIRECT, WAYPOINT_TYPE_MEETING};
use crate::util::sorted_heap::SortedHeap;
use rustc_hash::FxHashSet as HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const MAXNODES_ISLAND_CHECK: i32 = 500;

#[derive(Debug, Clone)]
pub enum EngineError {
    /// `IllegalArgumentException` (et autres erreurs) : message renvoyé tel quel.
    Illegal(String),
    /// Délai dépassé ou arrêt par le chien de garde ; le message est celui du Java.
    Timeout(String),
    /// `RoutingIslandException`.
    Island,
}

impl From<std::io::Error> for EngineError {
    fn from(e: std::io::Error) -> Self {
        EngineError::Illegal(e.to_string())
    }
}

type R<T> = Result<T, EngineError>;

fn illegal<T>(m: impl Into<String>) -> R<T> {
    Err(EngineError::Illegal(m.into()))
}

/// Point d'entrée du calcul (`OsmNodeNamed` des points de passage).
#[derive(Clone, Debug)]
pub struct Waypoint {
    pub ilon: i32,
    pub ilat: i32,
    pub name: String,
    pub wpttype: u8,
}

/// `RoutingParamCollector.getWayPointList` : « lon,lat|lon,lat » (ou `;`).
pub fn parse_waypoints(lonlats: &str) -> R<Vec<Waypoint>> {
    let coords: Vec<&str> = lonlats.split([';', '|']).collect();
    if coords.is_empty() || !coords[0].contains(',') {
        return illegal("we need one lat/lon point at least!");
    }
    let mut list = Vec::new();
    for (i, c) in coords.iter().enumerate() {
        let parts: Vec<&str> = c.split(',').collect();
        let lon: f64 = parts[0].trim().parse().map_err(|_| EngineError::Illegal(format!("bad lon {}", parts[0])))?;
        let lat: f64 = parts
            .get(1)
            .ok_or_else(|| EngineError::Illegal("missing lat".into()))?
            .trim()
            .parse()
            .map_err(|_| EngineError::Illegal("bad lat".into()))?;
        // `NaN` et `inf` se lisent comme des flottants valides : il faut les écarter explicitement.
        if !(-180.0..=180.0).contains(&lon) || !(-90.0..=90.0).contains(&lat) {
            return illegal(format!("coordinates out of range: {lon},{lat}"));
        }
        let mut wp = Waypoint {
            ilon: ((lon + 180.0) * 1_000_000.0 + 0.5) as i32,
            ilat: ((lat + 90.0) * 1_000_000.0 + 0.5) as i32,
            name: format!("via{i}"),
            wpttype: 1,
        };
        if let Some(t) = parts.get(2) {
            match *t {
                "d" => wp.wpttype = WAYPOINT_TYPE_DIRECT,
                "m" => wp.wpttype = WAYPOINT_TYPE_MEETING,
                "r" => wp.wpttype = 4,
                other => {
                    wp.name = other.to_string();
                    wp.wpttype = WAYPOINT_TYPE_MEETING;
                }
            }
        }
        list.push(wp);
    }
    if list[0].name.starts_with("via") {
        list[0].name = "from".into();
    }
    let n = list.len() - 1;
    if list[n].name.starts_with("via") {
        list[n].name = "to".into();
    }
    Ok(list)
}

/// Tracé brut transportable d'un moteur à l'autre (positions, altitudes, coûts).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawTrack {
    pub nodes: Vec<RawNode>,
    pub cost: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawNode {
    pub ilon: i32,
    pub ilat: i32,
    pub selev: i16,
    pub cost: i32,
}

/// Corridor de recherche : cases (en micro-degrés) à moins de ~2 rayons d'un tracé grossier.
pub struct Corridor {
    cells: HashSet<(i32, i32)>,
    csx: i32,
    csy: i32,
}

impl Corridor {
    /// `points` : (ilon, ilat) du tracé grossier ; `radius_m` : demi-largeur voulue.
    fn new(points: &[(i32, i32)], radius_m: f64) -> Self {
        let lat0 = points.first().map_or(0.0, |p| p.1 as f64 / 1e6 - 90.0);
        let csy = (radius_m / 0.11132).max(1000.0) as i32;
        let csx = (radius_m / (0.11132 * lat0.to_radians().cos().max(0.2))).max(1000.0) as i32;
        let mut cells = HashSet::default();
        let mut add = |lon: i32, lat: i32| {
            let (cx, cy) = (lon.div_euclid(csx), lat.div_euclid(csy));
            for dx in -1..=1 {
                for dy in -1..=1 {
                    cells.insert((cx + dx, cy + dy));
                }
            }
        };
        for w in points.windows(2) {
            let (a, b) = (w[0], w[1]);
            let steps = ((((b.0 - a.0).abs() / csx).max((b.1 - a.1).abs() / csy)) + 1).min(10_000);
            for i in 0..=steps {
                let t = i as f64 / steps as f64;
                add(a.0 + ((b.0 - a.0) as f64 * t) as i32, a.1 + ((b.1 - a.1) as f64 * t) as i32);
            }
        }
        if points.len() == 1 {
            add(points[0].0, points[0].1);
        }
        Self { cells, csx, csy }
    }

    #[inline]
    fn contains(&self, ilon: i32, ilat: i32) -> bool {
        self.cells.contains(&(ilon.div_euclid(self.csx), ilat.div_euclid(self.csy)))
    }
}

/// Taille de l'arène des chemins au-delà de laquelle on cherche les chemins morts.
const COMPACT_FIRST: usize = 400_000;

pub struct RoutingEngine {
    pub rc: RoutingContext,
    segment_dir: PathBuf,
    waypoints: Vec<Waypoint>,
    nodes_cache: Option<NodesCache>,
    file_cache: FileCache,
    open_set: SortedHeap<PathId>,
    paths: Vec<Path>,
    pub elems: Elements,
    island_node_pairs: NodePairSet,
    guide_track: Option<OsmTrack>,
    match_path: Option<ElemId>,
    pub air_distance_cost_factor: f64,
    pub last_air_distance_cost_factor: f64,
    node_limit: i32,
    max_running_time: u64,
    start_time: Instant,
    terminated: Arc<AtomicBool>,
    matched_waypoints: Option<Vec<MatchedWaypoint>>,
    pub forced_raw_track: Option<RawTrack>,
    pub found_track: Option<OsmTrack>,
    found_raw_track: Option<OsmTrack>,
    found_candidate_raw_track: Option<OsmTrack>,
    pub lab_detailed_tracks: Vec<Option<OsmTrack>>,
    pub lab_raw_tracks: Vec<Option<OsmTrack>>,
    lab_alternative_index: i32,
    /// Zone autorisée de la recherche (corridor autour d'un premier tracé grossier).
    corridor: Option<Corridor>,
    /// Dernier calcul « anytime » : (niveaux prévus, niveau atteint, terminé jusqu'au dernier ?).
    pub anytime_info: Option<(usize, usize, bool)>,
    /// Tampon réutilisé pour la liste des liens d'un nœud.
    link_buf: Vec<LinkId>,
    /// Taille de l'arène des chemins qui déclenche le prochain ramasse-miettes.
    compact_at: usize,
    pub alternative_idx: i32,
    pub links_processed: i64,
    pub error_message: Option<String>,
    curve_plan: Option<ThermalCurvePlan>,
}

impl RoutingEngine {
    pub fn new(rc: RoutingContext, segment_dir: PathBuf, waypoints: Vec<Waypoint>) -> Self {
        Self {
            rc,
            segment_dir,
            waypoints,
            nodes_cache: None,
            file_cache: FileCache::default(),
            open_set: SortedHeap::new(),
            paths: Vec::new(),
            elems: Elements::default(),
            island_node_pairs: NodePairSet::new(MAXNODES_ISLAND_CHECK as usize),
            guide_track: None,
            match_path: None,
            air_distance_cost_factor: 0.0,
            last_air_distance_cost_factor: 0.0,
            node_limit: 0,
            max_running_time: 0,
            start_time: Instant::now(),
            terminated: Arc::new(AtomicBool::new(false)),
            matched_waypoints: None,
            forced_raw_track: None,
            found_track: None,
            found_raw_track: None,
            found_candidate_raw_track: None,
            lab_detailed_tracks: Vec::new(),
            lab_raw_tracks: Vec::new(),
            lab_alternative_index: 0,
            corridor: None,
            anytime_info: None,
            link_buf: Vec::new(),
            compact_at: COMPACT_FIRST,
            alternative_idx: 0,
            links_processed: 0,
            error_message: None,
            curve_plan: None,
        }
    }

    /// Drapeau d'arrêt partageable (`terminate()` depuis un autre fil).
    pub fn terminate_handle(&self) -> Arc<AtomicBool> {
        self.terminated.clone()
    }

    pub fn file_cache(&self) -> FileCache {
        self.file_cache.clone()
    }

    pub fn set_file_cache(&mut self, f: FileCache) {
        self.file_cache = f;
    }

    pub fn found_candidate_raw_track(&self) -> Option<&OsmTrack> {
        self.found_candidate_raw_track.as_ref()
    }

    pub fn raw_of(&self, t: &OsmTrack) -> RawTrack {
        RawTrack {
            nodes: t
                .nodes
                .iter()
                .map(|&e| {
                    let el = self.elems.get(e);
                    RawNode { ilon: el.ilon, ilat: el.ilat, selev: el.selev, cost: el.cost }
                })
                .collect(),
            cost: t.cost,
        }
    }

    fn elapsed_ms(&self) -> u64 {
        self.start_time.elapsed().as_millis() as u64
    }

    // ---------------------------------------------------------------- doRun / doRouting

    pub fn do_run(&mut self, max_running_time: u64) {
        if self.waypoints.len() < 2 {
            self.error_message = Some("we need two lat/lon points at least!".into());
            return;
        }
        self.do_routing(max_running_time);
    }

    fn do_routing(&mut self, max_running_time: u64) {
        self.start_time = Instant::now();
        self.max_running_time = max_running_time;
        let nsections = self.waypoints.len() - 1;
        let mut ref_tracks: Vec<Option<OsmTrack>> = vec![None; nsections];
        let mut last_tracks: Vec<Option<OsmTrack>> = vec![None; nsections];
        let mut i = 0;
        let result: R<()> = (|| {
            loop {
                self.lab_alternative_index = i;
                let mut track = self.find_track_alternatives(&mut ref_tracks, &mut last_tracks)?;
                if let Some(t) = &mut track {
                    t.name = format!("brouter_{}_{i}", self.rc.profile_name);
                }
                self.lab_detailed_tracks.push(track.clone());
                self.lab_raw_tracks.push(self.found_candidate_raw_track.clone());
                let Some(track) = track else {
                    return illegal("Cannot read field \"distance\" because \"track\" is null");
                };
                if i == self.alternative_idx.clamp(0, 3) {
                    self.found_track = Some(track);
                    return Ok(());
                }
                i += 1;
            }
        })();
        if let Err(e) = result {
            self.error_message = Some(match e {
                EngineError::Illegal(m) | EngineError::Timeout(m) => m,
                EngineError::Island => "btools.router.RoutingIslandException".into(),
            });
        }
        self.nodes_cache = None;
        self.open_set.clear();
        self.paths.clear();
    }

    fn find_track_alternatives(
        &mut self,
        ref_tracks: &mut Vec<Option<OsmTrack>>,
        last_tracks: &mut Vec<Option<OsmTrack>>,
    ) -> R<Option<OsmTrack>> {
        loop {
            match self.try_find_track(ref_tracks, last_tracks) {
                Err(EngineError::Island) => {
                    if self.rc.use_dynamic_distance
                        && let Some(mw) = &self.matched_waypoints
                    {
                        for m in mw {
                            if m.name.contains("_add") {
                                self.island_node_pairs.add_temp_pair(m.node1.unwrap().id(), m.node2.unwrap().id());
                            }
                        }
                    }
                    self.island_node_pairs.freeze_temp_pairs();
                    self.matched_waypoints = None;
                }
                other => return other,
            }
        }
    }

    fn try_find_track(
        &mut self,
        ref_tracks_in: &mut Vec<Option<OsmTrack>>,
        last_tracks_in: &mut Vec<Option<OsmTrack>>,
    ) -> R<Option<OsmTrack>> {
        let mut totaltrack = OsmTrack::default();
        let n_unmatched = self.waypoints.len();
        let mut has_direct_routing = false;
        // Java remplace localement les tableaux quand leur taille change : on fait de même.
        let mut local_ref: Option<Vec<Option<OsmTrack>>> = None;
        let mut local_last: Option<Vec<Option<OsmTrack>>> = None;
        for wp in &self.waypoints {
            if wp.wpttype == WAYPOINT_TYPE_DIRECT {
                has_direct_routing = true;
            }
        }
        if self.matched_waypoints.is_none() {
            let mut mw: Vec<MatchedWaypoint> = self.waypoints[..n_unmatched]
                .iter()
                .map(|w| {
                    let mut m = MatchedWaypoint::new(Pos::new(w.ilon, w.ilat), w.name.clone());
                    m.wpttype = w.wpttype;
                    m
                })
                .collect();
            let start_size = mw.len();
            self.match_waypoints_to_nodes(&mut mw)?;
            if start_size < mw.len() {
                local_ref = Some(vec![None; mw.len() - 1]);
                local_last = Some(vec![None; mw.len() - 1]);
                has_direct_routing = true;
            }
            self.check_matched_waypoint_against_nogos(&mut mw)?;
            self.matched_waypoints = Some(mw);
            self.rc.inverse_direction = !self.rc.inverse_routing;
            self.air_distance_cost_factor = 0.0;
            let n = self.matched_waypoints.as_ref().unwrap().len();
            for i in 0..n - 1 {
                self.node_limit = MAXNODES_ISLAND_CHECK;
                let mw = self.matched_waypoints.clone().unwrap();
                if mw[i].wpttype == WAYPOINT_TYPE_DIRECT {
                    continue;
                }
                if self.rc.inverse_routing {
                    let seg = self.find_track("start-island-check", &mw[i], Some(&mw[i + 1]), None, None, false)?;
                    if seg.is_none() && self.node_limit > 0 {
                        return illegal(format!("start island detected for section {i}"));
                    }
                } else {
                    let seg = self.find_track("target-island-check", &mw[i + 1], Some(&mw[i]), None, None, false)?;
                    if seg.is_none() && self.node_limit > 0 {
                        return illegal(format!("target island detected for section {i}"));
                    }
                }
            }
            self.rc.inverse_direction = false;
            self.node_limit = 0;
        } else {
            let n = self.matched_waypoints.as_ref().unwrap().len();
            if last_tracks_in.len() < n - 1 {
                local_ref = Some(vec![None; n - 1]);
                local_last = Some(vec![None; n - 1]);
                has_direct_routing = true;
            }
        }
        self.rc.has_direct_routing = has_direct_routing;
        super::path::reset_segment_counter();
        let ref_tracks: &mut Vec<Option<OsmTrack>> = match &mut local_ref {
            Some(v) => v,
            None => ref_tracks_in,
        };
        let last_tracks: &mut Vec<Option<OsmTrack>> = match &mut local_last {
            Some(v) => v,
            None => last_tracks_in,
        };
        let mw = self.matched_waypoints.clone().unwrap();
        for i in 0..mw.len() - 1 {
            if self.rc.key_values.get("lab_initial_direction_only").map(String::as_str) == Some("1") {
                let direction = if i == 0 { self.rc.key_values.get("lab_start_direction").cloned() } else { None };
                self.rc.start_direction = direction.as_ref().map(|d| d.parse::<i32>().unwrap_or(0));
                self.rc.force_use_start_direction = direction.is_some();
            }
            if let Some(last) = &last_tracks[i] {
                let fraction: f64 = self.rc.key_values.get("lab_alt_core_fraction").map_or(Ok(1.0), |v| v.parse()).unwrap_or(1.0);
                let core = self.lab_core_reference(last, fraction)?;
                let rt = ref_tracks[i].get_or_insert_with(OsmTrack::default);
                rt.add_nodes(&self.elems, &core);
            }
            let refi = ref_tracks[i].clone();
            let seg = if self.rc.inverse_routing {
                self.rc.inverse_direction = true;
                let s = self.search_track(&mw[i + 1], &mw[i], refi.as_ref())?;
                self.rc.inverse_direction = false;
                s
            } else {
                self.search_track(&mw[i], &mw[i + 1], refi.as_ref())?
            };
            let wpt_index = if self.rc.inverse_routing { i + 1 } else { i };
            let mut seg = seg;
            if wpt_index > 0 {
                self.matched_waypoints.as_mut().unwrap()[wpt_index].index_in_track = totaltrack.nodes.len() as i32 - 1;
            }
            totaltrack.append_track(&mut self.elems, &mut seg);
            last_tracks[i] = Some(seg);
        }
        self.post_elevation_check(&mut totaltrack);
        self.recalc_track(&mut totaltrack);
        let mut mw = self.matched_waypoints.clone().unwrap();
        let last = mw.len() - 1;
        mw[last].index_in_track = totaltrack.nodes.len() as i32 - 1;
        self.matched_waypoints = Some(mw.clone());
        totaltrack.matched_waypoints = mw;
        totaltrack.process_voice_hints(&self.rc, &mut self.elems);
        totaltrack.show_time = self.rc.show_time;
        Ok(Some(totaltrack))
    }

    fn lab_core_reference(&self, track: &OsmTrack, fraction: f64) -> R<Vec<ElemId>> {
        if !(fraction > 0.0 && fraction <= 1.0) {
            return illegal("invalid lab reference fraction");
        }
        if fraction == 1.0 || track.nodes.len() < 3 {
            return Ok(track.nodes.clone());
        }
        let e = &self.elems;
        let d = |i: usize| {
            let (a, b) = (e.get(track.nodes[i]), e.get(track.nodes[i - 1]));
            a.calc_distance(b.ilon, b.ilat) as f64
        };
        let length: f64 = (1..track.nodes.len()).map(d).sum();
        let from = length * (1.0 - fraction) / 2.0;
        let to = length - from;
        let mut at = 0.0;
        let mut core = Vec::new();
        for i in 0..track.nodes.len() {
            if i > 0 {
                at += d(i);
            }
            if at >= from && at <= to {
                core.push(track.nodes[i]);
            }
        }
        Ok(core)
    }

    fn check_matched_waypoint_against_nogos(&self, mw: &mut Vec<MatchedWaypoint>) -> R<()> {
        let Some(nogos) = &self.rc.nogopoints else { return Ok(()) };
        let the_size = mw.len();
        if the_size < 2 {
            return Ok(());
        }
        let mut removed = 0;
        let mut out = Vec::new();
        let mut prev: Option<u8> = None;
        let mut prev_inside = false;
        for i in 0..the_size {
            let m = &mw[i];
            let wp = m.crosspoint.expect("crosspoint");
            let inside = nogos.iter().any(|&n| {
                let ng = &self.rc.named[n];
                ng.nogo_weight.is_nan() && (wp.calc_distance(Pos::new(ng.ilon, ng.ilat)) as f64) < ng.radius
            });
            if inside {
                let use_anyway = prev.is_none() || m.wpttype == WAYPOINT_TYPE_DIRECT || prev == Some(WAYPOINT_TYPE_DIRECT) || prev_inside;
                if !use_anyway && i == the_size - 1 {
                    return illegal("last wpt in restricted area ");
                }
                if use_anyway {
                    prev_inside = true;
                    out.push(m.clone());
                } else {
                    removed += 1;
                    prev_inside = false;
                }
            } else {
                prev_inside = false;
                out.push(m.clone());
            }
            prev = Some(m.wpttype);
        }
        if out.len() < 2 {
            return illegal("a wpt in restricted area ");
        }
        if removed > 0 {
            *mw = out;
        }
        Ok(())
    }

    fn match_waypoints_to_nodes(&mut self, mw: &mut Vec<MatchedWaypoint>) -> R<()> {
        self.reset_cache(false);
        let range = self.rc.waypoint_catching_range;
        let nc = self.nodes_cache.as_mut().unwrap();
        let mut ok = nc.match_waypoints_to_nodes(mw, range, &self.island_node_pairs, &mut self.rc.way)?.map_err(EngineError::Illegal)?;
        if !ok && self.rc.use_dynamic_distance {
            self.reset_cache(false);
            let catching = self.rc.waypoint_catching_range;
            let mut tmp: Vec<MatchedWaypoint> = mw.iter().filter(|m| m.crosspoint.is_none() || m.radius >= catching).cloned().collect();
            let nc = self.nodes_cache.as_mut().unwrap();
            ok = nc
                .match_waypoints_to_nodes(&mut tmp, -60000.0, &self.island_node_pairs, &mut self.rc.way)?
                .map_err(EngineError::Illegal)?;
            // Java travaille sur les mêmes objets : on recopie les points rappariés.
            let mut k = 0;
            for m in mw.iter_mut() {
                if m.crosspoint.is_none() || m.radius >= catching {
                    *m = tmp[k].clone();
                    k += 1;
                }
            }
        }
        if !ok {
            for m in mw.iter() {
                if m.crosspoint.is_none() {
                    return illegal(format!("{}-position not mapped in existing datafile", m.name));
                }
            }
        }
        if self.rc.use_dynamic_distance && self.rc.build_beeline_on_range {
            return illegal("add_beeline non porté");
        }
        Ok(())
    }

    fn search_track(&mut self, start: &MatchedWaypoint, end: &MatchedWaypoint, ref_track: Option<&OsmTrack>) -> R<OsmTrack> {
        let r = if start.wpttype == WAYPOINT_TYPE_DIRECT {
            illegal("routage « direct » non porté")
        } else {
            self.search_routed_track(start, end, ref_track)
        };
        self.rc.restore_nogo_list();
        r
    }

    fn search_routed_track(&mut self, start: &MatchedWaypoint, end: &MatchedWaypoint, ref_track: Option<&OsmTrack>) -> R<OsmTrack> {
        if let Some(forced) = self.forced_raw_track.clone() {
            self.guide_track = Some(self.import_raw(&forced));
            self.air_distance_cost_factor = 0.0;
            self.last_air_distance_cost_factor = 0.0;
            let r = (|| {
                let result = self.find_track("fixed-reference-replay", start, Some(end), None, None, false)?;
                let Some(result) = result else { return illegal("Reference replay unavailable") };
                self.replay_route_curves(result, start, end, None)
            })();
            self.guide_track = None;
            return r;
        }
        let mut track: Option<OsmTrack> = None;
        let mut factors = [self.rc.pass1coefficient, self.rc.pass2coefficient];
        if self.lab_alternative_index > 0 && self.rc.model.thermal_fuel_model {
            let h: f64 = self.rc.key_values.get("lab_alt_heuristic").map_or(Ok(0.0), |v| v.parse()).unwrap_or(0.0);
            if h > 0.0 {
                if h > 12.0 {
                    return illegal("lab alternative heuristic above supported laboratory range");
                }
                factors[0] = h;
            }
        }
        // Corridor : recherche grossière (heuristique renforcée) puis recherche normale restreinte autour d'elle.
        let corridor_km: f64 = self.rc.key_values.get("lab_corridor_km").and_then(|v| v.parse().ok()).unwrap_or(0.0);
        let mut corridor_used = false;
        if corridor_km > 0.0 && factors[0] > 0.0 && ref_track.is_none() {
            let coarse: f64 = self.rc.key_values.get("lab_corridor_coarse").and_then(|v| v.parse().ok()).unwrap_or(2.0);
            self.last_air_distance_cost_factor = 0.0;
            self.air_distance_cost_factor = factors[0] * coarse;
            if let Ok(Some(t)) = self.find_track("pass-coarse", start, Some(end), None, None, false) {
                let pts: Vec<(i32, i32)> = t.nodes.iter().map(|&e| (self.elems.get(e).ilon, self.elems.get(e).ilat)).collect();
                if pts.len() > 1 {
                    self.corridor = Some(Corridor::new(&pts, corridor_km * 1000.0));
                    corridor_used = true;
                }
            }
        }
        // Mode « anytime » : poids d'heuristique décroissants (ex. 2, 1,4, puis 1 × le poids normal). Chaque niveau donne un
        // tracé complet, le suivant l'améliore en s'appuyant sur lui (coupe de coût) ; au délai, on garde le meilleur.
        let levels: Vec<f64> = self
            .rc
            .key_values
            .get("lab_anytime")
            .map(|v| v.split(',').filter_map(|x| x.trim().parse::<f64>().ok()).filter(|m| *m > 1.0).collect())
            .unwrap_or_default();
        let anytime_on = !levels.is_empty() && ref_track.is_none() && factors[0] > 0.0 && factors[1] < 0.0 && corridor_km <= 0.0;
        let pass_factors: Vec<f64> = if anytime_on {
            let f0 = factors[0];
            let mut v: Vec<f64> = levels.iter().map(|m| f0 * m).collect();
            v.push(f0);
            v
        } else {
            factors.to_vec()
        };
        let tight: bool = self.rc.key_values.get("lab_anytime_tight").is_some_and(|v| v == "1");
        let mut reached = 0usize;
        for (cfi, &f) in pass_factors.iter().enumerate() {
            if cfi > 0 {
                self.last_air_distance_cost_factor = if anytime_on && tight { 0.0 } else { pass_factors[cfi - 1] };
            }
            self.air_distance_cost_factor = f;
            if f < 0.0 {
                continue;
            }
            let name = if anytime_on {
                format!("any{cfi}")
            } else if cfi == 0 {
                "pass0".to_string()
            } else {
                "pass1".to_string()
            };
            let name = name.as_str();
            let mut attempt = self.find_track(name, start, Some(end), track.as_ref(), ref_track, false);
            if corridor_used && matches!(attempt, Ok(None)) {
                // Rien dans le corridor : on relance sans restriction.
                self.corridor = None;
                corridor_used = false;
                attempt = self.find_track(name, start, Some(end), track.as_ref(), ref_track, false);
            }
            let t = match attempt {
                Ok(t) => t,
                Err(e) => {
                    // Délai dépassé à partir du deuxième niveau : le tracé déjà trouvé est le résultat.
                    let timed_out = matches!(&e, EngineError::Timeout(_));
                    if anytime_on && track.is_some() && timed_out && !self.terminated.load(Ordering::Relaxed) {
                        break;
                    }
                    if !self.terminated.load(Ordering::Relaxed)
                        && let (Some(mp), Some(tr)) = (self.match_path, &track)
                    {
                        let mut fr = self.merge_track(mp, tr);
                        fr.end_point = Some(end.clone());
                        fr.is_dirty = true;
                        self.found_raw_track = Some(fr);
                    }
                    return Err(e);
                }
            };
            let t = match (t, &track, self.match_path) {
                (None, Some(tr), Some(mp)) => Some(self.merge_track(mp, tr)),
                (t, _, _) => t,
            };
            match t {
                Some(t) => {
                    // En anytime, un niveau ne remplace jamais un tracé moins cher.
                    if !(anytime_on && track.as_ref().is_some_and(|b| b.cost <= t.cost)) {
                        track = Some(t);
                    }
                    reached = cfi + 1;
                }
                None => return illegal(format!("no track found at pass={cfi}")),
            }
        }
        self.anytime_info = anytime_on.then_some((pass_factors.len(), reached, reached == pass_factors.len()));
        self.corridor = None;
        let Some(mut track) = track else { return illegal("no track found") };
        self.found_candidate_raw_track = Some(track.clone());
        if ref_track.is_none() {
            track.end_point = Some(end.clone());
            track.is_dirty = false;
            self.found_raw_track = Some(track.clone());
        }
        self.air_distance_cost_factor = 0.0;
        self.last_air_distance_cost_factor = 0.0;
        self.guide_track = Some(track);
        self.start_time = Instant::now();
        let r = (|| {
            let tt = self.find_track("re-tracking", start, Some(end), None, ref_track, false)?;
            let Some(tt) = tt else { return illegal("error re-tracking track") };
            self.replay_route_curves(tt, start, end, ref_track)
        })();
        self.guide_track = None;
        r
    }

    fn import_raw(&mut self, raw: &RawTrack) -> OsmTrack {
        let mut t = OsmTrack::default();
        let mut last = None;
        for n in &raw.nodes {
            let e = self.elems.create(n.ilon, n.ilat, n.selev, last);
            self.elems.get_mut(e).cost = n.cost;
            last = Some(e);
            t.nodes.push(e);
        }
        t.cost = raw.cost;
        t.build_map(&self.elems);
        t
    }

    fn replay_route_curves(
        &mut self,
        detailed: OsmTrack,
        start: &MatchedWaypoint,
        end: &MatchedWaypoint,
        ref_track: Option<&OsmTrack>,
    ) -> R<OsmTrack> {
        if self.rc.inverse_routing || self.rc.key_values.get("lab_route_curve_plan").map(String::as_str) == Some("0") {
            return Ok(detailed);
        }
        if !self.rc.model.thermal_fuel_model || !self.rc.model.thermal_anticipation {
            return Ok(detailed);
        }
        let pts: Vec<(i32, i32)> = detailed.nodes.iter().map(|&e| (self.elems.get(e).ilon, self.elems.get(e).ilat)).collect();
        self.curve_plan = Some(ThermalCurvePlan::from_points(&pts, &self.rc.model).map_err(EngineError::Illegal)?);
        let previous = self.guide_track.take();
        let mut g = OsmTrack::default();
        if let Some(p) = &previous {
            g.nodes = p.nodes.clone();
            g.cost = p.cost;
        }
        self.guide_track = Some(g);
        let r = (|| {
            let result = self.find_track("route-curve-replay", start, Some(end), None, ref_track, false)?;
            let ok = result.as_ref().is_some_and(|r| r.nodes.len() == detailed.nodes.len());
            if !ok {
                return illegal("route curve replay changed guide geometry");
            }
            let result = result.unwrap();
            for i in 0..result.nodes.len() {
                if self.elems.get(result.nodes[i]).id_from_pos() != self.elems.get(detailed.nodes[i]).id_from_pos() {
                    return illegal("route curve replay changed a guide point");
                }
            }
            Ok(result)
        })();
        self.curve_plan = None;
        self.guide_track = previous;
        r
    }

    fn reset_cache(&mut self, detailed: bool) {
        let maxmem = self.rc.memoryclass as i64 * 1024 * 1024;
        let old = self.nodes_cache.take();
        let fc = old.as_ref().map(|o| o.file_cache.clone()).unwrap_or_else(|| self.file_cache.clone());
        let mut nc = NodesCache::new(self.segment_dir.clone(), &mut self.rc.way, maxmem, None, detailed);
        nc.file_cache = fc;
        self.nodes_cache = Some(nc);
        self.island_node_pairs.clear_temp_pairs();
    }

    // ---------------------------------------------------------------- recherche A*

    fn nc(&mut self) -> &mut NodesCache {
        self.nodes_cache.as_mut().expect("cache de nœuds")
    }

    fn add_link_holder(&mut self, link: LinkId, holder: PathId, source: Option<NodeId>) {
        let g = &mut self.nodes_cache.as_mut().unwrap().graph;
        let first = g.link(link).first_holder_for(source);
        if let Some(f) = first {
            self.paths[holder as usize].next_for_link = Some(f as PathId);
        }
        g.link_mut(link).set_first_holder_for(Some(holder as HolderId), source);
    }

    fn get_start_path(
        &mut self,
        n1: NodeId,
        n2: NodeId,
        mwp: &MatchedWaypoint,
        end_pos: Option<NamedId>,
        same_segment: bool,
    ) -> Option<PathId> {
        if let Some(e) = end_pos {
            self.rc.named[e].radius = 1.5;
        }
        let cp = mwp.crosspoint.expect("crosspoint");
        let wp = self.rc.add_named(NamedNode::new(cp.ilon, cp.ilat));
        let p = self.get_start_path_named(n1, n2, wp, end_pos, same_segment);
        if let (Some(p), Some(e)) = (p, end_pos)
            && self.paths[p as usize].cost >= 0
            && same_segment
            && self.rc.named[e].radius < 1.5
        {
            self.paths[p as usize].treedepth = 0;
        }
        p
    }

    fn path_env_detail(&self) -> bool {
        self.guide_track.is_some()
    }

    fn get_start_path_named(
        &mut self,
        n1: NodeId,
        n2: NodeId,
        wp: NamedId,
        end_pos: Option<NamedId>,
        same_segment: bool,
    ) -> Option<PathId> {
        self.rc.set_waypoint(wp, if same_segment { end_pos } else { None }, false);
        let detail = self.path_env_detail();
        let nc = self.nodes_cache.as_mut().unwrap();
        let start_link = nc.graph.new_link(None, Some(n1));
        let start_path = create_start_path(&nc.graph, start_link);
        self.paths.push(start_path);
        let sp = self.paths.len() as PathId - 1;
        self.add_link_holder(start_link, sp, None);
        let mut best: Option<PathId> = None;
        let mut best_link = None;
        let mut minradius = 1e10;
        let links: Vec<LinkId> = self.nodes_cache.as_ref().unwrap().graph.links_of(n1).collect();
        for link in links {
            let g = &self.nodes_cache.as_ref().unwrap().graph;
            let next = g.link(link).target(Some(n1)).unwrap();
            if g.node(next).is_hollow() || g.node(next).firstlink.is_none() || next == n1 || next != n2 {
                continue;
            }
            self.rc.named[wp].radius = 1.5;
            let env = PathEnv { ref_track: None, detail_mode: detail, prepaths: &[], curve_plan: self.curve_plan.as_ref() };
            let mut origin = self.paths[sp as usize].clone();
            let mut test = create_path(&mut self.rc, &self.nodes_cache.as_ref().unwrap().graph, &mut self.elems, &mut origin, link, &env);
            self.paths[sp as usize] = origin;
            test.airdistance = match end_pos {
                None => 0,
                Some(e) => {
                    let en = &self.rc.named[e];
                    self.nodes_cache.as_ref().unwrap().graph.node(next).calc_distance(en.ilon, en.ilat)
                }
            };
            if self.rc.named[wp].radius < minradius {
                self.paths.push(test);
                best = Some(self.paths.len() as PathId - 1);
                minradius = self.rc.named[wp].radius;
                best_link = Some(link);
            }
        }
        if let (Some(l), Some(b)) = (best_link, best) {
            self.add_link_holder(l, b, Some(n1));
        }
        if let Some(b) = best {
            self.paths[b as usize].treedepth = 1;
        }
        self.rc.unset_waypoint();
        best
    }

    fn find_track(
        &mut self,
        operation: &str,
        start: &MatchedWaypoint,
        end: Option<&MatchedWaypoint>,
        cost_cutting: Option<&OsmTrack>,
        ref_track: Option<&OsmTrack>,
        fast_partial: bool,
    ) -> R<Option<OsmTrack>> {
        let mut wpts = vec![(start.waypoint.ilon, start.waypoint.ilat)];
        if let Some(e) = end {
            wpts.push((e.waypoint.ilon, e.waypoint.ilat));
        }
        self.rc.clean_nogo_list(&wpts);
        let detailed = self.guide_track.is_some();
        self.reset_cache(detailed);
        let mode = if detailed {
            0
        } else if self.rc.consider_turn_restrictions {
            2
        } else {
            1
        };
        self.nc().graph.cleanup_mode = mode;
        self.paths.clear();
        let (t0, l0) = (Instant::now(), self.links_processed);
        let r = self.find_track_inner(operation, start, end, cost_cutting, ref_track, fast_partial);
        crate::stats::record_op(operation, t0, self.links_processed - l0);
        self.rc.restore_nogo_list();
        r
    }

    /// Ramasse-miettes de l'arène des chemins : ne garde que les chemins encore atteignables (file ouverte,
    /// bordure, chaînes de détenteurs des liens encore utilisés) et renumérote, sans changer l'ordre d'exploration.
    /// Java laisse faire son GC ; ici l'arène ne se vidait jamais (≈ 500 Mo sur un long trajet).
    fn compact_paths(&mut self, open_border: &mut [PathId]) {
        let n = self.paths.len();
        let mut live = vec![false; n];
        let mut stack: Vec<PathId> = Vec::new();
        self.open_set.for_each(|v| stack.push(v));
        stack.extend(open_border.iter().copied());
        {
            let g = &self.nodes_cache.as_ref().unwrap().graph;
            for lk in &g.links {
                if !lk.is_unused() {
                    stack.extend(lk.first_holder);
                    stack.extend(lk.reverse_holder);
                }
            }
        }
        let mut count = 0usize;
        while let Some(p) = stack.pop() {
            if live[p as usize] {
                continue;
            }
            live[p as usize] = true;
            count += 1;
            if let Some(nx) = self.paths[p as usize].next_for_link {
                stack.push(nx);
            }
        }
        // Pas la peine si peu de chemins sont morts.
        self.compact_at = (count * 3).max(COMPACT_FIRST);
        if count * 2 > n {
            return;
        }
        let mut map = vec![PathId::MAX; n];
        let mut fresh: Vec<Path> = Vec::with_capacity(count + count / 4);
        for (i, p) in std::mem::take(&mut self.paths).into_iter().enumerate() {
            if live[i] {
                map[i] = fresh.len() as PathId;
                fresh.push(p);
            }
        }
        for p in &mut fresh {
            p.next_for_link = p.next_for_link.map(|x| map[x as usize]);
        }
        let remap = |h: Option<PathId>| h.and_then(|x| (map[x as usize] != PathId::MAX).then(|| map[x as usize]));
        for lk in &mut self.nodes_cache.as_mut().unwrap().graph.links {
            lk.first_holder = remap(lk.first_holder);
            lk.reverse_holder = remap(lk.reverse_holder);
        }
        self.open_set.map_values(|v| map[v as usize]);
        for b in open_border.iter_mut() {
            *b = map[*b as usize];
        }
        self.paths = fresh;
    }

    fn add_to_open_set(&mut self, p: PathId) {
        let _ph = crate::stats::Phase::enter(crate::stats::PH_HEAP);
        let path = &self.paths[p as usize];
        if path.cost >= 0 {
            let key = path.cost.wrapping_add((path.airdistance as f64 * self.air_distance_cost_factor) as i32);
            self.open_set.add(key, p);
        }
    }

    fn find_track_inner(
        &mut self,
        operation: &str,
        start: &MatchedWaypoint,
        end: Option<&MatchedWaypoint>,
        cost_cutting: Option<&OsmTrack>,
        ref_track: Option<&OsmTrack>,
        mut fast_partial: bool,
    ) -> R<Option<OsmTrack>> {
        let verbose = self.guide_track.is_some();
        let mut max_total_cost = match &self.guide_track {
            Some(g) => g.cost.wrapping_add(5000),
            None => 1_000_000_000,
        };
        if self.guide_track.is_some() && self.rc.model.thermal_fuel_model {
            max_total_cost = 1_000_000_000;
        }
        let mut first_match_cost = 1_000_000_000;
        self.match_path = None;
        self.compact_at = COMPACT_FIRST;
        let mut nodes_visited = 0;
        let (s1, s2) = (start.node1.unwrap(), start.node2.unwrap());
        let start_node_id1 = s1.id();
        let start_node_id2 = s2.id();
        let end_node_id1 = end.map_or(-1, |e| e.node1.unwrap().id());
        let end_node_id2 = end.map_or(-1, |e| e.node2.unwrap().id());
        let start1 = self.nc().get_graph_node(s1);
        let start2 = self.nc().get_graph_node(s2);
        let mut end_pos: Option<NamedId> = None;
        let mut same_segment = false;
        if let Some(e) = end {
            let end1 = self.nc().get_graph_node(e.node1.unwrap());
            let end2 = self.nc().get_graph_node(e.node2.unwrap());
            self.nc().graph.end_node1 = Some(end1);
            self.nc().graph.end_node2 = Some(end2);
            let cp = e.crosspoint.unwrap();
            end_pos = Some(self.rc.add_named(NamedNode::new(cp.ilon, cp.ilat)));
            same_segment = (start1 == end1 && start2 == end2) || (start1 == end2 && start2 == end1);
        }
        let nc = self.nodes_cache.as_mut().unwrap();
        if !nc.obtain_non_hollow_node(start1, &mut self.rc.way)? {
            return Ok(None);
        }
        nc.expand_hollow_link_targets(start1, &mut self.rc.way)?;
        if !nc.obtain_non_hollow_node(start2, &mut self.rc.way)? {
            return Ok(None);
        }
        nc.expand_hollow_link_targets(start2, &mut self.rc.way)?;
        self.rc.start_direction_valid =
            (self.rc.force_use_start_direction || fast_partial) && self.rc.start_direction.is_some() && !self.rc.inverse_direction;
        let sp1 = self.get_start_path(start1, start2, start, end_pos, same_segment);
        let sp2 = self.get_start_path(start2, start1, start, end_pos, same_segment);
        if let Some(cc) = cost_cutting {
            if let Some(pe1) = cc.get_link(&self.elems, start_node_id1, start_node_id2) {
                let c = (self.paths[sp1.unwrap() as usize].cost - self.elems.get(pe1).cost).max(0);
                first_match_cost = first_match_cost.min(c);
            }
            if let Some(pe2) = cc.get_link(&self.elems, start_node_id2, start_node_id1) {
                let c = (self.paths[sp2.unwrap() as usize].cost - self.elems.get(pe2).cost).max(0);
                first_match_cost = first_match_cost.min(c);
            }
        }
        let (Some(sp1), Some(sp2)) = (sp1, sp2) else { return Ok(None) };
        self.open_set.clear();
        self.add_to_open_set(sp1);
        self.add_to_open_set(sp2);
        let mut open_border: Vec<PathId> = Vec::new();
        let mut memory_panic = false;
        let mut need_non_panic = false;
        let ref_ids: Option<HashSet<i64>> = ref_track.map(|t| t.node_ids());
        let guide_ids: Option<Vec<i64>> =
            self.guide_track.as_ref().map(|g| g.nodes.iter().map(|&e| self.elems.get(e).id_from_pos()).collect());
        let mut prepaths = Vec::new();
        loop {
            if self.terminated.load(Ordering::Relaxed) {
                return Err(EngineError::Timeout(format!(
                    "operation killed by thread-priority-watchdog after {} seconds",
                    self.elapsed_ms() / 1000
                )));
            }
            if self.max_running_time > 0 {
                let timeout = if self.match_path.is_none() && fast_partial { self.max_running_time / 3 } else { self.max_running_time };
                if self.elapsed_ms() > timeout {
                    return Err(EngineError::Timeout(format!("{operation} timeout after {} seconds", timeout / 1000)));
                }
            }
            if self.paths.len() >= self.compact_at {
                self.compact_paths(&mut open_border);
            }
            let popped = {
                let _ph = crate::stats::Phase::enter(crate::stats::PH_HEAP);
                self.open_set.pop_lowest()
            };
            let Some(path_id) = popped else {
                if open_border.is_empty() {
                    break;
                }
                for p in std::mem::take(&mut open_border) {
                    let path = &self.paths[p as usize];
                    let key = path.cost.wrapping_add((path.airdistance as f64 * self.air_distance_cost_factor) as i32);
                    self.open_set.add(key, p);
                }
                memory_panic = false;
                need_non_panic = true;
                continue;
            };
            if self.paths[path_id as usize].airdistance == -1 {
                continue;
            }
            let target = self.paths[path_id as usize].target_node;
            if self.nodes_cache.as_ref().unwrap().has_hollow_link_targets(target) {
                if !memory_panic {
                    let osize = self.open_set.size() as i32;
                    let g = &mut self.nodes_cache.as_mut().unwrap().graph;
                    if !g.is_in_memory_bounds(osize, false) {
                        let _ph = crate::stats::Phase::enter(crate::stats::PH_CLEANUP);
                        let tc = Instant::now();
                        crate::stats::CLEANUP_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        g.collect_outreachers();
                        while let Some(p3) = self.open_set.pop_lowest() {
                            let t3 = self.paths[p3 as usize].target_node;
                            if self.paths[p3 as usize].airdistance != -1 && self.nodes_cache.as_mut().unwrap().graph.can_escape(t3) {
                                open_border.push(p3);
                            }
                        }
                        self.nodes_cache.as_mut().unwrap().graph.clear_temp();
                        for p in std::mem::take(&mut open_border) {
                            let path = &self.paths[p as usize];
                            let key = path.cost.wrapping_add((path.airdistance as f64 * self.air_distance_cost_factor) as i32);
                            self.open_set.add(key, p);
                        }
                        crate::stats::CLEANUP_NS.fetch_add(tc.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
                        let osize = self.open_set.size() as i32;
                        if !self.nodes_cache.as_mut().unwrap().graph.is_in_memory_bounds(osize, true) {
                            if max_total_cost < 1_000_000_000 || need_non_panic || fast_partial {
                                return illegal("memory limit reached");
                            }
                            memory_panic = true;
                        }
                    }
                }
                if memory_panic {
                    open_border.push(path_id);
                    continue;
                }
            }
            need_non_panic = false;
            if fast_partial
                && self.match_path.is_some()
                && self.paths[path_id as usize].cost as i64 > 30 * first_match_cost as i64
                && !cost_cutting.is_some_and(|c| c.is_dirty)
            {
                if self.paths[path_id as usize].cost > max_total_cost / 2 && self.elapsed_ms() < self.max_running_time / 3 {
                    self.start_time = Instant::now();
                    fast_partial = false;
                } else {
                    return illegal("early exit for a close recalc");
                }
            }
            if self.node_limit > 0 {
                self.node_limit -= 1;
                if self.node_limit == 0 {
                    return Ok(None);
                }
            }
            nodes_visited += 1;
            self.links_processed += 1;
            let (current_link, source_node, current_node) = {
                let p = &self.paths[path_id as usize];
                (p.link, p.source_node, p.target_node)
            };
            let g = &self.nodes_cache.as_ref().unwrap().graph;
            if g.link(current_link).is_unused() {
                continue;
            }
            let current_node_id = g.node(current_node).id_from_pos();
            let source_node_id = source_node.map_or(0, |s| g.node(s).id_from_pos());
            if !self.paths[path_id as usize].did_enter_destination_area() {
                self.island_node_pairs.add_temp_pair(source_node_id, current_node_id);
            }
            if self.paths[path_id as usize].treedepth != 1 {
                if self.paths[path_id as usize].treedepth == 0 {
                    self.paths[path_id as usize].treedepth = 1;
                }
                if (source_node_id == end_node_id1 && current_node_id == end_node_id2)
                    || (source_node_id == end_node_id2 && current_node_id == end_node_id1)
                {
                    let mut t = self.compile_track(path_id, verbose);
                    t.showspeed = self.rc.showspeed;
                    t.show_speed_profile = self.rc.show_speed_profile;
                    return Ok(Some(t));
                }
                if let Some(cc) = cost_cutting
                    && let Some(pe) = cc.get_link(&self.elems, source_node_id, current_node_id)
                {
                    let p = &self.paths[path_id as usize];
                    let mut parentcost = p.origin_element.map_or(0, |o| self.elems.get(o).cost);
                    let c = p.cost - parentcost - self.elems.get(pe).cost;
                    if c > 0 {
                        parentcost += c;
                    }
                    if parentcost < first_match_cost {
                        first_match_cost = parentcost;
                    }
                    let cost_estimate = p.cost + p.elevation_correction() + (cc.cost - self.elems.get(pe).cost);
                    if cost_estimate <= max_total_cost {
                        let g = &self.nodes_cache.as_ref().unwrap().graph;
                        let pcl = self.paths[path_id as usize].clone();
                        self.match_path = Some(path::element_of(g, &mut self.elems, &pcl));
                    }
                    if cost_estimate < max_total_cost {
                        max_total_cost = cost_estimate;
                    }
                }
            }
            let first_link_holder = self.nodes_cache.as_ref().unwrap().graph.link(current_link).first_holder_for(source_node);
            let mut h = first_link_holder;
            while let Some(hid) = h {
                self.paths[hid as usize].airdistance = -1;
                h = self.paths[hid as usize].next_for_link;
            }
            if self.paths[path_id as usize].treedepth > 1 {
                let g = &mut self.nodes_cache.as_mut().unwrap().graph;
                let is_bidir = g.link(current_link).is_bidirectional();
                g.unlink_link(source_node.unwrap(), current_link);
                if is_bidir && g.link(current_link).first_holder_for(Some(current_node)).is_none() && !self.rc.consider_turn_restrictions {
                    g.unlink_link(current_node, current_link);
                }
            }
            let add_diff = 100;
            {
                let p = &self.paths[path_id as usize];
                if p.cost as i64 + p.airdistance as i64 > max_total_cost as i64 + add_diff {
                    continue;
                }
            }
            {
                let pc = self.paths[path_id as usize].cost;
                let dest = end_pos.map(|e| (self.rc.named[e].ilon, self.rc.named[e].ilat));
                let g = &mut self.nodes_cache.as_mut().unwrap().graph;
                g.current_max_cost = max_total_cost;
                g.current_path_cost = pc;
                g.destination = dest;
            }
            // Pré-chemins : les autres branches du carrefour.
            prepaths.clear();
            let mut links = std::mem::take(&mut self.link_buf);
            links.clear();
            links.extend(self.nodes_cache.as_ref().unwrap().graph.links_of(current_node));
            for &link in &links {
                let next = self.nodes_cache.as_ref().unwrap().graph.link(link).target(Some(current_node)).unwrap();
                if !self.nodes_cache.as_mut().unwrap().obtain_non_hollow_node(next, &mut self.rc.way)? {
                    continue;
                }
                let g = &self.nodes_cache.as_ref().unwrap().graph;
                if g.node(next).firstlink.is_none() || Some(next) == source_node {
                    continue;
                }
                let pp = create_pre_path(&mut self.rc, g, &self.paths[path_id as usize], link);
                prepaths.push(pp);
            }
            links.clear();
            links.extend(self.nodes_cache.as_ref().unwrap().graph.links_of(current_node));
            for &link in &links {
                let next = self.nodes_cache.as_ref().unwrap().graph.link(link).target(Some(current_node)).unwrap();
                if !self.nodes_cache.as_mut().unwrap().obtain_non_hollow_node(next, &mut self.rc.way)? {
                    continue;
                }
                let g = &self.nodes_cache.as_ref().unwrap().graph;
                if g.node(next).firstlink.is_none() || Some(next) == source_node {
                    continue;
                }
                let next_id = g.node(next).id_from_pos();
                if let Some(c) = &self.corridor
                    && !c.contains(g.node(next).ilon, g.node(next).ilat)
                {
                    continue;
                }
                if let Some(gids) = &guide_ids {
                    let gidx = self.paths[path_id as usize].treedepth + 1;
                    if gidx as usize >= gids.len() {
                        continue;
                    }
                    let gi = if self.rc.inverse_routing { gids.len() - 1 - gidx as usize } else { gidx as usize };
                    if next_id != gids[gi] {
                        if self.rc.turn_instruction_mode > 0 {
                            let env = PathEnv {
                                ref_track: ref_ids.as_ref(),
                                detail_mode: true,
                                prepaths: &prepaths,
                                curve_plan: self.curve_plan.as_ref(),
                            };
                            let mut origin = self.paths[path_id as usize].clone();
                            let detour = create_path(
                                &mut self.rc,
                                &self.nodes_cache.as_ref().unwrap().graph,
                                &mut self.elems,
                                &mut origin,
                                link,
                                &env,
                            );
                            self.paths[path_id as usize].my_element = origin.my_element;
                            if detour.cost >= 0 && next_id != start_node_id1 && next_id != start_node_id2 {
                                let e = path::element_of(&self.nodes_cache.as_ref().unwrap().graph, &mut self.elems, &detour);
                                self.guide_track.as_mut().unwrap().register_detour_for_id(current_node_id, e);
                            }
                        }
                        continue;
                    }
                }
                let mut best: Option<Path> = None;
                let is_final = (current_node_id == end_node_id1 || current_node_id == end_node_id2)
                    && (next_id == end_node_id1 || next_id == end_node_id2);
                let mut h = first_link_holder;
                while let Some(hid) = h {
                    if is_final {
                        let e = end_pos.unwrap();
                        self.rc.named[e].radius = 1.5;
                        self.rc.set_waypoint(e, None, true);
                    }
                    let env = PathEnv {
                        ref_track: ref_ids.as_ref(),
                        detail_mode: self.guide_track.is_some(),
                        prepaths: &prepaths,
                        curve_plan: self.curve_plan.as_ref(),
                    };
                    let mut origin = self.paths[hid as usize].clone();
                    let test =
                        create_path(&mut self.rc, &self.nodes_cache.as_ref().unwrap().graph, &mut self.elems, &mut origin, link, &env);
                    self.paths[hid as usize].my_element = origin.my_element;
                    if is_final {
                        self.rc.unset_waypoint();
                    }
                    let g = &self.nodes_cache.as_ref().unwrap().graph;
                    let same = test.source_node.map(|s| g.node(s).id_from_pos()) == Some(g.node(test.target_node).id_from_pos());
                    if test.cost >= 0 && best.as_ref().is_none_or(|b| test.cost < b.cost) && !same {
                        best = Some(test);
                    }
                    h = self.paths[hid as usize].next_for_link;
                }
                if let Some(mut bp) = best {
                    bp.airdistance = if is_final {
                        0
                    } else {
                        let e = &self.rc.named[end_pos.expect("destination")];
                        self.nodes_cache.as_ref().unwrap().graph.node(next).calc_distance(e.ilon, e.ilat)
                    };
                    let limit = if self.last_air_distance_cost_factor != 0.0 {
                        max_total_cost as f64 * self.last_air_distance_cost_factor
                    } else {
                        max_total_cost as f64
                    };
                    if is_final || (bp.cost as i64 + bp.airdistance as i64) as f64 <= limit + add_diff as f64 {
                        let _ph = crate::stats::Phase::enter(crate::stats::PH_DOMINANCE);
                        let mut dom = self.nodes_cache.as_ref().unwrap().graph.link(link).first_holder_for(Some(current_node));
                        while let Some(d) = dom {
                            let dp = &self.paths[d as usize];
                            if dp.airdistance != -1 && bp.definitly_worse_than(dp) {
                                break;
                            }
                            dom = dp.next_for_link;
                        }
                        if dom.is_none() {
                            bp.treedepth = self.paths[path_id as usize].treedepth + 1;
                            self.paths.push(bp);
                            let id = self.paths.len() as PathId - 1;
                            self.add_link_holder(link, id, Some(current_node));
                            self.add_to_open_set(id);
                        }
                    }
                }
            }
            self.link_buf = links;
        }
        let retries: i32 = self.rc.key_values.get("lab_snap_retries").map_or(Ok(5), |v| v.parse()).unwrap_or(5);
        if nodes_visited < MAXNODES_ISLAND_CHECK && self.island_node_pairs.freeze_count() < retries {
            return Err(EngineError::Island);
        }
        Ok(None)
    }

    fn compile_track(&mut self, path_id: PathId, _verbose: bool) -> OsmTrack {
        let g = &self.nodes_cache.as_ref().unwrap().graph;
        let p = self.paths[path_id as usize].clone();
        let mut element = Some(path::element_of(g, &mut self.elems, &p));
        if self.guide_track.is_some()
            && let Some(o) = self.elems.get(element.unwrap()).origin
        {
            element = Some(o);
        }
        let total_time = self.elems.get(element.unwrap()).time();
        let total_energy = self.elems.get(element.unwrap()).energy();
        let mut track = OsmTrack { cost: p.cost, energy: p.total_energy as i64, modeled_ascent: p.modeled_ascent(), ..OsmTrack::default() };
        track.thermal_accounting = p.accounting.as_deref().cloned();
        track.thermal_curve_plan_points = self.curve_plan.as_ref().map_or(0, |c| c.speed.len() as i32);
        let mut distance = 0;
        while let Some(e) = element {
            if self.guide_track.is_some() && self.elems.get(e).message.is_none() {
                self.elems.get_mut(e).message = Some(Box::default());
            }
            let next = self.elems.get(e).origin;
            if let Some(n) = next {
                let (a, b) = (self.elems.get(n), self.elems.get(e));
                if a.ilon == b.ilon && a.ilat == b.ilat {
                    element = Some(n);
                    continue;
                }
            }
            if self.rc.inverse_routing {
                let el = self.elems.get_mut(e);
                if let Some(m) = &mut el.message {
                    m.time = total_time - m.time;
                    m.energy = total_energy - m.energy;
                }
                track.nodes.push(e);
            } else {
                track.nodes.insert(0, e);
            }
            if let Some(n) = next {
                let nn = self.elems.get(n);
                distance += self.elems.get(e).calc_distance(nn.ilon, nn.ilat);
            }
            element = next;
        }
        track.distance = distance;
        if track.thermal_accounting.is_some()
            && let Some(&last) = track.nodes.last()
            && let Some(m) = &self.elems.get(last).message
            && let Some(a) = &m.thermal_accounting
        {
            track.thermal_accounting = Some(a.clone());
        }
        track.build_map(&self.elems);
        if let Some(gt) = &self.guide_track {
            track.copy_detours(gt);
        }
        track
    }

    fn merge_track(&mut self, m: ElemId, old: &OsmTrack) -> OsmTrack {
        let mut track = OsmTrack { cost: old.cost, ..OsmTrack::default() };
        let mut e = Some(m);
        while let Some(x) = e {
            track.add_node(x);
            e = self.elems.get(x).origin;
        }
        let mut last_id = 0i64;
        let id1 = self.elems.get(m).id_from_pos();
        let id0 = self.elems.get(m).origin.map_or(0, |o| self.elems.get(o).id_from_pos());
        let mut appending = false;
        for &n in &old.nodes {
            if appending {
                track.nodes.push(n);
            }
            let id = self.elems.get(n).id_from_pos();
            if id == id1 && last_id == id0 {
                appending = true;
            }
            last_id = id;
        }
        track.build_map(&self.elems);
        track
    }

    fn elevation_filter(&self, ilon: i32, ilat: i32) -> f64 {
        if let Some(nc) = &self.nodes_cache
            && nc.elevation_type(ilon, ilat) == 1
        {
            return -5.0;
        }
        -10.0
    }

    fn recalc_track(&mut self, t: &mut OsmTrack) {
        let mut totaldist = 0;
        let mut lasttime = 0.0f32;
        let mut speed_min = 9999.0f32;
        let mut direct: Vec<(usize, i32)> = Vec::new();
        let mut ascend = 0.0f64;
        let mut ehb = 0.0f64;
        let n = t.nodes.len();
        let mut ele_start = i16::MIN;
        let mut ele_end = i16::MIN;
        let ele_factor = if self.rc.inverse_routing { 0.25 } else { -0.25 };
        for i in 0..n {
            let ni = t.nodes[i];
            if self.elems.get(ni).message.is_none() {
                self.elems.get_mut(ni).message = Some(Box::default());
            }
            let (angle, dist, n_last) = if i == 0 {
                (0.0, 0, None)
            } else if i == 1 {
                let l = t.nodes[0];
                let (a, b) = (self.elems.get(l), self.elems.get(ni));
                (0.0, a.calc_distance(b.ilon, b.ilat), Some(l))
            } else {
                let (p0, p1, p2) = (self.elems.get(t.nodes[i - 2]), self.elems.get(t.nodes[i - 1]), self.elems.get(ni));
                let angle = self.rc.anglemeter.calc_angle(p0.ilon, p0.ilat, p1.ilon, p1.ilat, p2.ilon, p2.ilat);
                (angle, p1.calc_distance(p2.ilon, p2.ilat), Some(t.nodes[i - 1]))
            };
            let el = self.elems.get_mut(ni);
            let m = el.message.as_mut().unwrap();
            m.linkdist = dist;
            m.turnangle = angle as f32;
            totaldist += dist;
            let time = m.time;
            let tmptime = time - lasttime;
            if dist > 0 {
                let speed = dist as f32 / tmptime * 3.6f32;
                speed_min = speed_min.min(speed);
            }
            if tmptime == 1.0 && m.way_key_values.as_deref().is_some_and(|w| w.starts_with("direct_segment=")) {
                direct.push((i, dist));
            }
            lasttime = time;
            let ele = el.selev;
            if ele != i16::MIN {
                ele_end = ele;
            }
            if ele_start == i16::MIN {
                ele_start = ele;
            }
            if let Some(l) = n_last {
                let ele_last = self.elems.get(l).selev;
                if ele_last != i16::MIN {
                    ehb += (ele_last as i32 - ele as i32) as f64 * ele_factor;
                }
                let (lon, lat) = (self.elems.get(ni).ilon, self.elems.get(ni).ilat);
                let filter = self.elevation_filter(lon, lat);
                if ehb > 0.0 {
                    ascend += ehb;
                    ehb = 0.0;
                } else if ehb < filter {
                    ehb = filter;
                }
            }
        }
        t.ascend = ascend as i32;
        t.plain_ascend = ((ele_start as i32 - ele_end as i32) as f64 * ele_factor + 0.5) as i32;
        t.distance = totaldist;
        direct.sort_by_key(|d| d.0);
        for (key, value) in direct {
            let add_time = value as f32 / (speed_min / 3.6f32);
            let mut add_energy = 0.0f64;
            if key > 0 {
                let (a, b) = (self.elems.get(t.nodes[key - 1]), self.elems.get(t.nodes[key]));
                let incline = if a.selev == i16::MIN || b.selev == i16::MIN {
                    0.0
                } else {
                    (a.selev as f64 / 4.0 - b.selev as f64 / 4.0) / value as f64
                };
                let f_roll = self.rc.total_mass * 9.81 * (self.rc.default_c_r + incline);
                let spd = speed_min as f64 / 3.6;
                add_energy = value as f64 * (self.rc.s_c_x * spd * spd + f_roll);
            }
            for j in key..n {
                if let Some(m) = &mut self.elems.get_mut(t.nodes[j]).message {
                    m.time += add_time;
                    m.energy += add_energy as f32;
                }
            }
        }
        t.energy = self.elems.get(t.nodes[n - 1]).energy() as i64;
    }

    fn post_elevation_check(&mut self, track: &mut OsmTrack) {
        let mut last_pt: Option<ElemId> = None;
        let mut start_pt: Option<ElemId> = None;
        let mut last_elev = i16::MIN;
        let mut start_elev = i16::MIN;
        let mut end_elev;
        let mut start_idx = 0usize;
        let mut dist = 0i32;
        let size = track.nodes.len();
        let d = |e: &Elements, a: ElemId, b: ElemId| {
            let (x, y) = (e.get(a), e.get(b));
            x.calc_distance(y.ilon, y.ilat)
        };
        for idx in 0..size {
            let n = track.nodes[idx];
            let nel = self.elems.get(n).selev;
            if nel == i16::MIN && last_elev != i16::MIN && idx < size - 1 {
                if idx > 1 {
                    start_elev = self.elems.get(track.nodes[idx - 2]).selev;
                }
                if start_elev == i16::MIN {
                    start_elev = last_elev;
                }
                start_idx = idx;
                start_pt = last_pt;
                dist = 0;
                if let Some(l) = last_pt {
                    dist += d(&self.elems, n, l);
                }
            } else if nel != i16::MIN && last_elev == i16::MIN && start_elev != i16::MIN {
                end_elev = if idx + 1 < size { self.elems.get(track.nodes[idx + 1]).selev } else { i16::MIN };
                if end_elev == i16::MIN {
                    end_elev = nel;
                }
                let end_idx = idx;
                let tmp0 = track.nodes[if start_idx > 1 { start_idx - 2 } else { start_idx - 1 }];
                let mut tmp_pt = tmp0;
                let diff_elev = end_elev as i32 - start_elev as i32;
                dist += d(&self.elems, tmp_pt, start_pt.expect("point de départ"));
                dist += d(&self.elems, n, last_pt.expect("dernier point"));
                let mut dist_rest = dist;
                let mut incline = diff_elev as f64 / (dist as f64 / 100.0);
                let mut last_msg = String::new();
                let mut tmpincline = 0.0;
                let mut startincline = 0.0;
                let mut selev = self.elems.get(tmp0).selev as f64;
                let mut has_incline_tags = false;
                for i in start_idx - 1..end_idx + 1 {
                    let tmp = track.nodes[i];
                    if let Some(m) = &self.elems.get(tmp).message {
                        let msg = m.way_key_values.clone().unwrap_or_default();
                        if msg != last_msg {
                            let revers = msg.contains("reversedirection=yes");
                            if let Some(pos) = msg.find("incline=") {
                                has_incline_tags = true;
                                let mut s = &msg[pos + 8..];
                                if let Some(p) = s.find(' ') {
                                    s = &s[..p];
                                }
                                if !s.is_empty() {
                                    let mut s2 = s;
                                    if let Some(k) = s2.find('%') {
                                        s2 = &s2[..k];
                                    }
                                    if let Some(k) = s2.find('°') {
                                        s2 = &s2[..k];
                                    }
                                    tmpincline = match s2.trim().parse::<f64>() {
                                        Ok(v) => {
                                            if revers {
                                                -v
                                            } else {
                                                v
                                            }
                                        }
                                        Err(_) => 0.0,
                                    };
                                }
                            } else {
                                tmpincline = 0.0;
                            }
                            if startincline == 0.0 {
                                startincline = tmpincline;
                            } else if startincline < 0.0 && tmpincline > 0.0 {
                                let diff = end_elev as f64 - selev;
                                tmpincline = diff / (dist_rest as f64 / 100.0);
                            }
                        }
                        last_msg = msg;
                    }
                    let tmpdist = d(&self.elems, tmp, tmp_pt);
                    dist_rest -= tmpdist;
                    if has_incline_tags {
                        incline = tmpincline;
                    }
                    selev += tmpdist as f64 / 100.0 * incline;
                    let s16 = (selev as i32) as i16;
                    let el = self.elems.get_mut(tmp);
                    el.selev = s16;
                    el.message.as_mut().expect("message").ele = s16;
                    tmp_pt = tmp;
                }
                dist = 0;
            } else if nel != i16::MIN && last_elev == i16::MIN && start_idx == 0 {
                for i in 0..idx {
                    self.elems.get_mut(track.nodes[i]).selev = nel;
                }
            } else if nel == i16::MIN && idx == size - 1 {
                start_idx = idx;
                for i in start_idx..size {
                    self.elems.get_mut(track.nodes[i]).selev = last_elev;
                }
            } else if nel == i16::MIN
                && let Some(l) = last_pt
            {
                dist += d(&self.elems, n, l);
            }
            last_elev = self.elems.get(n).selev;
            last_pt = Some(n);
        }
    }
}
