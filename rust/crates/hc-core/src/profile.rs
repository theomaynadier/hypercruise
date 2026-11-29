//! Profil véhicule et préférences (`HC.defaults` + réglages de l'utilisateur).

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub base: f64,
    pub price: f64,
    pub toll_class: f64,
    pub voice: bool,
    pub no_tolls: bool,
    pub mass: f64,
    pub calibration_mass: f64,
    pub fuel_energy: f64,
    pub crr: f64,
    pub cd_a: f64,
    pub air_density: f64,
    pub aux_power: f64,
    pub idle_rate: f64,
    pub urban_stops: f64,
    pub low_speed_loss: f64,
    pub engine_power: f64,
    pub drive_efficiency: f64,
    pub high_load_loss: f64,
    pub heading_up: bool,
    pub no_highways: bool,
    pub force_main_axes: bool,
    pub extreme: bool,
    pub flat_priority: f64,
    pub urban_priority: f64,
    pub small_priority: f64,
}

impl Default for Profile {
    /// `HC.defaults`.
    fn default() -> Self {
        Self {
            name: "Peugeot 306 · 1.9 TD".into(),
            base: 3.5,
            price: 1.75,
            toll_class: 1.0,
            voice: true,
            no_tolls: false,
            mass: 1300.0,
            calibration_mass: 1300.0,
            fuel_energy: 36e6,
            crr: 0.012,
            cd_a: 0.65,
            air_density: 1.2,
            aux_power: 700.0,
            idle_rate: 0.7,
            urban_stops: 1.0,
            low_speed_loss: 0.4,
            engine_power: 66000.0,
            drive_efficiency: 0.88,
            high_load_loss: 0.12,
            heading_up: true,
            no_highways: false,
            force_main_axes: false,
            extreme: false,
            flat_priority: 2.0,
            urban_priority: 3.0,
            small_priority: 3.0,
        }
    }
}

impl Profile {
    /// `physicalKey(p)` : clé du calcul physique natif.
    pub fn physical_key(&self) -> String {
        use crate::js::number_to_string as n;
        format!("[{},{},{}]", n(self.base), n(self.mass), n(self.calibration_mass))
    }

    /// `Number(p.tollClass || 1)`.
    pub fn vehicle_class(&self) -> i32 {
        if self.toll_class == 0.0 || self.toll_class.is_nan() { 1 } else { self.toll_class as i32 }
    }
}
