//! Contexte d'une recherche (`RoutingContext.java`) : profil, modèle, zones interdites et point
//! de passage courant, avec les effets de bord de `calcDistance` reproduits.

use super::model::KinematicModel;
use crate::expressions::ExpressionContext;
use crate::util::angle::CheapAngleMeter;
use crate::util::cheap_ruler;
use std::collections::HashMap;

/// `OsmNodeNamed` : point nommé, zone interdite (cercle) ou point de passage.
#[derive(Clone, Debug)]
pub struct NamedNode {
    pub ilon: i32,
    pub ilat: i32,
    pub name: String,
    pub radius: f64,
    pub nogo_weight: f64,
    pub is_nogo: bool,
    pub wpttype: u8,
}

impl NamedNode {
    pub fn new(ilon: i32, ilat: i32) -> Self {
        Self { ilon, ilat, name: String::new(), radius: 0.0, nogo_weight: 0.0, is_nogo: false, wpttype: 1 }
    }

    pub fn calc_distance(&self, ilon: i32, ilat: i32) -> i32 {
        (cheap_ruler::distance(self.ilon, self.ilat, ilon, ilat).round()).max(1.0) as i32
    }

    /// `distanceWithinRadius`.
    pub fn distance_within_radius(&self, mut lon1: i32, mut lat1: i32, mut lon2: i32, mut lat2: i32, total: f64) -> f64 {
        let k = cheap_ruler::lon_lat_to_meter_scales((lat1 + lat2) >> 1);
        let mut first_in = cheap_ruler::distance(lon1, lat1, self.ilon, self.ilat) < self.radius;
        let mut last_in = cheap_ruler::distance(lon2, lat2, self.ilon, self.ilat) < self.radius;
        if first_in {
            if last_in {
                return total;
            }
            std::mem::swap(&mut lon1, &mut lon2);
            std::mem::swap(&mut lat1, &mut lat2);
            last_in = first_in;
            first_in = false;
        }
        let _ = first_in;
        let initial_to_project = ((lon2 - lon1) as f64 * (self.ilon - lon1) as f64 * k[0] * k[0]
            + (lat2 - lat1) as f64 * (self.ilat - lat1) as f64 * k[1] * k[1])
            / total;
        let initial_to_center = cheap_ruler::distance(self.ilon, self.ilat, lon1, lat1);
        let half = (self.radius * self.radius - (initial_to_center * initial_to_center - initial_to_project * initial_to_project)).sqrt();
        if last_in { half + (total - initial_to_project) } else { 2.0 * half }
    }
}

pub type NamedId = usize;

pub struct RoutingContext {
    pub way: ExpressionContext,
    pub node: ExpressionContext,
    pub model: std::rc::Rc<KinematicModel>,
    pub scratch: super::path::PathScratch,
    pub key_values: HashMap<String, String>,
    pub memoryclass: i32,
    pub car_mode: bool,
    pub bike_mode: bool,
    pub foot_mode: bool,
    pub consider_turn_restrictions: bool,
    pub process_unused_tags: bool,
    pub pass1coefficient: f64,
    pub pass2coefficient: f64,
    pub waypoint_catching_range: f64,
    pub correct_misplaced_via_points: bool,
    pub correct_misplaced_via_points_distance: f64,
    pub continue_straight: bool,
    pub use_dynamic_distance: bool,
    pub build_beeline_on_range: bool,
    pub showspeed: bool,
    pub show_speed_profile: bool,
    pub inverse_routing: bool,
    pub show_time: bool,
    pub turn_instruction_mode: i32,
    pub turn_instruction_catching_range: f64,
    pub turn_instruction_roundabouts: bool,
    pub inverse_direction: bool,
    pub start_direction: Option<i32>,
    pub start_direction_valid: bool,
    pub force_use_start_direction: bool,
    pub allow_sameway_back: bool,
    pub anglemeter: CheapAngleMeter,
    /// Points nommés (zones interdites, points de passage) ; les listes ci-dessous y renvoient.
    pub named: Vec<NamedNode>,
    pub nogopoints: Option<Vec<NamedId>>,
    nogopoints_all: Option<Vec<NamedId>>,
    keepnogopoints: Option<Vec<NamedId>>,
    pending_endpoint: Option<NamedId>,
    pub nogo_cost: f64,
    pub is_endpoint: bool,
    pub shortestmatch: bool,
    pub wayfraction: f64,
    pub ilatshortest: i32,
    pub ilonshortest: i32,
    pub has_direct_routing: bool,
    pub lab_alt_penalty: f64,
    /// Nom du profil (`getProfileName`), pour le nom des tracés.
    pub profile_name: String,
    pub total_mass: f64,
    pub default_c_r: f64,
    pub s_c_x: f64,
}

impl RoutingContext {
    /// `ProfileCache.parseProfile` + `readGlobalConfig` : contextes déjà analysés, modèle initialisé.
    pub fn new(
        profile_name: &str,
        mut way: ExpressionContext,
        mut node: ExpressionContext,
        mut key_values: HashMap<String, String>,
        memoryclass: i32,
    ) -> Result<Self, String> {
        let model_class = way.model_class.clone();
        if model_class.as_deref() != Some("btools.router.KinematicModel") {
            return Err(format!("modèle non porté : {model_class:?}"));
        }
        let mut model = KinematicModel::default();
        model.init(&mut way, &mut node, &mut key_values)?;
        let g = |n: &str, d: f32| way.variable_value(n, d);
        let foot_mode = g("validForFoot", 0.0) != 0.0;
        let ti_mode = g("turnInstructionMode", 0.0) as i32;
        let mut rc = Self {
            car_mode: g("validForCars", 0.0) != 0.0,
            bike_mode: g("validForBikes", 0.0) != 0.0,
            foot_mode,
            consider_turn_restrictions: g("considerTurnRestrictions", if foot_mode { 0.0 } else { 1.0 }) != 0.0,
            process_unused_tags: g("processUnusedTags", 0.0) != 0.0,
            pass1coefficient: g("pass1coefficient", 1.5) as f64,
            pass2coefficient: g("pass2coefficient", 0.0) as f64,
            waypoint_catching_range: g("waypointCatchingRange", 250.0) as f64,
            correct_misplaced_via_points: g("correctMisplacedViaPoints", 0.0) != 0.0,
            correct_misplaced_via_points_distance: g("correctMisplacedViaPointsDistance", 400.0) as f64,
            continue_straight: g("continueStraight", 0.0) != 0.0,
            use_dynamic_distance: g("use_dynamic_range", 1.0) == 1.0,
            build_beeline_on_range: g("add_beeline", 0.0) == 1.0,
            showspeed: g("showspeed", 0.0) != 0.0,
            show_speed_profile: g("showSpeedProfile", 0.0) != 0.0,
            inverse_routing: g("inverseRouting", 0.0) != 0.0,
            show_time: g("showtime", 0.0) != 0.0,
            turn_instruction_mode: if ti_mode != 1 { ti_mode } else { 0 },
            turn_instruction_catching_range: g("turnInstructionCatchingRange", 40.0) as f64,
            turn_instruction_roundabouts: g("turnInstructionRoundabouts", if foot_mode { 0.0 } else { 1.0 }) != 0.0,
            profile_name: profile_name.to_string(),
            total_mass: g("totalMass", 90.0) as f64,
            default_c_r: g("C_r", 0.01) as f64,
            s_c_x: g("S_C_x", 0.5 * 0.45) as f64,
            lab_alt_penalty: key_values.get("lab_alt_penalty").map_or(1.0, |v| v.parse::<f64>().unwrap_or(1.0)),
            way,
            node,
            model: std::rc::Rc::new(model),
            scratch: Default::default(),
            key_values,
            memoryclass,
            inverse_direction: false,
            start_direction: None,
            start_direction_valid: false,
            force_use_start_direction: false,
            allow_sameway_back: false,
            anglemeter: CheapAngleMeter::default(),
            named: Vec::new(),
            nogopoints: None,
            nogopoints_all: None,
            keepnogopoints: None,
            pending_endpoint: None,
            nogo_cost: 0.0,
            is_endpoint: false,
            shortestmatch: false,
            wayfraction: 0.0,
            ilatshortest: 0,
            ilonshortest: 0,
            has_direct_routing: false,
        };
        if rc.process_unused_tags {
            rc.way.set_all_tags_used();
        }
        Ok(rc)
    }

    pub fn add_named(&mut self, n: NamedNode) -> NamedId {
        self.named.push(n);
        self.named.len() - 1
    }

    /// `prepareNogoPoints` : rayon tiré du nom (« nogo500 » → 500 m, 20 m par défaut).
    pub fn prepare_nogo_points(&mut self, ids: &[NamedId]) {
        for &i in ids {
            let s = self.named[i].name.split(' ').next().unwrap_or("").to_string();
            let ir = if s.len() > 4 { s[4..].parse::<i32>().unwrap_or(20) } else { 20 };
            self.named[i].radius = ir as f64;
        }
    }

    pub fn restore_nogo_list(&mut self) {
        self.nogopoints = self.nogopoints_all.clone();
    }

    /// `cleanNogoList` : retire les zones qui contiennent un point de passage.
    pub fn clean_nogo_list(&mut self, waypoints: &[(i32, i32)]) {
        self.nogopoints_all = self.nogopoints.clone();
        let Some(list) = &self.nogopoints else { return };
        let kept: Vec<NamedId> = list
            .iter()
            .copied()
            .filter(|&n| {
                let nogo = &self.named[n];
                !waypoints.iter().any(|&(lon, lat)| (cheap_ruler::distance(lon, lat, nogo.ilon, nogo.ilat).round()).max(1.0) < nogo.radius)
            })
            .collect();
        self.nogopoints = if kept.is_empty() { None } else { Some(kept) };
    }

    /// `allInOneNogo`.
    pub fn all_in_one_nogo(&self, waypoints: &[(i32, i32)]) -> bool {
        let Some(list) = &self.nogopoints else { return false };
        let mut all_in_total = false;
        for &n in list {
            let nogo = &self.named[n];
            let mut all_in = nogo.nogo_weight.is_nan();
            for &(lon, lat) in waypoints {
                let dist = (cheap_ruler::distance(lon, lat, nogo.ilon, nogo.ilat).round()).max(1.0) as i32;
                if (dist as f64) < nogo.radius {
                    continue;
                }
                all_in = false;
            }
            all_in_total |= all_in;
        }
        all_in_total
    }

    pub fn set_waypoint(&mut self, wp: NamedId, pending_endpoint: Option<NamedId>, endpoint: bool) {
        self.keepnogopoints = self.nogopoints.clone();
        let mut list = vec![wp];
        if let Some(k) = &self.keepnogopoints {
            list.extend_from_slice(k);
        }
        self.nogopoints = Some(list);
        self.is_endpoint = endpoint;
        self.pending_endpoint = pending_endpoint;
    }

    pub fn check_pending_endpoint(&mut self) -> bool {
        if let Some(p) = self.pending_endpoint.take() {
            self.is_endpoint = true;
            if let Some(l) = &mut self.nogopoints {
                l[0] = p;
            }
            return true;
        }
        false
    }

    pub fn unset_waypoint(&mut self) {
        self.nogopoints = self.keepnogopoints.clone();
        self.pending_endpoint = None;
        self.is_endpoint = false;
    }

    /// `calcDistance` : distance d'un tronçon, coût des zones interdites traversées, et
    /// projection sur le point de passage courant (qui modifie son rayon).
    pub fn calc_distance(&mut self, mut lon1: i32, mut lat1: i32, mut lon2: i32, mut lat2: i32) -> i32 {
        let [dlon2m, dlat2m] = cheap_ruler::lon_lat_to_meter_scales((lat1 + lat2) >> 1);
        let mut dx = (lon2 - lon1) as f64 * dlon2m;
        let mut dy = (lat2 - lat1) as f64 * dlat2m;
        let mut d = (dy * dy + dx * dx).sqrt();
        self.shortestmatch = false;
        // La liste est retirée le temps de la boucle (pas de copie par appel) puis remise en place.
        let nogopoints = self.nogopoints.take();
        if let Some(list) = &nogopoints
            && !list.is_empty()
            && d > 0.0
        {
            for &ng in list {
                // Copie des seuls champs scalaires (pas du nom) : le rayon est modifié plus bas.
                let (n_ilon, n_ilat, n_radius, n_is_nogo, n_weight) = {
                    let n = &self.named[ng];
                    (n.ilon, n.ilat, n.radius, n.is_nogo, n.nogo_weight)
                };
                let x1 = (lon1 - n_ilon) as f64 * dlon2m;
                let y1 = (lat1 - n_ilat) as f64 * dlat2m;
                let x2 = (lon2 - n_ilon) as f64 * dlon2m;
                let y2 = (lat2 - n_ilat) as f64 * dlat2m;
                let r12 = x1 * x1 + y1 * y1;
                let r22 = x2 * x2 + y2 * y2;
                let mut radius = (if r12 < r22 { y1 * dx - x1 * dy } else { y2 * dx - x2 * dy }).abs() / d;
                if radius < n_radius {
                    let mut s1 = x1 * dx + y1 * dy;
                    let mut s2 = x2 * dx + y2 * dy;
                    if s1 < 0.0 {
                        s1 = -s1;
                        s2 = -s2;
                    }
                    if s2 > 0.0 {
                        radius = (if s1 < s2 { r12 } else { r22 }).sqrt();
                        if radius > n_radius {
                            continue;
                        }
                    }
                    if n_is_nogo {
                        self.nogo_cost = if n_weight.is_nan() {
                            -1.0
                        } else {
                            self.named[ng].distance_within_radius(lon1, lat1, lon2, lat2, d) * n_weight
                        };
                    } else {
                        self.shortestmatch = true;
                        self.named[ng].radius = radius;
                        if s2 < 0.0 {
                            self.wayfraction = -s2 / (d * d);
                            let xm = x2 - self.wayfraction * dx;
                            let ym = y2 - self.wayfraction * dy;
                            self.ilonshortest = (xm / dlon2m + n_ilon as f64) as i32;
                            self.ilatshortest = (ym / dlat2m + n_ilat as f64) as i32;
                        } else if s1 > s2 {
                            self.wayfraction = 0.0;
                            self.ilonshortest = lon2;
                            self.ilatshortest = lat2;
                        } else {
                            self.wayfraction = 1.0;
                            self.ilonshortest = lon1;
                            self.ilatshortest = lat1;
                        }
                        if self.is_endpoint {
                            self.wayfraction = 1.0 - self.wayfraction;
                            lon2 = self.ilonshortest;
                            lat2 = self.ilatshortest;
                        } else {
                            self.nogo_cost = 0.0;
                            lon1 = self.ilonshortest;
                            lat1 = self.ilatshortest;
                        }
                        dx = (lon2 - lon1) as f64 * dlon2m;
                        dy = (lat2 - lat1) as f64 * dlat2m;
                        d = (dy * dy + dx * dx).sqrt();
                    }
                }
            }
        }
        self.nogopoints = nogopoints;
        (d.round()).max(1.0) as i32
    }
}
