//! Modèle cinématique et thermique (`KinematicModel.java`).

use crate::expressions::ExpressionContext;
use crate::expressions::lookup::java_float_to_string;
use std::collections::HashMap;

pub use crate::expressions::context::java_parse_float;

/// Index des sorties lues par le modèle dans les contextes voie et nœud.
#[derive(Clone, Copy, Debug, Default)]
struct OutputIdx {
    way_maxspeed: usize,
    way_maxspeed_explicit: usize,
    way_minspeed: usize,
    node_maxspeed: usize,
    way_cruise_speed: usize,
    way_thermal_preference: usize,
    way_road_penalty: usize,
    node_thermal_wait: usize,
    way_thermal_structure: usize,
    node_thermal_signal: usize,
}

#[derive(Clone, Debug, Default)]
pub struct KinematicModel {
    idx: OutputIdx,
    init_done: bool,
    pub turn_angle_decay_time: f64,
    pub f_roll: f64,
    pub f_air: f64,
    pub f_recup: f64,
    pub p_standby: f64,
    pub outside_temp: f64,
    pub recup_efficiency: f64,
    pub totalweight: f64,
    pub vmax: f64,
    pub left_way_speed: f64,
    pub right_way_speed: f64,
    pub pw: f64,
    pub cost0: f64,
    pub thermal_fuel_model: bool,
    pub thermal_time_only: bool,
    pub thermal_efficiency: f64,
    pub thermal_fuel_joules_per_liter: f64,
    pub thermal_idle_liters_per_second: f64,
    pub thermal_acceleration: f64,
    pub thermal_wheel_power: f64,
    pub thermal_time_weight: f64,
    pub thermal_min_liters_per_meter: f64,
    pub thermal_lateral_acceleration: f64,
    pub thermal_elevation_window: f64,
    pub thermal_braking: f64,
    pub thermal_anticipation: bool,
    pub thermal_local_preference: f64,
    pub thermal_accounting: bool,
    pub thermal_signal_merge_meters: f64,
    last_effective_limit: std::cell::Cell<f64>,
    last_breaking_speed: std::cell::Cell<f64>,
}

impl KinematicModel {
    /// `init` : lit les paramètres (valeurs injectées, sinon variables du profil) et, comme Java,
    /// recopie les valeurs lues dans `params` (texte `Float.toString`).
    pub fn init(
        &mut self,
        way: &mut ExpressionContext,
        node: &mut ExpressionContext,
        params: &mut HashMap<String, String>,
    ) -> Result<(), String> {
        if !self.init_done {
            let w = |c: &mut ExpressionContext, n: &str| c.output_variable_index(n, false).map(|i| i.expect("index"));
            self.idx = OutputIdx {
                way_maxspeed: w(way, "maxspeed")?,
                way_maxspeed_explicit: w(way, "maxspeed_explicit")?,
                way_minspeed: w(way, "minspeed")?,
                node_maxspeed: w(node, "maxspeed")?,
                way_cruise_speed: w(way, "cruise_speedlimit")?,
                way_thermal_preference: w(way, "thermal_preference_lpkm")?,
                way_road_penalty: w(way, "thermal_road_penalty_spkm")?,
                node_thermal_wait: w(node, "thermal_wait_seconds")?,
                way_thermal_structure: w(way, "thermal_structure")?,
                node_thermal_signal: w(node, "thermal_signal")?,
            };
            self.init_done = true;
        }
        let mut get = |name: &str, default: f32| -> Result<f32, String> {
            if let Some(s) = params.get(name) {
                return java_parse_float(s).ok_or_else(|| format!("NumberFormatException: {s}"));
            }
            let v = way.variable_value(name, default);
            params.insert(name.to_string(), java_float_to_string(v));
            Ok(v)
        };
        self.turn_angle_decay_time = get("turnAngleDecayTime", 5.0)? as f64;
        self.f_roll = get("f_roll", 232.0)? as f64;
        self.f_air = get("f_air", 0.4)? as f64;
        self.f_recup = get("f_recup", 400.0)? as f64;
        self.p_standby = get("p_standby", 250.0)? as f64;
        self.outside_temp = get("outside_temp", 20.0)? as f64;
        self.recup_efficiency = get("recup_efficiency", 0.7)? as f64;
        self.totalweight = get("totalweight", 1640.0)? as f64;
        self.vmax = get("vmax", 80.0)? as f64 / 3.6;
        self.left_way_speed = get("leftWaySpeed", 12.0)? as f64 / 3.6;
        self.right_way_speed = get("rightWaySpeed", 12.0)? as f64 / 3.6;
        self.pw = 2.0 * self.f_air * self.vmax * self.vmax * self.vmax - self.p_standby;
        self.cost0 = (self.pw + self.p_standby) / self.vmax + self.f_roll + self.f_air * self.vmax * self.vmax;
        self.thermal_fuel_model = get("thermal_fuel_model", 0.0)? != 0.0;
        self.thermal_time_only = get("thermal_time_only", 0.0)? != 0.0;
        if self.thermal_fuel_model {
            self.thermal_efficiency = get("thermal_efficiency", 0.28)? as f64;
            self.thermal_fuel_joules_per_liter = get("thermal_fuel_mj_per_liter", 36.0)? as f64 * 1_000_000.0;
            self.thermal_idle_liters_per_second = get("thermal_idle_lph", 0.7)? as f64 / 3600.0;
            self.thermal_acceleration = get("thermal_acceleration", 0.45)? as f64;
            self.thermal_lateral_acceleration = get("thermal_lateral_acceleration", 1.5)? as f64;
            self.thermal_wheel_power = get("thermal_wheel_power_kw", 58.0)? as f64 * 1000.0;
            self.thermal_time_weight = get("thermal_time_lph", 0.0)? as f64 / 3600.0;
            self.thermal_elevation_window = get("thermal_elevation_window_m", 40.0)? as f64;
            self.thermal_braking = get("thermal_braking", 0.5)? as f64;
            self.thermal_anticipation = get("thermal_anticipation", 1.0)? != 0.0;
            self.thermal_local_preference = get("thermal_local_preference", 1.0)? as f64;
            self.thermal_accounting = get("lab_thermal_accounting", 0.0)? != 0.0;
            self.thermal_signal_merge_meters = get("lab_signal_merge_m", 0.0)? as f64;
            let invalid = !(self.thermal_efficiency > 0.0 && self.thermal_efficiency <= 1.0)
                || self.thermal_idle_liters_per_second <= 0.0
                || self.vmax <= 0.0
                || self.thermal_acceleration <= 0.0
                || self.thermal_wheel_power <= 0.0
                || self.thermal_time_weight < 0.0
                || self.thermal_braking <= 0.0
                || self.thermal_elevation_window < 0.0
                || self.thermal_local_preference < 0.0
                || self.thermal_lateral_acceleration <= 0.0
                || self.thermal_signal_merge_meters < 0.0;
            if invalid {
                return Err("invalid experimental thermal parameters".into());
            }
            self.thermal_min_liters_per_meter = self.thermal_idle_liters_per_second / self.vmax;
            self.cost0 = if self.thermal_time_only { 1.0 / self.vmax } else { self.thermal_min_liters_per_meter };
        }
        Ok(())
    }

    pub fn way_maxspeed(&self, way: &ExpressionContext) -> f32 {
        way.var(self.idx.way_maxspeed) / 3.6f32
    }

    pub fn way_maxspeed_explicit(&self, way: &ExpressionContext) -> f32 {
        way.var(self.idx.way_maxspeed_explicit) / 3.6f32
    }

    pub fn way_minspeed(&self, way: &ExpressionContext) -> f32 {
        way.var(self.idx.way_minspeed) / 3.6f32
    }

    pub fn node_maxspeed(&self, node: &ExpressionContext) -> f32 {
        node.var(self.idx.node_maxspeed) / 3.6f32
    }

    pub fn thermal_score(&self, liters: f64, seconds: f64) -> f64 {
        (if self.thermal_time_only { seconds } else { liters + seconds * self.thermal_time_weight }) / self.cost0
    }

    pub fn road_penalty(&self, way: &ExpressionContext) -> f64 {
        way.var(self.idx.way_road_penalty) as f64
    }

    pub fn thermal_preference(&self, way: &ExpressionContext) -> f64 {
        way.var(self.idx.way_thermal_preference) as f64
    }

    pub fn thermal_wait(&self, node: &ExpressionContext) -> f64 {
        node.var(self.idx.node_thermal_wait) as f64
    }

    pub fn is_thermal_structure(&self, way: &ExpressionContext) -> bool {
        way.var(self.idx.way_thermal_structure) > 0.0
    }

    pub fn is_thermal_signal(&self, node: &ExpressionContext) -> bool {
        node.var(self.idx.node_thermal_signal) > 0.0
    }

    pub fn effective_speed_limit(&self, way: &ExpressionContext) -> f64 {
        if self.thermal_fuel_model {
            let cruise = way.var(self.idx.way_cruise_speed) as f64;
            let c = if cruise > 0.0 { cruise / 3.6 } else { 999.0 };
            return self.vmax.min((self.way_maxspeed(way) as f64).min(c));
        }
        let minspeed = self.way_minspeed(way) as f64;
        let espeed = if minspeed > self.vmax { minspeed } else { self.vmax };
        let maxspeed = self.way_maxspeed(way) as f64;
        if maxspeed < espeed { maxspeed } else { espeed }
    }

    pub fn breaking_speed(&self, vl: f64) -> f64 {
        if vl == self.last_effective_limit.get() {
            return self.last_breaking_speed.get();
        }
        let mut v = vl * 0.8;
        let pw2 = self.pw + self.p_standby;
        let e = self.recup_efficiency;
        let x0 = pw2 / vl + self.f_air * e * vl * vl + (1.0 - e) * self.f_roll;
        for _ in 0..5 {
            let v2 = v * v;
            let x = pw2 / v + self.f_air * e * v2 - x0;
            let dx = 2.0 * e * self.f_air * v - pw2 / v2;
            v -= x / dx;
        }
        self.last_effective_limit.set(vl);
        self.last_breaking_speed.set(v);
        v
    }
}

/// `KinematicPath.curveSpeed` : vitesse de confort latéral dans une courbe.
pub fn curve_speed(km: &KinematicModel, previous: f64, dist: f64, angle: f64) -> f64 {
    let radians = angle.abs() * std::f64::consts::PI / 180.0;
    if radians < 0.0001 {
        return km.vmax;
    }
    let adjacent = (previous + dist) * 0.5;
    let radius = adjacent / (2.0 * (radians.min(std::f64::consts::PI) * 0.5).sin());
    km.vmax.min((km.thermal_lateral_acceleration * radius).sqrt())
}

/// `ThermalGeometry.advanceElevationLag`.
pub fn advance_elevation_lag(lag: f64, distance: f64, change: f64, window: f64) -> f64 {
    if !(window > 0.0) || !(distance > 0.0) {
        return 0.0;
    }
    let alpha = -(-distance / window).exp_m1();
    lag * (1.0 - alpha) + change * window / distance * alpha
}

/// `ThermalGeometry.brakingEnvelope`.
pub fn braking_envelope(distance: &[f64], speed: &mut [f64], deceleration: f64) {
    for i in (0..speed.len().saturating_sub(1)).rev() {
        speed[i] = speed[i].min((speed[i + 1] * speed[i + 1] + 2.0 * deceleration * (distance[i + 1] - distance[i])).sqrt());
    }
}
