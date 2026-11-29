//! Appariement des points de passage au réseau (`MatchedWaypoint`, `WaypointMatcherImpl`,
//! `OsmNodePairSet`).

use super::graph::LinkMatcher;
use crate::expressions::StartWayChecker;
use crate::util::{angle, cheap_ruler};
use std::collections::{HashMap, HashSet};

/// Position entière BRouter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Pos {
    pub ilon: i32,
    pub ilat: i32,
}

impl Pos {
    pub const fn new(ilon: i32, ilat: i32) -> Self {
        Self { ilon, ilat }
    }

    pub fn id(self) -> i64 {
        ((self.ilon as i64) << 32) | (self.ilat as i64 & 0xffff_ffff)
    }

    pub fn from_id(id: i64) -> Self {
        Self { ilon: (id >> 32) as i32, ilat: id as i32 }
    }

    /// `hashCode` d'un `OsmNode` (sert dans les noms de points appariés).
    pub fn hash_code(self) -> i32 {
        self.ilon.wrapping_add(self.ilat)
    }

    pub fn calc_distance(self, o: Pos) -> i32 {
        (cheap_ruler::distance(self.ilon, self.ilat, o.ilon, o.ilat).round()).max(1.0) as i32
    }
}

pub const WAYPOINT_TYPE_SHAPING: u8 = 1;
pub const WAYPOINT_TYPE_MEETING: u8 = 2;
pub const WAYPOINT_TYPE_DIRECT: u8 = 3;
pub const WAYPOINT_TYPE_ROUNDTRIP: u8 = 4;

#[derive(Clone, Debug)]
pub struct MatchedWaypoint {
    pub node1: Option<Pos>,
    pub node2: Option<Pos>,
    pub crosspoint: Option<Pos>,
    pub waypoint: Pos,
    pub correctedpoint: Option<Pos>,
    pub name: String,
    pub radius: f64,
    pub wpttype: u8,
    pub index_in_track: i32,
    pub direction_to_next: f64,
    pub direction_diff: f64,
    pub way_nearest: Vec<MatchedWaypoint>,
    pub has_update: bool,
}

impl MatchedWaypoint {
    pub fn new(waypoint: Pos, name: impl Into<String>) -> Self {
        Self {
            node1: None,
            node2: None,
            crosspoint: None,
            waypoint,
            correctedpoint: None,
            name: name.into(),
            radius: 0.0,
            wpttype: WAYPOINT_TYPE_SHAPING,
            index_in_track: 0,
            direction_to_next: -1.0,
            direction_diff: 361.0,
            way_nearest: Vec::new(),
            has_update: false,
        }
    }
}

/// Paires de nœuds marquées comme îlots (`OsmNodePairSet`).
#[derive(Clone, Debug)]
pub struct NodePairSet {
    temp: Vec<(i64, i64)>,
    max_temp: usize,
    pairs: HashMap<i64, Vec<i64>>,
    set: HashSet<(i64, i64)>,
    npairs: i32,
    freezecount: i32,
}

impl NodePairSet {
    pub fn new(max_temp: usize) -> Self {
        Self { temp: Vec::new(), max_temp, pairs: HashMap::new(), set: HashSet::new(), npairs: 0, freezecount: 0 }
    }

    pub fn add_temp_pair(&mut self, n1: i64, n2: i64) {
        if self.temp.len() < self.max_temp {
            self.temp.push((n1, n2));
        }
    }

    pub fn freeze_temp_pairs(&mut self) {
        self.freezecount += 1;
        for (a, b) in std::mem::take(&mut self.temp) {
            self.npairs += 1;
            if self.set.insert((a, b)) {
                self.pairs.entry(a).or_default().push(b);
            }
        }
    }

    pub fn clear_temp_pairs(&mut self) {
        self.temp.clear();
    }

    pub fn size(&self) -> i32 {
        self.npairs
    }

    pub fn temp_size(&self) -> usize {
        self.temp.len()
    }

    pub fn freeze_count(&self) -> i32 {
        self.freezecount
    }

    pub fn has_pair(&self, n1: i64, n2: i64) -> bool {
        self.set.contains(&(n1, n2)) || self.set.contains(&(n2, n1))
    }
}

const MAX_POINTS: usize = 5;

/// `WaypointMatcherImpl` : nourri par le décodeur avec la géométrie des voies autorisées.
pub struct WaypointMatcher {
    pub waypoints: Vec<MatchedWaypoint>,
    island_pairs: NodePairSet,
    start_way: StartWayChecker,
    lon_start: i32,
    lat_start: i32,
    lon_target: i32,
    lat_target: i32,
    any_update: bool,
    lon_last: i32,
    lat_last: i32,
    use_as_start_way: bool,
    max_distance: f64,
    pub use_dynamic_range: bool,
}

impl WaypointMatcher {
    pub fn new(mut waypoints: Vec<MatchedWaypoint>, mut max_distance: f64, island_pairs: NodePairSet, start_way: StartWayChecker) -> Self {
        let mut use_dynamic_range = false;
        if max_distance < 0.0 {
            max_distance = -max_distance;
            use_dynamic_range = true;
        }
        for i in 0..waypoints.len() {
            waypoints[i].radius = max_distance;
            if i > 0 && waypoints[i].direction_to_next == -1.0 {
                let (a, b) = (waypoints[i - 1].waypoint, waypoints[i].waypoint);
                waypoints[i - 1].direction_to_next = angle::get_direction(a.ilon, a.ilat, b.ilon, b.ilat);
            }
        }
        let n = waypoints.len();
        if n >= 1 {
            if n < 2 {
                waypoints[n - 1].direction_to_next = -1.0;
            } else {
                let (a, b) = (waypoints[n - 1].waypoint, waypoints[n - 2].waypoint);
                waypoints[n - 1].direction_to_next = angle::get_direction(a.ilon, a.ilat, b.ilon, b.ilat);
            }
        }
        Self {
            waypoints,
            island_pairs,
            start_way,
            lon_start: 0,
            lat_start: 0,
            lon_target: 0,
            lat_target: 0,
            any_update: false,
            lon_last: 0,
            lat_last: 0,
            use_as_start_way: true,
            max_distance,
            use_dynamic_range,
        }
    }

    fn check_segment(&mut self, lon1: i32, lat1: i32, lon2: i32, lat2: i32) {
        let [dlon2m, dlat2m] = cheap_ruler::lon_lat_to_meter_scales((lat1 + lat2) >> 1);
        let dx = (lon2 - lon1) as f64 * dlon2m;
        let dy = (lat2 - lat1) as f64 * dlat2m;
        let d = (dy * dy + dx * dx).sqrt();
        if d == 0.0 {
            return;
        }
        for i in 0..self.waypoints.len() {
            if !self.use_as_start_way && i == 0 {
                continue;
            }
            let prev_direct = i == 0 || self.waypoints[i - 1].wpttype == WAYPOINT_TYPE_DIRECT;
            let mwp = &mut self.waypoints[i];
            if mwp.wpttype == WAYPOINT_TYPE_DIRECT && prev_direct {
                if mwp.crosspoint.is_none() {
                    mwp.crosspoint = Some(mwp.waypoint);
                    mwp.has_update = true;
                    self.any_update = true;
                }
                continue;
            }
            let wp = mwp.waypoint;
            let x1 = (lon1 - wp.ilon) as f64 * dlon2m;
            let y1 = (lat1 - wp.ilat) as f64 * dlat2m;
            let x2 = (lon2 - wp.ilon) as f64 * dlon2m;
            let y2 = (lat2 - wp.ilat) as f64 * dlat2m;
            let r12 = x1 * x1 + y1 * y1;
            let r22 = x2 * x2 + y2 * y2;
            let mut radius = (if r12 < r22 { y1 * dx - x1 * dy } else { y2 * dx - x2 * dy }).abs() / d;
            if radius <= mwp.radius {
                let mut s1 = x1 * dx + y1 * dy;
                let mut s2 = x2 * dx + y2 * dy;
                if s1 < 0.0 {
                    s1 = -s1;
                    s2 = -s2;
                }
                if s2 > 0.0 {
                    radius = (if s1 < s2 { r12 } else { r22 }).sqrt();
                    if radius > mwp.radius {
                        continue;
                    }
                }
                mwp.radius = radius;
                mwp.has_update = true;
                self.any_update = true;
                let cp = mwp.crosspoint.get_or_insert_default();
                if s2 < 0.0 {
                    let wayfraction = -s2 / (d * d);
                    let xm = x2 - wayfraction * dx;
                    let ym = y2 - wayfraction * dy;
                    cp.ilon = (xm / dlon2m + wp.ilon as f64) as i32;
                    cp.ilat = (ym / dlat2m + wp.ilat as f64) as i32;
                } else if s1 > s2 {
                    *cp = Pos::new(lon2, lat2);
                } else {
                    *cp = Pos::new(lon1, lat1);
                }
            }
        }
    }

    pub fn has_match(&self, lon: i32, lat: i32) -> bool {
        self.waypoints
            .iter()
            .any(|m| m.waypoint.ilon == lon && m.waypoint.ilat == lat && (m.radius < self.max_distance || m.crosspoint.is_some()))
    }

    fn update_way_list(ways: &mut Vec<MatchedWaypoint>, mw: MatchedWaypoint) {
        ways.push(mw);
        ways.sort_by(|a, b| a.radius.total_cmp(&b.radius).then(a.direction_diff.total_cmp(&b.direction_diff)));
        if ways.len() > MAX_POINTS {
            ways.remove(MAX_POINTS);
        }
    }
}

impl LinkMatcher for WaypointMatcher {
    fn start(&mut self, ilon_start: i32, ilat_start: i32, ilon_target: i32, ilat_target: i32, use_as_start_way: bool) -> bool {
        if self.island_pairs.size() > 0 {
            let n1 = Pos::new(ilon_start, ilat_start).id();
            let n2 = Pos::new(ilon_target, ilat_target).id();
            if self.island_pairs.has_pair(n1, n2) {
                return false;
            }
        }
        self.lon_start = ilon_start;
        self.lon_last = ilon_start;
        self.lat_start = ilat_start;
        self.lat_last = ilat_start;
        self.lon_target = ilon_target;
        self.lat_target = ilat_target;
        self.any_update = false;
        self.use_as_start_way = use_as_start_way;
        true
    }

    fn transfer_node(&mut self, ilon: i32, ilat: i32) {
        self.check_segment(self.lon_last, self.lat_last, ilon, ilat);
        self.lon_last = ilon;
        self.lat_last = ilat;
    }

    fn end(&mut self) {
        self.check_segment(self.lon_last, self.lat_last, self.lon_target, self.lat_target);
        if !self.any_update {
            return;
        }
        let (s, t) = (Pos::new(self.lon_start, self.lat_start), Pos::new(self.lon_target, self.lat_target));
        for mwp in &mut self.waypoints {
            if !mwp.has_update {
                continue;
            }
            mwp.has_update = false;
            let cp = mwp.crosspoint.expect("crosspoint après mise à jour");
            for (a, b, tag) in [(s, t, "_w_"), (t, s, "_w2_")] {
                let angle = angle::get_direction(a.ilon, a.ilat, b.ilon, b.ilat);
                let diff = angle::difference_from_direction(mwp.direction_to_next, angle);
                let mut mw = MatchedWaypoint::new(mwp.waypoint, format!("{}{tag}{}", mwp.name, cp.hash_code()));
                mw.crosspoint = Some(cp);
                mw.node1 = Some(a);
                mw.node2 = Some(b);
                mw.radius = mwp.radius;
                mw.direction_diff = diff;
                mw.direction_to_next = mwp.direction_to_next;
                Self::update_way_list(&mut mwp.way_nearest, mw);
            }
            let way = &mwp.way_nearest[0];
            mwp.crosspoint = way.crosspoint;
            mwp.node1 = way.node1;
            mwp.node2 = way.node2;
            mwp.direction_diff = way.direction_diff;
            mwp.radius = way.radius;
        }
    }

    fn check_start_way(&mut self, way_tags: Option<&[u8]>) -> bool {
        self.start_way.check(way_tags)
    }
}
