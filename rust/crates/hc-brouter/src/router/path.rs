//! Chemins de l'A* (`OsmPath.java` + `KinematicPath.java`, `KinematicPrePath.java`,
//! `OsmPathElement.java`, `ThermalCurvePlan.java`).
//!
//! Seul le modèle cinématique est porté : les deux profils d'Hypercruise l'utilisent.

use super::context::RoutingContext;
use super::message::{MessageData, ThermalAccounting};
use super::model::{KinematicModel, advance_elevation_lag, braking_envelope, curve_speed};
use crate::mapaccess::graph::{Graph, LinkId, NodeId, TransferNode, decode_geometry, decode_geometry_into, is_turn_forbidden};
use crate::util::angle::CheapAngleMeter;
use crate::util::cheap_ruler;
use rustc_hash::{FxHashMap as HashMap, FxHashSet as HashSet};

pub type ElemId = u32;
pub type PathId = u32;

/// `OsmPathElement` : maillon d'un tracé, chaîné vers l'origine.
#[derive(Clone, Debug)]
pub struct PathElement {
    pub ilon: i32,
    pub ilat: i32,
    pub selev: i16,
    pub message: Option<Box<MessageData>>,
    pub cost: i32,
    pub origin: Option<ElemId>,
}

impl PathElement {
    pub fn id_from_pos(&self) -> i64 {
        ((self.ilon as i64) << 32) | (self.ilat as i64 & 0xffff_ffff)
    }

    pub fn calc_distance(&self, ilon: i32, ilat: i32) -> i32 {
        (cheap_ruler::distance(self.ilon, self.ilat, ilon, ilat).round()).max(1.0) as i32
    }

    pub fn time(&self) -> f32 {
        self.message.as_ref().map_or(0.0, |m| m.time)
    }

    pub fn energy(&self) -> f32 {
        self.message.as_ref().map_or(0.0, |m| m.energy)
    }
}

#[derive(Default, Clone, Debug)]
pub struct Elements {
    pub list: Vec<PathElement>,
}

impl Elements {
    pub fn create(&mut self, ilon: i32, ilat: i32, selev: i16, origin: Option<ElemId>) -> ElemId {
        self.list.push(PathElement { ilon, ilat, selev, message: None, cost: 0, origin });
        self.list.len() as ElemId - 1
    }

    #[inline]
    pub fn get(&self, e: ElemId) -> &PathElement {
        &self.list[e as usize]
    }

    #[inline]
    pub fn get_mut(&mut self, e: ElemId) -> &mut PathElement {
        &mut self.list[e as usize]
    }
}

const PATH_START_BIT: i32 = 1;
const CAN_LEAVE_DESTINATION_BIT: i32 = 2;
const IS_ON_DESTINATION_BIT: i32 = 4;
const HAD_DESTINATION_START_BIT: i32 = 8;

/// `KinematicPath` (avec les champs d'`OsmPath`).
#[derive(Clone, Debug)]
pub struct Path {
    pub cost: i32,
    pub selev: i16,
    pub airdistance: i32,
    pub source_node: Option<NodeId>,
    pub target_node: NodeId,
    pub link: LinkId,
    pub origin_element: Option<ElemId>,
    pub my_element: Option<ElemId>,
    pub next_for_link: Option<PathId>,
    pub treedepth: i32,
    pub origin_lon: i32,
    pub origin_lat: i32,
    pub last_classifier: f32,
    pub last_initial_cost: f32,
    pub priorityclassifier: i32,
    pub bitfield: i32,
    pub message: Option<Box<MessageData>>,
    // KinematicPath
    pub last_section_distance: f64,
    pub elevation_lag: f64,
    pub curve_plan_index: i32,
    pub ekin: f64,
    pub total_time: f64,
    pub total_energy: f64,
    pub modeled_ascent: f64,
    pub thermal_metrics: bool,
    pub accounting: Option<Box<ThermalAccounting>>,
    pub meters_since_signal: f64,
    pub floating_angle_left: f32,
    pub floating_angle_right: f32,
}

impl Path {
    fn blank(target_node: NodeId, link: LinkId) -> Self {
        Self {
            cost: 0,
            selev: 0,
            airdistance: 0,
            source_node: None,
            target_node,
            link,
            origin_element: None,
            my_element: None,
            next_for_link: None,
            treedepth: 0,
            origin_lon: 0,
            origin_lat: 0,
            last_classifier: 0.0,
            last_initial_cost: 0.0,
            priorityclassifier: 0,
            bitfield: PATH_START_BIT,
            message: None,
            last_section_distance: 0.0,
            elevation_lag: 0.0,
            curve_plan_index: 0,
            ekin: 0.0,
            total_time: 0.0,
            total_energy: 0.0,
            modeled_ascent: 0.0,
            thermal_metrics: false,
            accounting: None,
            meters_since_signal: f64::INFINITY,
            floating_angle_left: 0.0,
            floating_angle_right: 0.0,
        }
    }

    fn get_bit(&self, mask: i32) -> bool {
        self.bitfield & mask != 0
    }

    fn set_bit(&mut self, mask: i32, bit: bool) {
        if self.get_bit(mask) != bit {
            self.bitfield ^= mask;
        }
    }

    pub fn did_enter_destination_area(&self) -> bool {
        !self.get_bit(HAD_DESTINATION_START_BIT) && self.get_bit(IS_ON_DESTINATION_BIT)
    }

    pub fn definitly_worse_than(&self, p: &Path) -> bool {
        self.cost > p.cost + 100
    }

    pub fn elevation_correction(&self) -> i32 {
        0
    }

    pub fn modeled_ascent(&self) -> f64 {
        if self.thermal_metrics { self.modeled_ascent } else { f64::NAN }
    }

    fn reset_state(&mut self) {
        self.last_section_distance = 0.0;
        self.ekin = 0.0;
        self.total_time = 0.0;
        self.total_energy = 0.0;
        self.modeled_ascent = 0.0;
        self.elevation_lag = 0.0;
        self.curve_plan_index = 0;
        self.accounting = None;
        self.meters_since_signal = f64::INFINITY;
        self.floating_angle_left = 0.0;
        self.floating_angle_right = 0.0;
    }

    fn cut_ekin(&mut self, weight: f64, speed: f64) {
        let e = 0.5 * weight * speed * speed;
        if self.ekin > e {
            if let Some(a) = &mut self.accounting {
                a.clipped_kinetic_joules += self.ekin - e;
            }
            self.ekin = e;
        }
    }
}

/// `OsmPathElement.create(path)`.
pub fn element_of(g: &Graph, elems: &mut Elements, p: &Path) -> ElemId {
    let n = g.node(p.target_node);
    let e = elems.create(n.ilon, n.ilat, n.selev, p.origin_element);
    let el = elems.get_mut(e);
    el.cost = p.cost;
    el.message = p.message.clone();
    e
}

/// `ThermalCurvePlan` : vitesses de courbe et de freinage précalculées sur un tracé imposé.
#[derive(Clone, Debug)]
pub struct ThermalCurvePlan {
    pub speed: Vec<f64>,
    positions: HashMap<i64, Vec<i32>>,
}

impl ThermalCurvePlan {
    pub fn from_points(points: &[(i32, i32)], model: &KinematicModel) -> Result<Self, String> {
        let n = points.len();
        if n < 2 {
            return Err("curve plan requires a complete geometry".into());
        }
        let mut speed = vec![model.vmax; n];
        let mut distance = vec![0.0; n];
        let mut positions: HashMap<i64, Vec<i32>> = HashMap::default();
        let mut meter = CheapAngleMeter::default();
        let dist = |a: (i32, i32), b: (i32, i32)| (cheap_ruler::distance(a.0, a.1, b.0, b.1).round()).max(1.0) as i32;
        for i in 0..n {
            let p = points[i];
            positions.entry(((p.0 as i64) << 32) | (p.1 as i64 & 0xffff_ffff)).or_default().push(i as i32);
            if i > 0 {
                distance[i] = distance[i - 1] + dist(p, points[i - 1]) as f64;
            }
            if i > 0 && i < n - 1 {
                let (b, a) = (points[i - 1], points[i + 1]);
                let angle = meter.calc_angle(b.0, b.1, p.0, p.1, a.0, a.1);
                speed[i] = speed[i].min(curve_speed(model, dist(p, b) as f64, dist(a, p) as f64, angle));
            }
        }
        braking_envelope(&distance, &mut speed, model.thermal_braking);
        Ok(Self { speed, positions })
    }

    pub fn index(&self, lon: i32, lat: i32, minimum: i32) -> i32 {
        let Some(c) = self.positions.get(&(((lon as i64) << 32) | (lat as i64 & 0xffff_ffff))) else { return -1 };
        let i = match c.binary_search(&minimum) {
            Ok(i) => i,
            Err(i) => i,
        };
        if i < c.len() { c[i] } else { -1 }
    }
}

/// `KinematicPrePath` : ce qu'on sait des autres branches du carrefour.
#[derive(Clone, Copy, Debug)]
pub struct PrePath {
    pub angle: f64,
    pub priorityclassifier: i32,
    pub classifiermask: i32,
}

const BEELINE_DESCRIPTION: [u8; 3] = [0, 1, 0];

pub fn create_pre_path(rc: &mut RoutingContext, g: &Graph, origin: &Path, link: LinkId) -> PrePath {
    let _ph = crate::stats::Phase::enter(crate::stats::PH_PRE_PATH);
    let lk = g.link(link);
    let source = origin.target_node;
    let target = lk.target(Some(source)).expect("cible");
    let fallback;
    let description: &[u8] = match &lk.description {
        Some(d) => d,
        None => {
            fallback = g.node_link_description(target).cloned();
            fallback.as_deref().unwrap_or(&BEELINE_DESCRIPTION)
        }
    };
    let (lon0, lat0) = (origin.origin_lon, origin.origin_lat);
    let s = g.node(source);
    let (lon1, lat1) = (s.ilon, s.ilat);
    let is_reverse = lk.is_reverse(Some(source));
    rc.way.evaluate(rc.inverse_direction ^ is_reverse, description);
    let t = g.node(target);
    let transfer = g.link_geometry(link).map(|geo| decode_geometry(geo, (s.ilon, s.ilat, s.selev), (t.ilon, t.ilat, t.selev), is_reverse));
    let (lon2, lat2) = match transfer.as_ref().and_then(|v| v.first()) {
        Some(tn) => (tn.ilon, tn.ilat),
        None => (t.ilon, t.ilat),
    };
    let _dist = rc.calc_distance(lon1, lat1, lon2, lat2);
    let angle = rc.anglemeter.calc_angle(lon0, lat0, lon1, lat1, lon2, lat2);
    use crate::expressions::way_var;
    PrePath {
        angle,
        priorityclassifier: rc.way.var(way_var::PRIORITYCLASSIFIER) as i32,
        classifiermask: rc.way.var(way_var::CLASSIFIERMASK) as i32,
    }
}

/// `createPath(link)` : chemin de départ (lien sans source).
pub fn create_start_path(g: &Graph, link: LinkId) -> Path {
    let target = g.link(link).target(None).expect("cible");
    let mut p = Path::blank(target, link);
    p.selev = g.node(target).selev;
    p.origin_lon = -1;
    p.origin_lat = -1;
    p
}

/// État de la géométrie du lien en cours (champs transitoires de `KinematicPath`). Les tableaux sont
/// des tampons réutilisés d'un lien à l'autre (aucune allocation par lien une fois chauffés).
pub struct LinkState {
    section_distance: Vec<f64>,
    valid_way_elevation: bool,
    vertex_speed: Vec<f64>,
    has_vertex_speed: bool,
    section_curve_indices: Vec<i32>,
    has_curve_indices: bool,
    section_end_speed: f64,
    structure_way: bool,
    structure_counted: bool,
    raw_height: Vec<f64>,
    has_raw_height: bool,
    lons: Vec<i32>,
    lats: Vec<i32>,
    position: Vec<f64>,
    heights: Vec<f64>,
}

impl Default for LinkState {
    fn default() -> Self {
        Self {
            section_distance: Vec::new(),
            valid_way_elevation: false,
            vertex_speed: Vec::new(),
            has_vertex_speed: false,
            section_curve_indices: Vec::new(),
            has_curve_indices: false,
            section_end_speed: f64::INFINITY,
            structure_way: false,
            structure_counted: false,
            raw_height: Vec::new(),
            has_raw_height: false,
            lons: Vec::new(),
            lats: Vec::new(),
            position: Vec::new(),
            heights: Vec::new(),
        }
    }
}

impl LinkState {
    /// Remet les indicateurs à zéro en gardant la capacité des tableaux.
    fn reset(&mut self) {
        self.valid_way_elevation = false;
        self.has_vertex_speed = false;
        self.has_curve_indices = false;
        self.section_end_speed = f64::INFINITY;
        self.structure_way = false;
        self.structure_counted = false;
        self.has_raw_height = false;
    }
}

/// Tampons de calcul d'un chemin, portés par le contexte de routage.
#[derive(Default)]
pub struct PathScratch {
    ls: LinkState,
    transfer: Vec<TransferNode>,
}

/// Ce que le moteur fournit au calcul d'un chemin.
pub struct PathEnv<'a> {
    pub ref_track: Option<&'a HashSet<i64>>,
    pub detail_mode: bool,
    pub prepaths: &'a [PrePath],
    pub curve_plan: Option<&'a ThermalCurvePlan>,
}

static SEG: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

/// `OsmPath.seg = 1` (compteur des segments « directs », global comme en Java).
pub fn reset_segment_counter() {
    SEG.store(1, std::sync::atomic::Ordering::Relaxed);
}

/// `createPath(origin, link, refTrack, detailMode)`.
pub fn create_path(rc: &mut RoutingContext, g: &Graph, elems: &mut Elements, origin: &mut Path, link: LinkId, env: &PathEnv) -> Path {
    crate::stats::CREATE_PATH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let _ph = crate::stats::Phase::enter(crate::stats::PH_CREATE_PATH);
    if origin.my_element.is_none() {
        origin.my_element = Some(element_of(g, elems, origin));
    }
    let source = origin.target_node;
    let target = g.link(link).target(Some(source)).expect("cible");
    let mut p = Path::blank(target, link);
    p.origin_element = origin.my_element;
    p.source_node = Some(source);
    p.cost = origin.cost;
    p.last_classifier = origin.last_classifier;
    p.last_initial_cost = origin.last_initial_cost;
    p.bitfield = origin.bitfield;
    p.priorityclassifier = origin.priorityclassifier;
    // KinematicPath.init(orig)
    p.last_section_distance = origin.last_section_distance;
    p.ekin = origin.ekin;
    p.total_time = origin.total_time;
    p.total_energy = origin.total_energy;
    p.modeled_ascent = origin.modeled_ascent;
    p.elevation_lag = origin.elevation_lag;
    p.curve_plan_index = origin.curve_plan_index;
    p.thermal_metrics = origin.thermal_metrics;
    p.accounting = origin.accounting.clone();
    p.meters_since_signal = origin.meters_since_signal;
    p.floating_angle_left = origin.floating_angle_left;
    p.floating_angle_right = origin.floating_angle_right;
    let mut sc = std::mem::take(&mut rc.scratch);
    add_additional_penalty(&mut p, rc, g, elems, origin, link, env, &mut sc);
    rc.scratch = sc;
    p
}

fn interpolate_ele(e1: i16, e2: i16, fraction: f64) -> i16 {
    if e1 == i16::MIN || e2 == i16::MIN {
        return i16::MIN;
    }
    ((e1 as f64 * (1.0 - fraction) + e2 as f64 * fraction) as i32) as i16
}

#[allow(clippy::too_many_arguments)]
fn add_additional_penalty(
    p: &mut Path,
    rc: &mut RoutingContext,
    g: &Graph,
    elems: &mut Elements,
    origin: &Path,
    link: LinkId,
    env: &PathEnv,
    sc: &mut PathScratch,
) {
    let PathScratch { ls, transfer } = sc;
    let lk = g.link(link);
    let source = p.source_node.expect("source");
    let Some(description) = lk.description.clone() else {
        let s = g.node(source);
        let t = g.node(p.target_node);
        let seg = SEG.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        p.message = Some(Box::new(MessageData {
            turnangle: 0.0,
            time: 1.0,
            energy: 0.0,
            priorityclassifier: 0,
            classifiermask: 0,
            lon: t.ilon,
            lat: t.ilat,
            ele: i16::MIN,
            linkdist: s.calc_distance(t.ilon, t.ilat),
            way_key_values: Some(format!("direct_segment={seg}")),
            ..MessageData::default()
        }));
        return;
    };
    let record_transfer_nodes = env.detail_mode;
    rc.nogo_cost = 0.0;
    let mut lon0 = origin.origin_lon;
    let mut lat0 = origin.origin_lat;
    let sn = g.node(source);
    let tn = g.node(p.target_node);
    let (mut lon1, mut lat1) = (sn.ilon, sn.ilat);
    let mut ele1 = origin.selev;
    let mut linkdisttotal = 0;
    p.message = if env.detail_mode { Some(Box::default()) } else { None };
    let is_reverse = lk.is_reverse(Some(source));
    rc.way.evaluate(rc.inverse_direction ^ is_reverse, &description);
    use crate::expressions::way_var;
    let costfactor = rc.way.var(way_var::COSTFACTOR);
    let is_traffic_backbone = p.cost == 0 && rc.way.var(way_var::ISTRAFFICBACKBONE) > 0.0;
    let lastpriorityclassifier = p.priorityclassifier;
    p.priorityclassifier = rc.way.var(way_var::PRIORITYCLASSIFIER) as i32;
    let new_classifier = rc.way.var(way_var::INITIALCLASSIFIER);
    let new_initial_cost = rc.way.var(way_var::INITIALCOST);
    let classifier_diff = new_classifier - p.last_classifier;
    if new_classifier != 0.0 && p.last_classifier != 0.0 && (classifier_diff as f64 > 0.0005 || (classifier_diff as f64) < -0.0005) {
        let initialcost = if rc.inverse_direction { p.last_initial_cost } else { new_initial_cost };
        if initialcost as f64 >= 1_000_000.0 {
            p.cost = -1;
            return;
        }
        let iicost = initialcost as i32;
        if let Some(m) = &mut p.message {
            m.linkinitcost += iicost;
        }
        p.cost += iicost;
    }
    p.last_classifier = new_classifier;
    p.last_initial_cost = new_initial_cost;
    let classifiermask = rc.way.var(way_var::CLASSIFIERMASK) as i32;
    let new_destination = classifiermask & 64 != 0;
    let old_destination = p.get_bit(IS_ON_DESTINATION_BIT);
    if p.get_bit(PATH_START_BIT) {
        p.set_bit(PATH_START_BIT, false);
        p.set_bit(CAN_LEAVE_DESTINATION_BIT, new_destination);
        p.set_bit(HAD_DESTINATION_START_BIT, new_destination);
    } else if old_destination && !new_destination {
        if p.get_bit(CAN_LEAVE_DESTINATION_BIT) {
            p.set_bit(CAN_LEAVE_DESTINATION_BIT, false);
        } else {
            p.cost = -1;
            return;
        }
    }
    p.set_bit(IS_ON_DESTINATION_BIT, new_destination);

    match g.link_geometry(link) {
        Some(geo) => decode_geometry_into(transfer, geo, (sn.ilon, sn.ilat, sn.selev), (tn.ilon, tn.ilat, tn.selev), is_reverse),
        None => transfer.clear(),
    }
    let transfer: &[TransferNode] = transfer;
    // Copie du modèle : seul le cache de `getBreakingSpeed` y est modifiable, sans effet sur les valeurs.
    let km = rc.model.clone();
    prepare_way_geometry(p, rc, g, &km, transfer, lon1, lat1, ele1, ls, env);
    let mut ti = 0usize;
    let mut nsection = 0usize;
    loop {
        p.origin_lon = lon1;
        p.origin_lat = lat1;
        let (lon2, lat2, origin_ele2) = match transfer.get(ti) {
            None => (tn.ilon, tn.ilat, tn.selev),
            Some(t) => (t.ilon, t.ilat, t.selev),
        };
        let at_target = ti >= transfer.len();
        let mut ele2 = origin_ele2;
        let mut is_startpoint = lon0 == -1 && lat0 == -1;
        if nsection == 0 && rc.consider_turn_restrictions && !env.detail_mode && !is_startpoint {
            let bike = rc.bike_mode || rc.foot_mode;
            let forbidden = if rc.inverse_direction {
                is_turn_forbidden(&sn.restrictions, lon2, lat2, lon0, lat0, bike, rc.car_mode)
            } else {
                is_turn_forbidden(&sn.restrictions, lon0, lat0, lon2, lat2, bike, rc.car_mode)
            };
            if forbidden {
                p.cost = -1;
                return;
            }
        }
        if let Some(m) = &p.message
            && m.way_key_values.is_some()
        {
            let m = p.message.take().unwrap();
            if let Some(oe) = p.origin_element {
                elems.get_mut(oe).message = Some(m);
            }
            p.message = Some(Box::default());
        }
        let mut dist = rc.calc_distance(lon1, lat1, lon2, lat2);
        let mut stop_at_endpoint = false;
        if rc.shortestmatch {
            if rc.is_endpoint {
                stop_at_endpoint = true;
                ele2 = interpolate_ele(ele1, ele2, rc.wayfraction);
            } else {
                p.cost = 0;
                p.reset_state();
                lon0 = -1;
                lat0 = -1;
                is_startpoint = true;
                if record_transfer_nodes {
                    if rc.wayfraction > 0.0 {
                        ele1 = interpolate_ele(ele1, ele2, 1.0 - rc.wayfraction);
                        p.origin_element = Some(elems.create(rc.ilonshortest, rc.ilatshortest, ele1, None));
                    } else {
                        p.origin_element = None;
                    }
                }
                if rc.check_pending_endpoint() {
                    dist = rc.calc_distance(rc.ilonshortest, rc.ilatshortest, lon2, lat2);
                    if rc.shortestmatch {
                        stop_at_endpoint = true;
                        ele2 = interpolate_ele(ele1, ele2, rc.wayfraction);
                    }
                }
            }
        }
        if let Some(m) = &mut p.message {
            m.linkdist += dist;
        }
        linkdisttotal += dist;
        if is_startpoint {
            if rc.start_direction_valid {
                let dir = rc.start_direction.unwrap_or(0) as f64 * cheap_ruler::DEG_TO_RAD;
                let k = cheap_ruler::lon_lat_to_meter_scales(lat1);
                lon0 = lon1 - (1000.0 * dir.sin() / k[0]) as i32;
                lat0 = lat1 - (1000.0 * dir.cos() / k[1]) as i32;
            } else {
                lon0 = lon1 - (lon2 - lon1);
                lat0 = lat1 - (lat2 - lat1);
            }
        }
        let angle = rc.anglemeter.calc_angle(lon0, lat0, lon1, lat1, lon2, lat2);
        let cosangle = rc.anglemeter.cos_angle;
        let mut delta_h = 0.0;
        if ele2 == i16::MIN {
            ele2 = ele1;
        }
        if ele1 != i16::MIN {
            delta_h = (ele2 as i32 - ele1 as i32) as f64 / 4.0;
            if rc.inverse_direction {
                delta_h = -delta_h;
            }
        }
        let elevation = if ele2 == i16::MIN { 100.0 } else { ele2 as f64 / 4.0 };
        delta_h = section_height_change(p, rc, ls, dist as f64, delta_h);
        let mut section_cost = process_way_section(
            p,
            rc,
            &km,
            ls,
            dist as f64,
            delta_h,
            elevation,
            angle,
            cosangle,
            is_startpoint,
            nsection,
            lastpriorityclassifier,
            env.prepaths,
        );
        if (section_cost < 0.0 || costfactor > 9998.0 && !env.detail_mode) || section_cost + p.cost as f64 >= 2_000_000_000.0 {
            p.cost = -1;
            return;
        }
        if is_traffic_backbone {
            section_cost = 0.0;
        }
        p.cost += section_cost as i32;
        if let Some(m) = &mut p.message {
            m.turnangle = angle as f32;
            m.time = p.total_time as f32;
            m.energy = p.total_energy as f32;
            m.thermal_accounting = p.accounting.as_deref().cloned();
            m.priorityclassifier = p.priorityclassifier;
            m.classifiermask = classifiermask;
            m.lon = lon2;
            m.lat = lat2;
            m.ele = origin_ele2;
            m.way_key_values = Some(rc.way.key_value_description(is_reverse, &description));
        }
        if stop_at_endpoint {
            if record_transfer_nodes {
                let e = elems.create(rc.ilonshortest, rc.ilatshortest, origin_ele2, p.origin_element);
                elems.get_mut(e).cost = p.cost;
                if let Some(m) = &p.message {
                    elems.get_mut(e).message = Some(m.clone());
                }
                p.origin_element = Some(e);
            }
            if rc.nogo_cost < 0.0 {
                p.cost = -1;
            } else {
                p.cost = (p.cost as f64 + rc.nogo_cost) as i32;
            }
            return;
        }
        if at_target {
            if let Some(rt) = env.ref_track
                && rt.contains(&tn.id_from_pos())
                && rt.contains(&sn.id_from_pos())
            {
                p.cost = (p.cost as f64 + linkdisttotal as f64 * rc.lab_alt_penalty) as i32;
            }
            p.selev = ele2;
            break;
        }
        ti += 1;
        if record_transfer_nodes {
            let e = elems.create(lon2, lat2, origin_ele2, p.origin_element);
            elems.get_mut(e).cost = p.cost;
            p.origin_element = Some(e);
        }
        lon0 = lon1;
        lat0 = lat1;
        lon1 = lon2;
        lat1 = lat2;
        ele1 = ele2;
        nsection += 1;
    }
    if rc.nogo_cost < 0.0 {
        p.cost = -1;
        return;
    }
    p.cost = (p.cost as f64 + rc.nogo_cost) as i32;
    let target_cost = process_target_node(p, rc, g, &km, ls);
    if target_cost < 0.0 || target_cost + p.cost as f64 >= 2_000_000_000.0 {
        p.cost = -1;
        return;
    }
    p.cost += target_cost as i32;
}

#[allow(clippy::too_many_arguments)]
fn prepare_way_geometry(
    p: &mut Path,
    rc: &mut RoutingContext,
    g: &Graph,
    km: &KinematicModel,
    geometry: &[TransferNode],
    lon: i32,
    lat: i32,
    elevation: i16,
    ls: &mut LinkState,
    env: &PathEnv,
) {
    ls.reset();
    if km.thermal_accounting && p.accounting.is_none() {
        p.accounting = Some(Box::default());
    }
    ls.structure_way = km.is_thermal_structure(&rc.way);
    ls.structure_counted = false;
    p.thermal_metrics = km.thermal_fuel_model;
    if !km.thermal_fuel_model || km.effective_speed_limit(&rc.way) <= 0.0 {
        return;
    }
    let tn = g.node(p.target_node);
    let count = geometry.len() + 2;
    let LinkState { lons, lats, position, heights, section_distance, .. } = &mut *ls;
    lons.clear();
    lons.resize(count, 0);
    lats.clear();
    lats.resize(count, 0);
    position.clear();
    position.resize(count, 0.0);
    heights.clear();
    heights.resize(count, 0.0);
    section_distance.clear();
    section_distance.resize(count - 1, 0.0);
    lons[0] = lon;
    lats[0] = lat;
    let mut valid_elevation = elevation != i16::MIN;
    heights[0] = if valid_elevation { elevation as f64 / 4.0 } else { 0.0 };
    for i in 1..count {
        let node = geometry.get(i - 1);
        lons[i] = node.map_or(tn.ilon, |n| n.ilon);
        lats[i] = node.map_or(tn.ilat, |n| n.ilat);
        let height = node.map_or(tn.selev, |n| n.selev);
        if height == i16::MIN {
            valid_elevation = false;
        }
        heights[i] = if height == i16::MIN { heights[i - 1] } else { height as f64 / 4.0 };
        section_distance[i - 1] = (cheap_ruler::distance(lons[i - 1], lats[i - 1], lons[i], lats[i]).round()).max(1.0);
        position[i] = position[i - 1] + section_distance[i - 1];
    }
    ls.valid_way_elevation = valid_elevation;
    if p.accounting.is_some() && ls.structure_way {
        let h = std::mem::take(&mut ls.heights);
        ls.raw_height.clear();
        ls.raw_height.extend_from_slice(&h);
        ls.heights = h;
        ls.has_raw_height = true;
    }
    if !km.thermal_anticipation {
        ls.has_vertex_speed = false;
        return;
    }
    let limit = km.effective_speed_limit(&rc.way);
    let LinkState { lons, lats, position, section_distance, vertex_speed, section_curve_indices, .. } = &mut *ls;
    vertex_speed.clear();
    vertex_speed.resize(count, limit);
    let mut has_idx = false;
    if let Some(plan) = env.curve_plan {
        section_curve_indices.clear();
        section_curve_indices.resize(count, 0);
        let mut hint = p.curve_plan_index;
        for i in 0..count {
            let index = plan.index(lons[i], lats[i], hint);
            section_curve_indices[i] = index;
            if index >= 0 {
                vertex_speed[i] = vertex_speed[i].min(plan.speed[index as usize]);
                hint = index + 1;
            }
        }
        has_idx = true;
    } else {
        let mut meter = CheapAngleMeter::default();
        for i in 1..count - 1 {
            let angle = meter.calc_angle(lons[i - 1], lats[i - 1], lons[i], lats[i], lons[i + 1], lats[i + 1]);
            vertex_speed[i] = vertex_speed[i].min(curve_speed(km, section_distance[i - 1], section_distance[i], angle));
        }
    }
    if let Some(d) = &tn.description {
        rc.node.set_foreign_vars(rc.way.current_outputs());
        rc.node.evaluate(false, d);
        vertex_speed[count - 1] = vertex_speed[count - 1].min(thermal_node_speed(p, km, &rc.node, position[count - 1]));
    }
    braking_envelope(position, vertex_speed, km.thermal_braking);
    ls.has_curve_indices = has_idx;
    ls.has_vertex_speed = true;
}

fn section_height_change(p: &mut Path, rc: &RoutingContext, ls: &LinkState, distance: f64, raw: f64) -> f64 {
    let km = &rc.model;
    if !km.thermal_fuel_model || !ls.valid_way_elevation || km.thermal_elevation_window <= 0.0 || distance <= 0.0 {
        return raw;
    }
    let next_lag = advance_elevation_lag(p.elevation_lag, distance, raw, km.thermal_elevation_window);
    let change = raw + p.elevation_lag - next_lag;
    p.elevation_lag = next_lag;
    change
}

fn is_duplicate_signal(p: &Path, km: &KinematicModel, node: &crate::expressions::ExpressionContext, ahead: f64) -> bool {
    km.thermal_signal_merge_meters > 0.0 && km.is_thermal_signal(node) && p.meters_since_signal + ahead <= km.thermal_signal_merge_meters
}

fn thermal_node_speed(p: &Path, km: &KinematicModel, node: &crate::expressions::ExpressionContext, ahead: f64) -> f64 {
    if is_duplicate_signal(p, km, node, ahead) { 999.0 } else { km.node_maxspeed(node) as f64 }
}

#[allow(clippy::too_many_arguments)]
fn process_way_section(
    p: &mut Path,
    rc: &mut RoutingContext,
    km: &KinematicModel,
    ls: &mut LinkState,
    dist: f64,
    delta_h: f64,
    elevation: f64,
    angle: f64,
    cosangle: f64,
    is_startpoint: bool,
    nsection: usize,
    lastpriorityclassifier: i32,
    prepaths: &[PrePath],
) -> f64 {
    use crate::expressions::way_var;
    if !is_startpoint && angle.abs() > 45.0 {
        p.meters_since_signal = f64::INFINITY;
    }
    if km.thermal_accounting && p.accounting.is_none() {
        p.accounting = Some(Box::default());
    }
    if let Some(a) = &mut p.accounting
        && ls.structure_way
        && !ls.structure_counted
    {
        a.structure_ways += 1.0;
        ls.structure_counted = true;
    }
    ls.section_end_speed = if ls.has_vertex_speed { ls.vertex_speed[nsection + 1] } else { f64::INFINITY };
    if ls.has_vertex_speed {
        let s = ls.vertex_speed[nsection];
        p.cut_ekin(km.totalweight, s);
    }
    let mut cost = 0.0;
    let mut extra_time = 0.0;
    if is_startpoint {
        if !rc.inverse_direction {
            if rc.start_direction_valid && rc.force_use_start_direction {
                cost += km.thermal_score(0.0, 0.5 * (1.0 - cosangle) * 180.0);
            } else {
                extra_time = 0.5 * (1.0 - cosangle) * 40.0;
            }
        }
    } else {
        let mut turnspeed = 999.0;
        if km.thermal_fuel_model {
            let prev = if p.last_section_distance > 0.0 { p.last_section_distance } else { dist };
            turnspeed = curve_speed(km, prev, dist, angle);
        } else if km.turn_angle_decay_time != 0.0 {
            if angle < 0.0 {
                p.floating_angle_left -= angle as f32;
            } else {
                p.floating_angle_right += angle as f32;
            }
            let aa = p.floating_angle_left.max(p.floating_angle_right);
            let curve = if aa as f64 > 10.0 { 200.0 / aa as f64 } else { 20.0 };
            let distance_time = dist / curve;
            let decay = (-distance_time / km.turn_angle_decay_time).exp();
            p.floating_angle_left = (p.floating_angle_left as f64 * decay) as f32;
            p.floating_angle_right = (p.floating_angle_right as f64 * decay) as f32;
            if curve < 20.0 {
                turnspeed = curve;
            }
        }
        if nsection == 0 {
            let mut junctionspeed = 999.0;
            let classifiermask = rc.way.var(way_var::CLASSIFIERMASK) as i32;
            let (mut left, mut right, mut residential) = (false, false, false);
            for pp in prepaths.iter().rev() {
                if (pp.classifiermask ^ classifiermask) & 8 != 0 {
                    continue;
                }
                if pp.classifiermask & 32 != 0 {
                    residential = true;
                }
                if pp.priorityclassifier > p.priorityclassifier
                    || pp.priorityclassifier == p.priorityclassifier && p.priorityclassifier < 20
                {
                    let diff = pp.angle - angle;
                    if diff < -40.0 && diff > -140.0 {
                        left = true;
                    }
                    if diff > 40.0 && diff < 140.0 {
                        right = true;
                    }
                }
            }
            if left && junctionspeed > km.left_way_speed {
                junctionspeed = km.left_way_speed;
            }
            if right && junctionspeed > km.right_way_speed {
                junctionspeed = km.right_way_speed;
            }
            if residential && junctionspeed > 13.0 {
                junctionspeed = 13.0;
            }
            if (lastpriorityclassifier < 20) ^ (p.priorityclassifier < 20) {
                extra_time += 10.0;
                junctionspeed = 0.0;
            }
            if lastpriorityclassifier != p.priorityclassifier && classifiermask & 8 != 0 {
                extra_time += 2.0;
            }
            turnspeed = if turnspeed > junctionspeed { junctionspeed } else { turnspeed };
            if let Some(m) = &mut p.message {
                m.vnode0 = (junctionspeed * 3.6 + 0.5) as i32;
            }
        }
        p.cut_ekin(km.totalweight, turnspeed);
    }
    let tcorr = (20.0 - km.outside_temp) * 0.0035;
    let ecorr = 0.0001375 * (elevation - 100.0);
    let f_air = km.f_air * (1.0 + tcorr - ecorr);
    let distance_cost = if km.thermal_fuel_model {
        evolve_thermal_distance(p, rc, km, ls, dist, delta_h, f_air)
    } else {
        evolve_distance(p, rc, km, dist, delta_h, f_air)
    };
    if distance_cost < 0.0 {
        return -1.0;
    }
    if ls.has_curve_indices && ls.section_curve_indices[nsection + 1] >= 0 {
        p.curve_plan_index = ls.section_curve_indices[nsection + 1];
    }
    p.last_section_distance = dist;
    if km.thermal_fuel_model {
        p.modeled_ascent += delta_h.max(0.0);
    }
    if let (Some(a), true, true) = (&mut p.accounting, ls.structure_way, ls.has_raw_height) {
        let raw_h = &ls.raw_height;
        a.structure_meters += dist;
        let sd = ls.section_distance[nsection];
        let mut raw = (raw_h[nsection + 1] - raw_h[nsection]) * (dist / sd).min(1.0);
        if rc.inverse_direction {
            raw = -raw;
        }
        a.structure_raw_ascent += raw.max(0.0);
        a.structure_modeled_ascent += delta_h.max(0.0);
    }
    let cf = rc.way.var(way_var::COSTFACTOR);
    if let Some(m) = &mut p.message {
        m.costfactor = (distance_cost / dist) as f32;
        m.vmax = (km.way_maxspeed(&rc.way) as f64 * 3.6 + 0.5) as i32;
        m.vmax_explicit = (km.way_maxspeed_explicit(&rc.way) as f64 * 3.6 + 0.5) as i32;
        m.vmin = (km.way_minspeed(&rc.way) as f64 * 3.6 + 0.5) as i32;
        m.extra_time = (extra_time * 1000.0) as i32;
    }
    cost += dist * cf as f64 + 0.5f32 as f64;
    if km.thermal_fuel_model {
        let preference = km.thermal_preference(&rc.way);
        if !km.thermal_time_only {
            cost += dist * preference * km.thermal_local_preference / (1000.0 * km.cost0);
        } else {
            cost += km.thermal_score(0.0, dist * km.road_penalty(&rc.way) * km.thermal_local_preference / 1000.0);
        }
        let fuel = extra_time * km.thermal_idle_liters_per_second;
        p.total_energy += fuel * km.thermal_fuel_joules_per_liter;
        if let Some(a) = &mut p.accounting {
            a.wait_liters += fuel;
            a.waiting_seconds += extra_time;
            a.junction_wait_seconds += extra_time;
        }
        cost += km.thermal_score(fuel, extra_time);
    } else {
        cost += extra_time * km.pw / km.cost0;
    }
    p.total_time += extra_time;
    cost += distance_cost;
    cost
}

fn evolve_distance(p: &mut Path, rc: &RoutingContext, km: &KinematicModel, dist: f64, delta_h: f64, f_air: f64) -> f64 {
    let elimit = km.effective_speed_limit(&rc.way);
    let fh = delta_h * km.totalweight * 9.81 / dist;
    let emax = 0.5 * km.totalweight * elimit * elimit;
    if emax <= 0.0 {
        return -1.0;
    }
    let vb = km.breaking_speed(elimit);
    let elow = 0.5 * km.totalweight * vb * vb;
    let mut elapsed = 0.0;
    let mut dissipated = 0.0;
    let mut v = (2.0 * p.ekin / km.totalweight).sqrt();
    let mut d = dist;
    while d > 0.0 {
        let slow = p.ekin < elow;
        let fast = p.ekin >= emax;
        let etarget = if slow { elow } else { emax };
        let mut f = km.f_roll + f_air * v * v + fh;
        let f_recup = (if fast { -f } else { (if slow { km.f_recup } else { 0.0 }) - fh }).max(0.0);
        f += f_recup;
        let mut delta_ekin;
        let time_step;
        let mut x;
        if fast {
            x = d;
            delta_ekin = x * f;
            time_step = x / v;
            p.ekin = etarget;
        } else {
            delta_ekin = etarget - p.ekin;
            let b = 2.0 * f_air / km.totalweight;
            let x0 = delta_ekin / f;
            let x0b = x0 * b;
            x = x0 * (1.0 - x0b * (0.5 + x0b * (0.333333333 - x0b * 0.25)));
            let maxstep = 50.0f64.min(d);
            if x >= maxstep {
                x = maxstep;
                let xb = x * b;
                delta_ekin = x * f * (1.0 + xb * (0.5 + xb * (0.166666667 + xb * 0.0416666667)));
                p.ekin += delta_ekin;
            } else {
                p.ekin = etarget;
            }
            let v2 = (2.0 * p.ekin / km.totalweight).sqrt();
            let a = f / km.totalweight;
            time_step = (v2 - v) / a;
            v = v2;
        }
        d -= x;
        elapsed += time_step;
        dissipated += delta_ekin - x * (fh + f_recup * km.recup_efficiency);
        let ie_recup = x * f_recup * (1.0 - km.recup_efficiency);
        let eaux = time_step * km.p_standby;
        dissipated -= ie_recup.max(eaux) * 0.5;
    }
    dissipated += elapsed * km.p_standby;
    p.total_time += elapsed;
    p.total_energy += dissipated + dist * fh;
    (km.pw * elapsed + dissipated) / km.cost0
}

#[allow(clippy::too_many_arguments)]
fn evolve_thermal_distance(
    p: &mut Path,
    rc: &RoutingContext,
    km: &KinematicModel,
    ls: &LinkState,
    dist: f64,
    delta_h: f64,
    air: f64,
) -> f64 {
    let limit = km.effective_speed_limit(&rc.way);
    if !(limit > 0.0) || !(dist > 0.0) {
        return -1.0;
    }
    let grade_force = delta_h * km.totalweight * 9.81 / dist;
    let mut power_limit = limit;
    if (km.f_roll + air * limit * limit + grade_force) * limit > km.thermal_wheel_power {
        let (mut low, mut high) = (0.1, limit);
        for _ in 0..16 {
            let mid = (low + high) * 0.5;
            if (km.f_roll + air * mid * mid + grade_force) * mid > km.thermal_wheel_power {
                high = mid;
            } else {
                low = mid;
            }
        }
        power_limit = low;
    }
    let mut speed = limit.min((2.0 * p.ekin / km.totalweight).sqrt());
    p.ekin = 0.5 * km.totalweight * speed * speed;
    let (mut left, mut fuel, mut duration) = (dist, 0.0, 0.0);
    let jpl = km.thermal_efficiency * km.thermal_fuel_joules_per_liter;
    while left > 0.000001 {
        let mut dx = 20.0f64.min(left);
        if km.thermal_anticipation && ls.section_end_speed == 0.0 && speed == 0.0 && dx == left {
            dx *= 0.5;
        }
        let force = km.f_roll + air * speed * speed + grade_force;
        let a = km.thermal_acceleration.min((km.thermal_wheel_power / speed.max(1.0) - force) / km.totalweight);
        let mut next = limit.min((0.0f64).max(speed * speed + 2.0 * a * dx).sqrt());
        if speed > power_limit && a < 0.0 {
            next = power_limit.max(next);
        } else if a >= 0.0 {
            next = power_limit.min(next);
        }
        if km.thermal_anticipation && ls.section_end_speed.is_finite() {
            let envelope = (ls.section_end_speed * ls.section_end_speed + 2.0 * km.thermal_braking * (0.0f64).max(left - dx)).sqrt();
            next = next.min(envelope);
        }
        if next + speed <= 0.0 {
            return -1.0;
        }
        let dt = 2.0 * dx / (next + speed);
        let wheel_work = (0.0f64).max(
            (km.f_roll + air * 0.5 * (speed * speed + next * next) + grade_force) * dx
                + 0.5 * km.totalweight * (next * next - speed * speed),
        );
        let mut burned = (wheel_work + km.p_standby * dt) / jpl;
        burned = burned.max(km.thermal_idle_liters_per_second * dt);
        if let Some(acc) = &mut p.accounting {
            let traction = wheel_work / jpl;
            let auxiliary = km.p_standby * dt / jpl;
            acc.traction_liters += traction;
            acc.auxiliary_liters += auxiliary;
            acc.idle_topup_liters += burned - traction - auxiliary;
            acc.moving_seconds += dt;
            acc.meters += dx;
            let roll = km.f_roll * dx;
            let drag = air * 0.5 * (speed * speed + next * next) * dx;
            let grade = grade_force * dx;
            let kinetic = 0.5 * km.totalweight * (next * next - speed * speed);
            acc.rolling_joules += roll;
            acc.air_joules += drag;
            acc.uphill_joules += grade.max(0.0);
            acc.downhill_joules += grade.min(0.0);
            acc.kinetic_joules += kinetic;
            acc.braking_joules += wheel_work - roll - drag - grade - kinetic;
        }
        fuel += burned;
        duration += dt;
        speed = next;
        left -= dx;
    }
    p.ekin = 0.5 * km.totalweight * speed * speed;
    p.total_time += duration;
    p.total_energy += fuel * km.thermal_fuel_joules_per_liter;
    p.meters_since_signal += dist;
    km.thermal_score(fuel, duration)
}

fn process_target_node(p: &mut Path, rc: &mut RoutingContext, g: &Graph, km: &KinematicModel, ls: &mut LinkState) -> f64 {
    ls.reset();
    let tn = g.node(p.target_node);
    let Some(d) = &tn.description else { return 0.0 };
    rc.node.set_foreign_vars(rc.way.current_outputs());
    rc.node.evaluate(false, d);
    let initialcost = rc.node.var(0);
    if initialcost as f64 >= 1_000_000.0 {
        return -1.0;
    }
    let duplicate = km.thermal_fuel_model && is_duplicate_signal(p, km, &rc.node, 0.0);
    let s = if km.thermal_fuel_model { thermal_node_speed(p, km, &rc.node, 0.0) } else { km.node_maxspeed(&rc.node) as f64 };
    p.cut_ekin(km.totalweight, s);
    if let Some(m) = &mut p.message {
        m.linknodecost += initialcost as i32;
        m.node_key_values = Some(rc.node.key_value_description(false, d));
        m.vnode1 = ((if duplicate { 999.0 } else { km.node_maxspeed(&rc.node) as f64 }) * 3.6 + 0.5) as i32;
    }
    if km.thermal_fuel_model {
        let wait = if duplicate { 0.0 } else { km.thermal_wait(&rc.node) };
        if km.is_thermal_signal(&rc.node) {
            if !duplicate {
                p.meters_since_signal = 0.0;
            }
            if let Some(a) = &mut p.accounting {
                if duplicate {
                    a.duplicate_signal_nodes += 1.0;
                } else {
                    a.signal_events += 1.0;
                }
            }
        } else if km.node_maxspeed(&rc.node) == 0.0 {
            p.meters_since_signal = f64::INFINITY;
        }
        let fuel = wait * km.thermal_idle_liters_per_second;
        p.total_time += wait;
        p.total_energy += fuel * km.thermal_fuel_joules_per_liter;
        if let Some(a) = &mut p.accounting {
            a.wait_liters += fuel;
            a.waiting_seconds += wait;
            a.node_wait_seconds += wait;
        }
        return initialcost as f64 + km.thermal_score(fuel, wait);
    }
    initialcost as f64
}
