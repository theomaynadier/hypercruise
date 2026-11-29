//! Consignes de guidage de BRouter (`VoiceHint.java`, `VoiceHintList.java`,
//! `VoiceHintProcessor.java`), portées telles quelles.
//!
//! Les consignes sont dans une arène (elles figurent dans plusieurs listes et sont modifiées en
//! place). `good_way` et `old_way` désignent les messages des maillons du tracé, partagés comme en
//! Java (le traitement des ronds-points réécrit `goodWay.turnangle`).

// Portage ligne à ligne : les branches identiques du Java sont gardées pour la relecture.
#![allow(clippy::if_same_then_else)]

use super::message::MessageData;
use super::path::{ElemId, Elements};

pub const C: i32 = 1;
pub const TL: i32 = 2;
pub const TSLL: i32 = 3;
pub const TSHL: i32 = 4;
pub const TR: i32 = 5;
pub const TSLR: i32 = 6;
pub const TSHR: i32 = 7;
pub const KL: i32 = 8;
pub const KR: i32 = 9;
pub const TLU: i32 = 10;
pub const TRU: i32 = 11;
pub const OFFR: i32 = 12;
pub const RNDB: i32 = 13;
pub const RNLB: i32 = 14;
pub const TU: i32 = 15;
pub const BL: i32 = 16;
pub const EL: i32 = 17;
pub const ER: i32 = 18;
pub const END: i32 = 100;

pub const TRANS_MODE_FOOT: i32 = 1;
pub const TRANS_MODE_BIKE: i32 = 2;
pub const TRANS_MODE_CAR: i32 = 3;

#[derive(Clone, Debug)]
pub struct VoiceHint {
    pub ilon: i32,
    pub ilat: i32,
    pub selev: i16,
    pub cmd: i32,
    pub old_way: Option<ElemId>,
    pub good_way: Option<ElemId>,
    pub bad_ways: Option<Vec<MessageData>>,
    pub distance_to_next: f64,
    pub index_in_track: i32,
    pub angle: f32,
    pub lower_bad_way_angle: f32,
    pub higher_bad_way_angle: f32,
    pub turn_angle_consumed: bool,
    pub needs_real_turn: bool,
    pub max_bad_prio: i32,
    pub roundabout_exit: i32,
}

impl Default for VoiceHint {
    fn default() -> Self {
        Self {
            ilon: 0,
            ilat: 0,
            selev: 0,
            cmd: 0,
            old_way: None,
            good_way: None,
            bad_ways: None,
            distance_to_next: 0.0,
            index_in_track: 0,
            angle: f32::MAX,
            lower_bad_way_angle: -181.0,
            higher_bad_way_angle: 181.0,
            turn_angle_consumed: false,
            needs_real_turn: false,
            max_bad_prio: -1,
            roundabout_exit: 0,
        }
    }
}

fn msg(elems: &Elements, e: Option<ElemId>) -> &MessageData {
    elems.get(e.expect("message de voie")).message.as_deref().expect("message de voie")
}

fn msg_mut(elems: &mut Elements, e: Option<ElemId>) -> &mut MessageData {
    elems.get_mut(e.expect("message de voie")).message.as_deref_mut().expect("message de voie")
}

pub fn is_180_deg_angle(angle: f32) -> bool {
    angle.abs() <= 180.0 && angle.abs() >= 179.0
}

impl VoiceHint {
    pub fn add_bad_way(&mut self, bad: Option<MessageData>) {
        if let Some(b) = bad {
            self.bad_ways.get_or_insert_with(Vec::new).push(b);
        }
    }

    pub fn is_roundabout(&self) -> bool {
        self.roundabout_exit != 0
    }

    pub fn time(&self, elems: &Elements) -> f32 {
        self.old_way.and_then(|e| elems.get(e).message.as_ref()).map_or(0.0, |m| m.time)
    }

    pub fn has_give_way(&self, elems: &Elements) -> bool {
        let Some(old) = self.old_way.and_then(|e| elems.get(e).message.as_deref()) else { return false };
        let Some(node) = &old.node_key_values else { return false };
        let way = old.way_key_values.as_deref().unwrap_or("");
        let gw = node.contains("highway=give_way") || node.contains("highway=stop");
        if way.contains("reversedirection=yes") {
            gw && node.contains("direction=backward")
        } else {
            gw && !node.contains("direction=backward")
        }
    }

    pub fn calc_command(&mut self, elems: &Elements) {
        let good_turn = msg(elems, self.good_way).turnangle;
        if let Some(bw) = &self.bad_ways {
            for b in bw {
                if b.is_bad_oneway() {
                    continue;
                }
                if self.lower_bad_way_angle < b.turnangle && b.turnangle < good_turn {
                    self.lower_bad_way_angle = b.turnangle;
                }
                if self.higher_bad_way_angle > b.turnangle && b.turnangle > good_turn {
                    self.higher_bad_way_angle = b.turnangle;
                }
            }
        }
        let mut a = self.angle;
        if self.angle == f32::MAX {
            a = good_turn;
        }
        if self.cmd == BL {
            return;
        }
        let (lo, hi) = (self.lower_bad_way_angle, self.higher_bad_way_angle);
        self.cmd = if self.roundabout_exit > 0 {
            RNDB
        } else if self.roundabout_exit < 0 {
            RNLB
        } else if is_180_deg_angle(a) && a <= -179.0 && hi == 181.0 && lo == -181.0 {
            TU
        } else if a < -159.0 {
            TLU
        } else if a < -135.0 {
            TSHL
        } else if a < -45.0 {
            if a < -95.0 && hi < -30.0 && lo < -180.0 {
                TSHL
            } else if a > -85.0 && lo > -180.0 && hi > -10.0 {
                TSLL
            } else if a < -110.0 {
                TSHL
            } else if a > -60.0 {
                TSLL
            } else {
                TL
            }
        } else if a < -21.0 {
            if self.cmd != KR { TSLL } else { self.cmd }
        } else if a < -5.0 {
            if lo < -100.0 && hi < 45.0 {
                TSLL
            } else if lo >= -100.0 && hi < 45.0 {
                KL
            } else if lo > -35.0 && hi > 55.0 {
                KR
            } else {
                C
            }
        } else if a < 5.0 {
            if lo > -30.0 {
                KR
            } else if hi < 30.0 {
                KL
            } else {
                C
            }
        } else if a < 21.0 {
            if lo > -45.0 && hi > 100.0 {
                TSLR
            } else if lo > -45.0 && hi <= 100.0 {
                KR
            } else if lo < -55.0 && hi < 35.0 {
                KL
            } else {
                C
            }
        } else if a < 45.0 {
            TSLR
        } else if a < 135.0 {
            if a < 85.0 && hi < 180.0 && lo < 10.0 {
                TSLR
            } else if a > 95.0 && lo > 30.0 && hi > 180.0 {
                TSHR
            } else if a as f64 > 110.0 {
                TSHR
            } else if (a as f64) < 60.0 {
                TSLR
            } else {
                TR
            }
        } else if a < 159.0 {
            TSHR
        } else if is_180_deg_angle(a) && a >= 179.0 && hi == 181.0 && lo == -181.0 {
            TU
        } else {
            TRU
        };
    }
}

/// `Formatter.getJsonCommandIndex`.
pub fn json_command_index(cmd: i32, timode: i32) -> i32 {
    match cmd {
        TLU => 10,
        TU => 15,
        TSHL => 4,
        TL => 2,
        TSLL => 3,
        KL => 8,
        C => 1,
        KR => 9,
        TSLR => 6,
        TR => 5,
        TSHR => 7,
        TRU => 11,
        RNDB => 13,
        RNLB => 14,
        BL => 16,
        EL => {
            if timode == 2 || timode == 9 {
                17
            } else {
                8
            }
        }
        ER => {
            if timode == 2 || timode == 9 {
                18
            } else {
                9
            }
        }
        OFFR => 12,
        _ => panic!("unknown command: {cmd}"),
    }
}

const SIGNIFICANT_ANGLE: f64 = 22.5;
const RANGE_NEAR: f64 = 2.0;
const RANGE_WIDE: f64 = 10.0;

pub struct VoiceHintProcessor {
    explicit_roundabouts: bool,
    transport_mode: i32,
}

type Hid = usize;

impl VoiceHintProcessor {
    pub fn new(explicit_roundabouts: bool, transport_mode: i32) -> Self {
        Self { explicit_roundabouts, transport_mode }
    }

    fn sum_non_consumed(hints: &mut [VoiceHint], elems: &Elements, inputs: &[Hid], mut offset: isize, range: f64) -> f32 {
        let mut distance = 0.0;
        let mut angle = 0.0f32;
        while offset >= 0 && distance < range {
            let h = &mut hints[inputs[offset as usize]];
            offset -= 1;
            if h.turn_angle_consumed || h.cmd == BL || h.cmd == END {
                break;
            }
            let g = msg(elems, h.good_way);
            angle += g.turnangle;
            distance += g.linkdist as f64;
            h.turn_angle_consumed = true;
        }
        angle
    }

    pub fn process(&self, hints: &mut [VoiceHint], elems: &mut Elements, inputs: &[Hid]) -> Vec<Hid> {
        let mut results: Vec<Hid> = Vec::new();
        let mut distance = 0.0f64;
        let mut round_about_turn_angle = 0.0f32;
        let mut roundabout_exit = 0;
        let mut roundabout_start_idx: isize = -1;
        for hint_idx in 0..inputs.len() {
            let hi = inputs[hint_idx];
            if hints[hi].cmd == BL {
                results.push(hi);
                continue;
            }
            let (turn_angle, good_dist, current_prio, good_link) = {
                let g = msg(elems, hints[hi].good_way);
                (g.turnangle, g.linkdist, g.priorityclassifier, g.is_link_type())
            };
            if hint_idx != 0 {
                distance += good_dist as f64;
            }
            let (old_prio, old_link, old_roundabout) = {
                let o = msg(elems, hints[hi].old_way);
                (o.priorityclassifier, o.is_link_type(), o.is_roundabout())
            };
            let min_prio = old_prio.min(current_prio);
            let is_link2highway = old_link && !good_link;
            let is_highway2link = !old_link && good_link;
            if self.explicit_roundabouts && old_roundabout {
                if roundabout_start_idx == -1 {
                    roundabout_start_idx = hint_idx as isize;
                }
                round_about_turn_angle += Self::sum_non_consumed(hints, elems, inputs, hint_idx as isize, RANGE_NEAR);
                if roundabout_start_idx == hint_idx as isize
                    && let Some(bw) = &hints[hi].bad_ways
                {
                    round_about_turn_angle -= msg(elems, hints[hi].good_way).turnangle;
                    for b in bw {
                        if !b.is_bad_oneway() {
                            round_about_turn_angle += b.turnangle;
                        }
                    }
                }
                let mut is_exit = roundabout_exit == 0;
                if let Some(bw) = &hints[hi].bad_ways
                    && bw.iter().any(|b| !b.is_bad_oneway() && b.is_good_for_cars())
                {
                    is_exit = true;
                }
                if is_exit {
                    roundabout_exit += 1;
                }
                continue;
            }
            if roundabout_exit > 0 {
                {
                    let h = &mut hints[hi];
                    h.angle = round_about_turn_angle;
                    h.distance_to_next = distance;
                    h.turn_angle_consumed = true;
                    h.roundabout_exit = if round_about_turn_angle < 0.0 { roundabout_exit } else { -roundabout_exit };
                }
                msg_mut(elems, hints[hi].good_way).turnangle = round_about_turn_angle;
                let mut tmpangle = 0.0f32;
                let mut bad = Vec::new();
                let mut i = hint_idx as isize - 1;
                while i > roundabout_start_idx {
                    let vh = &hints[inputs[i as usize]];
                    let g = msg(elems, vh.good_way);
                    tmpangle += g.turnangle;
                    if let Some(bw) = &vh.bad_ways {
                        for b in bw {
                            if !b.is_bad_oneway() {
                                bad.push(MessageData {
                                    linkdist: g.linkdist,
                                    priorityclassifier: g.priorityclassifier,
                                    turnangle: tmpangle,
                                    ..MessageData::default()
                                });
                            }
                        }
                    }
                    i -= 1;
                }
                distance = 0.0;
                hints[hi].bad_ways = Some(bad);
                results.push(hi);
                round_about_turn_angle = 0.0;
                roundabout_exit = 0;
                roundabout_start_idx = -1;
                continue;
            }
            let input_next = inputs.get(hint_idx + 1).copied();
            let mut max_prio_all = -1;
            let mut max_prio_candidates = -1;
            let mut max_angle = -180.0f32;
            let mut min_angle = 180.0f32;
            let mut min_abs_ange_raw = 180.0f32;
            let mut is_badway_link = false;
            if let Some(bw) = hints[hi].bad_ways.clone() {
                for b in &bw {
                    let bad_prio = b.priorityclassifier;
                    let bad_turn = b.turnangle;
                    if b.is_link_type() {
                        is_badway_link = true;
                    }
                    if bad_prio > max_prio_all {
                        max_prio_all = bad_prio;
                        hints[hi].max_bad_prio = hints[hi].max_bad_prio.max(bad_prio);
                    }
                    if b.is_bad_oneway() {
                        if min_abs_ange_raw == 180.0 {
                            min_abs_ange_raw = turn_angle.abs();
                        }
                        continue;
                    }
                    if bad_turn.abs() - turn_angle.abs() > 80.0 {
                        if min_abs_ange_raw == 180.0 {
                            min_abs_ange_raw = turn_angle.abs();
                        }
                        continue;
                    }
                    if b.costfactor < 20.0 && bad_turn.abs() < min_abs_ange_raw {
                        min_abs_ange_raw = bad_turn.abs();
                    }
                    if bad_prio > max_prio_candidates {
                        max_prio_candidates = bad_prio;
                        hints[hi].max_bad_prio = hints[hi].max_bad_prio.max(bad_prio);
                    }
                    if bad_turn > max_angle {
                        max_angle = bad_turn;
                    }
                    if bad_turn < min_angle {
                        min_angle = bad_turn;
                    }
                }
            }
            let has_bad = hints[hi].bad_ways.is_some();
            let has_something_more_straight = turn_angle.abs() > 35.0 && has_bad;
            let no_link_but_bad_way_prio = max_prio_all > min_prio && !is_link2highway;
            let bad_way_has_prio = max_prio_candidates > current_prio;
            let is_u_turn = is_180_deg_angle(turn_angle);
            let is_bad_way_link_but_no_link = !is_highway2link && is_badway_link && turn_angle.abs() > 5.0;
            let is_link_but_no_bad_way_link = is_highway2link && !is_badway_link && turn_angle.abs() < 5.0;
            let same_prio_small_bad_angle = current_prio == old_prio
                && (min_prio - max_prio_all <= 2)
                && !is_badway_link
                && min_abs_ange_raw != 180.0
                && min_abs_ange_raw < 35.0;
            let must_give_way = self.transport_mode != TRANS_MODE_FOOT
                && has_bad
                && !bad_way_has_prio
                && (hints[hi].has_give_way(elems) || input_next.is_some_and(|n| hints[n].has_give_way(elems)));
            let unconditional = has_something_more_straight
                || no_link_but_bad_way_prio
                || bad_way_has_prio
                || is_u_turn
                || is_bad_way_link_but_no_link
                || is_link_but_no_bad_way_link
                || same_prio_small_bad_angle
                || must_give_way;
            let conditional = max_prio_candidates >= min_prio;
            if unconditional || conditional {
                hints[hi].angle = turn_angle;
                hints[hi].calc_command(elems);
                let is_straight = hints[hi].cmd == C;
                hints[hi].needs_real_turn = !unconditional && is_straight;
                if turn_angle.abs() as f64 > 5.0 {
                    if max_angle < turn_angle && max_angle > turn_angle - 45.0 - turn_angle.max(0.0) {
                        hints[hi].cmd = KR;
                    }
                    if min_angle > turn_angle && min_angle < turn_angle + 45.0 - turn_angle.min(0.0) {
                        hints[hi].cmd = KL;
                    }
                }
                if self.explicit_roundabouts {
                    hints[hi].angle = Self::sum_non_consumed(hints, elems, inputs, hint_idx as isize, RANGE_WIDE);
                } else {
                    hints[hi].turn_angle_consumed = true;
                }
                hints[hi].distance_to_next = distance;
                distance = 0.0;
                results.push(hi);
            }
            if !results.is_empty() && distance < RANGE_NEAR {
                let add = Self::sum_non_consumed(hints, elems, inputs, hint_idx as isize, RANGE_NEAR);
                let last = *results.last().unwrap();
                hints[last].angle += add;
            }
        }

        let mut results2 = Vec::new();
        let mut i = results.len();
        while i > 0 {
            i -= 1;
            let mut hint = results[i];
            if hints[hint].cmd == 0 {
                hints[hint].calc_command(elems);
            }
            if hints[hint].cmd == END {
                results2.push(hint);
                continue;
            }
            if !(hints[hint].needs_real_turn && (hints[hint].cmd == C || hints[hint].cmd == BL)) {
                let mut dist = hints[hint].distance_to_next;
                while dist < RANGE_NEAR && i > 0 {
                    let h2 = results[i - 1];
                    dist = hints[h2].distance_to_next;
                    hints[hint].distance_to_next += dist;
                    let a2 = hints[h2].angle;
                    hints[hint].angle += a2;
                    i -= 1;
                    if hints[h2].is_roundabout() {
                        hints[h2].angle = hints[hint].angle;
                        hint = h2;
                        break;
                    }
                }
                if !self.explicit_roundabouts {
                    hints[hint].roundabout_exit = 0;
                }
                hints[hint].calc_command(elems);
                results2.push(hint);
            } else if hints[hint].cmd == BL {
                results2.push(hint);
            } else if let Some(&last) = results2.last() {
                let d = hints[hint].distance_to_next;
                hints[last].distance_to_next += d;
            }
        }
        results2
    }

    pub fn post_process(&self, hints: &mut [VoiceHint], elems: &Elements, inputs: &[Hid], catching_range: f64, min_range: f64) -> Vec<Hid> {
        let mut results: Vec<Hid> = Vec::new();
        let mut input_last: Option<Hid> = None;
        let mut input_last_saved: Option<Hid> = None;
        let mut hint_idx = 0usize;
        let prio = |h: &VoiceHint| msg(elems, h.good_way).priorityclassifier;
        let good_link = |h: &VoiceHint| msg(elems, h.good_way).is_link_type();
        while hint_idx < inputs.len() {
            let input = inputs[hint_idx];
            let next_input = inputs.get(hint_idx + 1).copied();
            if hints[input].cmd == BL {
                results.push(input);
                hint_idx += 1;
                continue;
            }
            let cmd = hints[input].cmd;
            let straightish = cmd == C || cmd == KR || cmd == KL;
            match next_input {
                None => {
                    if cmd == END {
                        hint_idx += 1;
                        continue;
                    } else if straightish && !good_link(&hints[input]) {
                        if self.check_straight_hold(hints, elems, input, input_last_saved, min_range) {
                            results.push(input);
                        } else {
                            if let Some(l) = input_last {
                                let d = hints[input].distance_to_next;
                                hints[l].distance_to_next += d;
                            }
                            hint_idx += 1;
                            continue;
                        }
                    } else {
                        results.push(input);
                    }
                }
                Some(next) => {
                    if input_last_saved.is_some_and(|s| hints[s].distance_to_next > catching_range)
                        || hints[input].distance_to_next > catching_range
                    {
                        if straightish {
                            if self.check_straight_hold(hints, elems, input, input_last_saved, min_range) {
                                results.push(input);
                                input_last_saved = Some(input);
                            } else if let Some(s) = input_last_saved {
                                let d = hints[input].distance_to_next;
                                hints[s].distance_to_next += d;
                            }
                        } else if prio(&hints[input]) == 29
                            && hints[input].max_bad_prio == 30
                            && Self::check_for_next_none_motorway(hints, elems, inputs, hint_idx, 3)
                        {
                            let h = &mut hints[input];
                            if h.cmd == KR || h.cmd == TSLR {
                                h.cmd = ER;
                            } else if h.cmd == KL || h.cmd == TSLL {
                                h.cmd = EL;
                            }
                            results.push(input);
                            input_last_saved = Some(input);
                        } else {
                            let h = &hints[input];
                            let p = prio(h);
                            if (p != 28 && p != 30 && p != 26)
                                || h.is_roundabout()
                                || h.angle.abs() > 21.0
                                || (h.angle.abs() - h.lower_bad_way_angle) < 21.0
                            {
                                results.push(input);
                                input_last_saved = Some(input);
                            } else if let Some(s) = input_last_saved {
                                let d = hints[input].distance_to_next;
                                hints[s].distance_to_next += d;
                            }
                        }
                    } else if hints[input].distance_to_next < catching_range {
                        let mut dist = hints[input].distance_to_next;
                        let mut angles = hints[input].angle;
                        let mut save = false;
                        dist += hints[next].distance_to_next;
                        angles += hints[next].angle;
                        let _ = dist;
                        if straightish && !good_link(&hints[input]) {
                            if prio(&hints[input]) < hints[input].max_bad_prio {
                                if let Some(s) = input_last_saved
                                    && hints[s].cmd != C
                                    && hints[s].distance_to_next > min_range
                                    && self.transport_mode != TRANS_MODE_CAR
                                {
                                    save = true;
                                    if hints[next].cmd == C && !good_link(&hints[next]) {
                                        let d = hints[next].distance_to_next;
                                        hints[input].distance_to_next += d;
                                        hint_idx += 1;
                                    }
                                }
                            } else if let Some(s) = input_last_saved {
                                let d = hints[input].distance_to_next;
                                hints[s].distance_to_next += d;
                            }
                        } else if prio(&hints[input]) == 29 && hints[input].max_bad_prio == 30 {
                            let h = &mut hints[input];
                            if h.cmd == KR || h.cmd == TSLR {
                                h.cmd = ER;
                            } else if h.cmd == KL || h.cmd == TSLL {
                                h.cmd = EL;
                            }
                            save = true;
                        } else if is_180_deg_angle(hints[input].angle) {
                            save = true;
                        } else if self.transport_mode == TRANS_MODE_CAR && angles.abs() as f64 > 180.0 - SIGNIFICANT_ANGLE {
                            hints[input].angle = angles;
                            hints[input].calc_command(elems);
                            let d = hints[next].distance_to_next;
                            hints[input].distance_to_next += d;
                            save = true;
                            hint_idx += 1;
                        } else if (angles.abs() as f64) < SIGNIFICANT_ANGLE && hints[input].distance_to_next < min_range {
                            hints[input].angle = angles;
                            hints[input].calc_command(elems);
                            let d = hints[next].distance_to_next;
                            hints[input].distance_to_next += d;
                            save = true;
                            hint_idx += 1;
                        } else if hints[input].angle.abs() as f64 > SIGNIFICANT_ANGLE {
                            save = true;
                        } else if (hints[input].angle.abs() as f64) < SIGNIFICANT_ANGLE {
                        } else {
                            let d = hints[input].distance_to_next;
                            hints[next].distance_to_next += d;
                            save = false;
                        }
                        if save {
                            results.push(input);
                            input_last_saved = Some(input);
                        }
                    } else {
                        results.push(input);
                        input_last_saved = Some(input);
                    }
                }
            }
            input_last = Some(input);
            hint_idx += 1;
        }
        if results.last().is_some_and(|&l| hints[l].cmd == END) {
            results.pop();
        }
        results
    }

    fn check_for_next_none_motorway(hints: &[VoiceHint], elems: &Elements, inputs: &[Hid], offset: usize, testsize: usize) -> bool {
        let mut i = 1;
        while i < testsize + 1 && offset + i < inputs.len() {
            let p = msg(elems, hints[inputs[offset + i]].good_way).priorityclassifier;
            if p < 29 {
                return true;
            }
            if p == 30 {
                return false;
            }
            i += 1;
        }
        false
    }

    fn check_straight_hold(&self, hints: &[VoiceHint], elems: &Elements, input: Hid, last_saved: Option<Hid>, min_range: f64) -> bool {
        let h = &hints[input];
        if h.index_in_track == 0 {
            return false;
        }
        let bad_one_way = h.bad_ways.as_ref().is_some_and(|b| b.iter().any(|m| m.is_bad_oneway()));
        let (lo, hi) = (h.lower_bad_way_angle, h.higher_bad_way_angle);
        if bad_one_way && lo == -181.0 && hi == 181.0 {
            return false;
        }
        if (lo != -181.0 && lo.abs() > 135.0 && hi.abs() > 35.0) || (hi != 181.0 && hi > 135.0 && lo.abs() > 35.0) {
            return false;
        }
        let gp = msg(elems, h.good_way).priorityclassifier;
        let op = msg(elems, h.old_way).priorityclassifier;
        ((lo.abs() < 35.0 || hi < 35.0) || gp < h.max_bad_prio || gp > op)
            && last_saved.is_none_or(|s| hints[s].distance_to_next > min_range)
            && h.distance_to_next > min_range
    }
}
