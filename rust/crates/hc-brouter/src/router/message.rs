//! Données par tronçon d'un tracé détaillé (`MessageData.java`) et comptabilité thermique
//! (`ThermalAccounting.java`).

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThermalAccounting {
    pub traction_liters: f64,
    pub auxiliary_liters: f64,
    pub idle_topup_liters: f64,
    pub wait_liters: f64,
    pub moving_seconds: f64,
    pub waiting_seconds: f64,
    pub meters: f64,
    pub junction_wait_seconds: f64,
    pub node_wait_seconds: f64,
    pub rolling_joules: f64,
    pub air_joules: f64,
    pub uphill_joules: f64,
    pub downhill_joules: f64,
    pub kinetic_joules: f64,
    pub braking_joules: f64,
    pub clipped_kinetic_joules: f64,
    pub structure_meters: f64,
    pub structure_raw_ascent: f64,
    pub structure_modeled_ascent: f64,
    pub structure_ways: f64,
    pub signal_events: f64,
    pub duplicate_signal_nodes: f64,
}

impl ThermalAccounting {
    pub fn add(&mut self, t: &ThermalAccounting) {
        self.traction_liters += t.traction_liters;
        self.auxiliary_liters += t.auxiliary_liters;
        self.idle_topup_liters += t.idle_topup_liters;
        self.wait_liters += t.wait_liters;
        self.moving_seconds += t.moving_seconds;
        self.waiting_seconds += t.waiting_seconds;
        self.meters += t.meters;
        self.junction_wait_seconds += t.junction_wait_seconds;
        self.node_wait_seconds += t.node_wait_seconds;
        self.rolling_joules += t.rolling_joules;
        self.air_joules += t.air_joules;
        self.uphill_joules += t.uphill_joules;
        self.downhill_joules += t.downhill_joules;
        self.kinetic_joules += t.kinetic_joules;
        self.braking_joules += t.braking_joules;
        self.clipped_kinetic_joules += t.clipped_kinetic_joules;
        self.structure_meters += t.structure_meters;
        self.structure_raw_ascent += t.structure_raw_ascent;
        self.structure_modeled_ascent += t.structure_modeled_ascent;
        self.structure_ways += t.structure_ways;
        self.signal_events += t.signal_events;
        self.duplicate_signal_nodes += t.duplicate_signal_nodes;
    }

    /// Champs dans l'ordre de `ThermalAccounting.json()`.
    pub fn fields(&self) -> [(&'static str, f64); 22] {
        [
            ("tractionLiters", self.traction_liters),
            ("auxiliaryLiters", self.auxiliary_liters),
            ("idleTopupLiters", self.idle_topup_liters),
            ("waitLiters", self.wait_liters),
            ("movingSeconds", self.moving_seconds),
            ("waitingSeconds", self.waiting_seconds),
            ("junctionWaitSeconds", self.junction_wait_seconds),
            ("nodeWaitSeconds", self.node_wait_seconds),
            ("meters", self.meters),
            ("rollingJoules", self.rolling_joules),
            ("airJoules", self.air_joules),
            ("uphillJoules", self.uphill_joules),
            ("downhillJoules", self.downhill_joules),
            ("kineticJoules", self.kinetic_joules),
            ("brakingJoules", self.braking_joules),
            ("clippedKineticJoules", self.clipped_kinetic_joules),
            ("structureMeters", self.structure_meters),
            ("structureRawAscent", self.structure_raw_ascent),
            ("structureModeledAscent", self.structure_modeled_ascent),
            ("structureWays", self.structure_ways),
            ("signalEvents", self.signal_events),
            ("duplicateSignalNodes", self.duplicate_signal_nodes),
        ]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MessageData {
    pub linkdist: i32,
    pub linkelevationcost: i32,
    pub linkturncost: i32,
    pub linknodecost: i32,
    pub linkinitcost: i32,
    pub costfactor: f32,
    pub priorityclassifier: i32,
    pub classifiermask: i32,
    pub turnangle: f32,
    pub way_key_values: Option<String>,
    pub node_key_values: Option<String>,
    pub lon: i32,
    pub lat: i32,
    pub ele: i16,
    pub time: f32,
    pub energy: f32,
    pub thermal_accounting: Option<ThermalAccounting>,
    pub vmax_explicit: i32,
    pub vmax: i32,
    pub vmin: i32,
    pub vnode0: i32,
    pub vnode1: i32,
    pub extra_time: i32,
}

impl Default for MessageData {
    fn default() -> Self {
        Self {
            linkdist: 0,
            linkelevationcost: 0,
            linkturncost: 0,
            linknodecost: 0,
            linkinitcost: 0,
            costfactor: 0.0,
            priorityclassifier: 0,
            classifiermask: 0,
            turnangle: 0.0,
            way_key_values: None,
            node_key_values: None,
            lon: 0,
            lat: 0,
            ele: 0,
            time: 0.0,
            energy: 0.0,
            thermal_accounting: None,
            vmax_explicit: -1,
            vmax: -1,
            vmin: -1,
            vnode0: 999,
            vnode1: 999,
            extra_time: 0,
        }
    }
}

impl MessageData {
    /// Ligne de message BRouter (`toMessage`), `None` sans tags de voie.
    pub fn to_message(&self) -> Option<String> {
        let way = self.way_key_values.as_ref()?;
        let i_cost = (self.costfactor * 1000.0 + 0.5) as i32;
        Some(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.lon - 180_000_000,
            self.lat - 90_000_000,
            self.ele as i32 / 4,
            self.linkdist,
            i_cost,
            self.linkelevationcost,
            self.linkturncost,
            self.linknodecost,
            self.linkinitcost,
            way,
            self.node_key_values.as_deref().unwrap_or(""),
            self.time as i32,
            self.energy as i64
        ))
    }

    pub fn add(&mut self, d: &MessageData) {
        self.linkdist += d.linkdist;
        self.linkelevationcost += d.linkelevationcost;
        self.linkturncost += d.linkturncost;
        self.linknodecost += d.linknodecost;
        self.linkinitcost += d.linkinitcost;
    }

    pub fn is_bad_oneway(&self) -> bool {
        self.classifiermask & 1 != 0
    }
    pub fn is_good_oneway(&self) -> bool {
        self.classifiermask & 2 != 0
    }
    pub fn is_roundabout(&self) -> bool {
        self.classifiermask & 4 != 0
    }
    pub fn is_link_type(&self) -> bool {
        self.classifiermask & 8 != 0
    }
    pub fn is_good_for_cars(&self) -> bool {
        self.classifiermask & 16 != 0
    }
}
