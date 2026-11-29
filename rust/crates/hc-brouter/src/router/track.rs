//! Tracé (`OsmTrack.java`) : liste de maillons de l'arène du moteur, index par position, détours
//! enregistrés pour les consignes, assemblage des tronçons et consignes de guidage.

use super::context::RoutingContext;
use super::message::{MessageData, ThermalAccounting};
use super::path::{ElemId, Elements};
use super::voice::{self, VoiceHint, VoiceHintProcessor};
use crate::mapaccess::waypoint::MatchedWaypoint;
use rustc_hash::FxHashMap as HashMap;

#[derive(Clone, Debug, Default)]
pub struct VoiceHintList {
    pub transport_mode: i32,
    pub turn_instruction_mode: i32,
    pub list: Vec<VoiceHint>,
}

#[derive(Clone, Debug)]
pub struct OsmTrack {
    pub nodes: Vec<ElemId>,
    pub(crate) nodes_map: HashMap<i64, Vec<ElemId>>,
    pub detour_map: Option<HashMap<i64, Vec<ElemId>>>,
    pub voice_hints: Option<VoiceHintList>,
    pub end_point: Option<MatchedWaypoint>,
    pub nogo_checksums: [i64; 3],
    pub profile_timestamp: i64,
    pub is_dirty: bool,
    pub showspeed: bool,
    pub show_speed_profile: bool,
    pub show_time: bool,
    pub name: String,
    pub message: Option<String>,
    pub modeled_ascent: f64,
    pub thermal_accounting: Option<ThermalAccounting>,
    pub thermal_curve_plan_points: i32,
    pub matched_waypoints: Vec<MatchedWaypoint>,
    pub distance: i32,
    pub ascend: i32,
    pub plain_ascend: i32,
    pub cost: i32,
    pub energy: i64,
}

impl Default for OsmTrack {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            nodes_map: HashMap::default(),
            detour_map: None,
            voice_hints: None,
            end_point: None,
            nogo_checksums: [0; 3],
            profile_timestamp: 0,
            is_dirty: false,
            showspeed: false,
            show_speed_profile: false,
            show_time: false,
            name: "unset".into(),
            message: None,
            modeled_ascent: f64::NAN,
            thermal_accounting: None,
            thermal_curve_plan_points: 0,
            matched_waypoints: Vec::new(),
            distance: 0,
            ascend: 0,
            plain_ascend: 0,
            cost: 0,
            energy: 0,
        }
    }
}

impl OsmTrack {
    /// `addNode` : ajoute en tête.
    pub fn add_node(&mut self, e: ElemId) {
        self.nodes.insert(0, e);
    }

    pub fn register_detour_for_id(&mut self, id: i64, detour: ElemId) {
        self.detour_map.get_or_insert_with(HashMap::default).entry(id).or_default().push(detour);
    }

    pub fn copy_detours(&mut self, source: &OsmTrack) {
        self.detour_map = source.detour_map.clone();
    }

    fn add_detours(&mut self, source: &OsmTrack) {
        let Some(dm) = &mut self.detour_map else { return };
        if let Some(sd) = &source.detour_map {
            for (id, v) in sd {
                if !dm.contains_key(id) && source.nodes_map.contains_key(id) {
                    dm.insert(*id, v.clone());
                }
            }
        }
    }

    pub fn build_map(&mut self, elems: &Elements) {
        self.nodes_map.clear();
        for &n in &self.nodes {
            self.nodes_map.entry(elems.get(n).id_from_pos()).or_default().push(n);
        }
    }

    pub fn contains_id(&self, id: i64) -> bool {
        self.nodes_map.contains_key(&id)
    }

    pub fn node_ids(&self) -> rustc_hash::FxHashSet<i64> {
        self.nodes_map.keys().copied().collect()
    }

    /// `getLink(n1, n2)` : maillon en `n2` dont l'origine est en `n1`.
    pub fn get_link(&self, elems: &Elements, n1: i64, n2: i64) -> Option<ElemId> {
        self.nodes_map.get(&n2)?.iter().copied().find(|&h| elems.get(h).origin.is_some_and(|o| elems.get(o).id_from_pos() == n1))
    }

    /// `addNodes` : ajoute en tête chaque maillon (ordre inversé) puis reconstruit l'index.
    pub fn add_nodes(&mut self, elems: &Elements, t: &[ElemId]) {
        for &n in t {
            self.add_node(n);
        }
        self.build_map(elems);
    }

    pub fn total_seconds(&self, elems: &Elements) -> i32 {
        let s = if self.nodes.len() < 2 { 0.0 } else { elems.get(*self.nodes.last().unwrap()).time() - elems.get(self.nodes[0]).time() };
        (s + 0.5) as i32
    }

    /// `appendTrack`.
    pub fn append_track(&mut self, elems: &mut Elements, t: &mut OsmTrack) {
        let our = self.nodes.len();
        self.thermal_curve_plan_points =
            if our == 0 { t.thermal_curve_plan_points } else { self.thermal_curve_plan_points + t.thermal_curve_plan_points };
        self.modeled_ascent = if our == 0 { t.modeled_ascent } else { self.modeled_ascent + t.modeled_ascent };
        if our == 0 {
            self.thermal_accounting = t.thermal_accounting.clone();
        } else if let (Some(a), Some(b)) = (&mut self.thermal_accounting, &t.thermal_accounting) {
            a.add(b);
        } else {
            self.thermal_accounting = None;
        }
        if our > 0 && t.nodes.len() > 1 {
            let olde = self.nodes[our - 1];
            elems.get_mut(t.nodes[1]).origin = Some(olde);
        }
        let (t0, e0, c0) = if our > 0 {
            let l = elems.get(self.nodes[our - 1]);
            (l.time(), l.energy(), l.cost)
        } else {
            (0.0, 0.0, 0)
        };
        for (i, &e) in t.nodes.iter().enumerate() {
            if i == 0 && our > 0 && elems.get(self.nodes[our - 1]).selev == i16::MIN {
                let s = elems.get(e).selev;
                elems.get_mut(self.nodes[our - 1]).selev = s;
            }
            if i > 0 || our == 0 {
                let el = elems.get_mut(e);
                let (lon, lat) = (el.ilon, el.ilat);
                if let Some(m) = &mut el.message {
                    m.time += t0;
                    m.energy += e0;
                    if !(m.lon == lon && m.lat == lat) {
                        m.lon = lon;
                        m.lat = lat;
                    }
                }
                el.cost += c0;
                self.nodes.push(e);
            }
        }
        if let Some(vh) = t.voice_hints.take() {
            let mut vh = vh;
            if our > 0 {
                for h in &mut vh.list {
                    h.index_in_track += our as i32 - 1;
                }
            }
            match &mut self.voice_hints {
                None => self.voice_hints = Some(vh),
                Some(v) => v.list.extend(vh.list),
            }
        } else if self.detour_map.is_none() {
            self.detour_map = t.detour_map.clone();
        } else {
            self.add_detours(t);
        }
        self.distance += t.distance;
        self.ascend += t.ascend;
        self.plain_ascend += t.plain_ascend;
        self.cost += t.cost;
        self.energy = elems.get(*self.nodes.last().unwrap()).energy() as i64;
        self.showspeed |= t.showspeed;
        self.show_speed_profile |= t.show_speed_profile;
    }

    /// `aggregateMessages` : un message par suite de tronçons aux mêmes tags.
    pub fn aggregate_messages(&self, elems: &Elements) -> Vec<String> {
        let mut res = Vec::new();
        let mut current: Option<MessageData> = None;
        for &n in &self.nodes {
            if let Some(m) = &elems.get(n).message
                && m.way_key_values.is_some()
            {
                let mut md = (**m).clone();
                if let Some(c) = &current {
                    if c.node_key_values.is_some() || c.way_key_values != md.way_key_values {
                        res.extend(c.to_message());
                    } else {
                        md.add(c);
                    }
                }
                current = Some(md);
            }
        }
        if let Some(c) = current {
            res.extend(c.to_message());
        }
        res
    }

    fn vnode(&self, elems: &Elements, i: usize) -> i32 {
        let m1 = self.nodes.get(i + 1).and_then(|&n| elems.get(n).message.as_ref());
        let m0 = self.nodes.get(i).and_then(|&n| elems.get(n).message.as_ref());
        let v0 = m1.map_or(999, |m| m.vnode0);
        let v1 = m0.map_or(999, |m| m.vnode1);
        v0.min(v1)
    }

    pub fn aggregate_speed_profile(&self, elems: &Elements) -> Vec<String> {
        let mut res = Vec::new();
        let (mut vmax, mut vmaxe, mut vmin, mut extra) = (-1, -1, -1, 0);
        for i in (1..self.nodes.len()).rev() {
            let vnode = self.vnode(elems, i);
            if let Some(m) = &elems.get(self.nodes[i]).message
                && (vmax != m.vmax || vmin != m.vmin || vmaxe != m.vmax_explicit || vnode < m.vmax || extra != m.extra_time)
            {
                vmax = m.vmax;
                vmin = m.vmin;
                vmaxe = m.vmax_explicit;
                extra = m.extra_time;
                res.push(format!("{i},{vmaxe},{vmax},{vmin},{vnode},{extra}"));
            }
        }
        res
    }

    fn matched_waypoint(&self, idx: i32) -> Option<&MatchedWaypoint> {
        self.matched_waypoints.iter().find(|w| w.index_in_track == idx)
    }

    fn min_distance(&self) -> f64 {
        match self.voice_hints.as_ref().map(|v| v.transport_mode) {
            Some(voice::TRANS_MODE_CAR) => 20.0,
            Some(voice::TRANS_MODE_FOOT) => 3.0,
            Some(_) => 5.0,
            None => 2.0,
        }
    }

    /// `startSection` : message du détour au départ de `root`.
    fn start_section(elems: &Elements, element: ElemId, root: ElemId) -> Option<MessageData> {
        let (rlon, rlat) = (elems.get(root).ilon, elems.get(root).ilat);
        let mut e = Some(element);
        let mut cnt = 0;
        while let Some(ei) = e {
            let Some(o) = elems.get(ei).origin else { break };
            let oe = elems.get(o);
            if oe.ilat == rlat && oe.ilon == rlon {
                return elems.get(ei).message.as_deref().cloned();
            }
            e = Some(o);
            cnt += 1;
            assert!(cnt <= 1_000_000, "ups");
        }
        None
    }

    /// `processVoiceHints`.
    pub fn process_voice_hints(&mut self, rc: &RoutingContext, elems: &mut Elements) {
        let transport_mode = if rc.car_mode {
            voice::TRANS_MODE_CAR
        } else if rc.bike_mode {
            voice::TRANS_MODE_BIKE
        } else {
            voice::TRANS_MODE_FOOT
        };
        self.voice_hints = Some(VoiceHintList { transport_mode, turn_instruction_mode: rc.turn_instruction_mode, list: Vec::new() });
        if self.detour_map.is_none() && !rc.has_direct_routing {
            return;
        }
        let mut node_nr = self.nodes.len() as i32 - 1;
        let mut node = Some(self.nodes[node_nr as usize]);
        let mut hints: Vec<VoiceHint> = Vec::new();
        let mut inputs: Vec<usize> = Vec::new();
        while let Some(n) = node {
            if let Some(o) = elems.get(n).origin {
                if node_nr == self.nodes.len() as i32 - 1 {
                    let e = elems.get(n);
                    hints.push(VoiceHint {
                        ilat: e.ilat,
                        ilon: e.ilon,
                        selev: e.selev,
                        good_way: Some(n),
                        old_way: Some(n),
                        index_in_track: self.nodes.len() as i32 - 1,
                        cmd: voice::END,
                        ..VoiceHint::default()
                    });
                    inputs.insert(0, hints.len() - 1);
                }
                let oe = elems.get(o);
                node_nr -= 1;
                let mut h = VoiceHint {
                    ilat: oe.ilat,
                    ilon: oe.ilon,
                    selev: oe.selev,
                    index_in_track: node_nr,
                    good_way: Some(n),
                    old_way: Some(if oe.message.is_none() { n } else { o }),
                    ..VoiceHint::default()
                };
                if matches!(rc.turn_instruction_mode, 8 | 4 | 2 | 9)
                    && let Some(m) = self.matched_waypoint(node_nr)
                    && m.wpttype == crate::mapaccess::waypoint::WAYPOINT_TYPE_DIRECT
                {
                    h.cmd = voice::BL;
                    let src = if node_nr == 0 { o } else { n };
                    h.angle = elems.get(src).message.as_ref().map_or(0.0, |m| m.turnangle);
                    h.distance_to_next = elems.get(n).calc_distance(oe.ilon, oe.ilat) as f64;
                }
                if let Some(dm) = &self.detour_map
                    && node_nr >= 0
                    && let Some(ds) = dm.get(&oe.id_from_pos())
                {
                    for &d in ds {
                        h.add_bad_way(Self::start_section(elems, d, o));
                    }
                }
                hints.push(h);
                inputs.push(hints.len() - 1);
            }
            node = elems.get(n).origin;
        }
        let proc = VoiceHintProcessor::new(rc.turn_instruction_roundabouts, transport_mode);
        let results = proc.process(&mut hints, elems, &inputs);
        let min_distance = self.min_distance();
        let last = proc.post_process(&mut hints, elems, &results, rc.turn_instruction_catching_range, min_distance);
        let vh = self.voice_hints.as_mut().unwrap();
        for h in last {
            vh.list.push(hints[h].clone());
        }
    }
}
