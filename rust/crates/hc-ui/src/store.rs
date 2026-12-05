//! Données de l'utilisateur conservées entre deux lancements (équivalent des clés `hc.*` du localStorage
//! de l'application d'origine) : profil véhicule, Maison/Travail, destinations récentes, trajets terminés,
//! objectif mensuel, apparence. Un seul fichier JSON, écrit de façon atomique.

use chrono::{Datelike, Local};
use hc_core::profile::Profile;
use serde_json::{Value, json};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub label: String,
    pub lat: f64,
    pub lon: f64,
    /// Horodatage RFC 3339 (récents).
    pub at: String,
}

#[derive(Clone, Debug)]
pub struct Trip {
    pub id: String,
    pub at: String,
    pub label: String,
    pub destination: Saved,
    pub km: f64,
    pub saving: f64,
    pub saving_available: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    Auto,
    Light,
    Dark,
}

pub struct Store {
    pub profile: Profile,
    pub home: Option<Saved>,
    pub work: Option<Saved>,
    pub destinations: Vec<Saved>,
    pub completed: Vec<Trip>,
    pub goal: f64,
    pub appearance: Appearance,
    pub tunnel_theme: bool,
    pub tomtom_key: String,
    pub traffic_routing: bool,
    /// Signaler les zones de contrôle possibles (radars fixes publiés).
    pub danger_zones: bool,
    /// Caméra inclinée (3D) pendant le guidage.
    pub view_3d: bool,
    /// Chercher une nouvelle version au lancement puis toutes les 6 h.
    pub auto_update: bool,
    /// Dernier plan lancé (départ, arrivée) : repris au lancement, effacé à l'arrivée.
    pub last_plan: Option<(Saved, Saved)>,
    path: Option<PathBuf>,
}

pub fn data_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("HC_DATA") {
        return p.into();
    }
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(".local/share/hypercruise")
}

fn num(v: &Value, k: &str, d: f64) -> f64 {
    v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite()).unwrap_or(d)
}
fn flag(v: &Value, k: &str, d: bool) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(d)
}

fn saved_from(v: &Value) -> Option<Saved> {
    Some(Saved {
        label: v.get("label")?.as_str()?.to_string(),
        lat: v.get("lat")?.as_f64()?,
        lon: v.get("lon")?.as_f64()?,
        at: v.get("at").and_then(Value::as_str).unwrap_or("").to_string(),
    })
}

fn saved_json(s: &Saved) -> Value {
    json!({"label": s.label, "lat": s.lat, "lon": s.lon, "at": s.at})
}

pub fn profile_from(v: &Value) -> Profile {
    let d = Profile::default();
    Profile {
        name: v.get("name").and_then(Value::as_str).map(str::to_string).unwrap_or(d.name),
        base: num(v, "base", d.base).clamp(1.0, 30.0),
        price: num(v, "price", d.price).clamp(0.3, 6.0),
        toll_class: num(v, "toll_class", d.toll_class).clamp(1.0, 5.0),
        voice: flag(v, "voice", d.voice),
        no_tolls: flag(v, "no_tolls", d.no_tolls),
        mass: num(v, "mass", d.mass).clamp(300.0, 6000.0),
        calibration_mass: num(v, "calibration_mass", d.calibration_mass).clamp(300.0, 6000.0),
        heading_up: flag(v, "heading_up", d.heading_up),
        no_highways: flag(v, "no_highways", d.no_highways),
        force_main_axes: flag(v, "force_main_axes", d.force_main_axes),
        extreme: flag(v, "extreme", d.extreme),
        ..d
    }
}

pub fn profile_json(p: &Profile) -> Value {
    json!({
        "name": p.name, "base": p.base, "price": p.price, "toll_class": p.toll_class, "voice": p.voice,
        "no_tolls": p.no_tolls, "mass": p.mass, "calibration_mass": p.calibration_mass, "heading_up": p.heading_up,
        "no_highways": p.no_highways, "force_main_axes": p.force_main_axes, "extreme": p.extreme,
    })
}

impl Store {
    /// Charge `store.json` ; un fichier absent ou illisible donne les valeurs par défaut.
    pub fn load() -> Self {
        let path = data_dir().join("store.json");
        let v: Value = match std::fs::read_to_string(&path) {
            Ok(t) => serde_json::from_str(&t).unwrap_or_else(|e| {
                // Fichier abîmé : le garder de côté, sinon la prochaine sauvegarde écraserait l'historique.
                eprintln!("store.json illisible ({e}) : copie dans store.json.corrupt");
                let _ = std::fs::copy(&path, path.with_extension("json.corrupt"));
                Value::Null
            }),
            Err(_) => Value::Null,
        };
        let list = |k: &str| v.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        let completed = list("completed")
            .iter()
            .filter_map(|t| {
                Some(Trip {
                    id: t.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
                    at: t.get("at")?.as_str()?.to_string(),
                    label: t.get("label").and_then(Value::as_str).unwrap_or("").to_string(),
                    destination: saved_from(t.get("destination")?)?,
                    km: num(t, "km", 0.0),
                    saving: num(t, "saving", 0.0),
                    saving_available: flag(t, "saving_available", false),
                })
            })
            .collect();
        Self {
            profile: v.get("profile").map(profile_from).unwrap_or_default(),
            home: v.get("home").and_then(saved_from),
            work: v.get("work").and_then(saved_from),
            destinations: list("destinations").iter().filter_map(saved_from).collect(),
            completed,
            goal: num(&v, "goal", 40.0).max(1.0),
            appearance: match v.get("appearance").and_then(Value::as_str) {
                Some("light") => Appearance::Light,
                Some("dark") => Appearance::Dark,
                _ => Appearance::Auto,
            },
            tunnel_theme: flag(&v, "tunnel_theme", true),
            tomtom_key: v.get("tomtom_key").and_then(Value::as_str).unwrap_or("").to_string(),
            traffic_routing: flag(&v, "traffic_routing", true),
            danger_zones: flag(&v, "danger_zones", true),
            view_3d: flag(&v, "view_3d", true),
            auto_update: flag(&v, "auto_update", true),
            last_plan: v.get("last_plan").and_then(|p| Some((saved_from(p.get("from")?)?, saved_from(p.get("to")?)?))),
            path: Some(path),
        }
    }

    pub fn save(&self) {
        let Some(path) = &self.path else { return };
        let v = json!({
            "profile": profile_json(&self.profile),
            "home": self.home.as_ref().map(saved_json),
            "work": self.work.as_ref().map(saved_json),
            "destinations": self.destinations.iter().map(saved_json).collect::<Vec<_>>(),
            "completed": self.completed.iter().map(|t| json!({
                "id": t.id, "at": t.at, "label": t.label, "destination": saved_json(&t.destination),
                "km": t.km, "saving": t.saving, "saving_available": t.saving_available,
            })).collect::<Vec<_>>(),
            "goal": self.goal,
            "appearance": match self.appearance { Appearance::Auto => "auto", Appearance::Light => "light", Appearance::Dark => "dark" },
            "tunnel_theme": self.tunnel_theme,
            "tomtom_key": self.tomtom_key,
            "traffic_routing": self.traffic_routing,
            "danger_zones": self.danger_zones,
            "view_3d": self.view_3d,
            "auto_update": self.auto_update,
            "last_plan": self.last_plan.as_ref().map(|(a, b)| json!({"from": saved_json(a), "to": saved_json(b)})),
        });
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("json.tmp");
        // Écriture complète sur disque avant le renommage : un arrêt brutal ne laisse pas un fichier vide.
        let written = std::fs::File::create(&tmp).and_then(|mut f| {
            use std::io::Write;
            f.write_all(&serde_json::to_vec_pretty(&v).unwrap_or_default())?;
            f.sync_all()
        });
        match written.and_then(|()| std::fs::rename(&tmp, path)) {
            Ok(()) => {}
            Err(e) => eprintln!("sauvegarde de {} impossible : {e}", path.display()),
        }
    }

    /// `rememberDestination` : en tête, doublons à moins de 70 m retirés, 20 au plus.
    pub fn remember_destination(&mut self, label: &str, lat: f64, lon: f64) {
        let new = Saved { label: label.to_string(), lat, lon, at: Local::now().to_rfc3339() };
        self.destinations.retain(|d| hc_core::geo::distance([d.lat, d.lon], [lat, lon]) > 70.0);
        self.destinations.insert(0, new);
        self.destinations.truncate(20);
        self.save();
    }

    /// Enregistre un trajet terminé (500 au plus) ; sans doublon d'identifiant.
    pub fn record_trip(&mut self, trip: Trip) {
        if !trip.id.is_empty() && self.completed.iter().any(|t| t.id == trip.id) {
            return;
        }
        self.completed.push(trip);
        self.last_plan = None;
        let n = self.completed.len();
        if n > 500 {
            self.completed.drain(0..n - 500);
        }
        self.save();
    }

    /// Trajets du mois courant.
    pub fn this_month(&self) -> Vec<&Trip> {
        self.month_trips(0)
    }

    /// (année, mois) situé `back` mois avant aujourd'hui.
    pub fn month_of(back: u32) -> (i32, u32) {
        let now = Local::now();
        let idx = now.year() * 12 + now.month0() as i32 - back as i32;
        (idx.div_euclid(12), idx.rem_euclid(12) as u32 + 1)
    }

    /// Trajets d'il y a `back` mois (0 = ce mois-ci).
    pub fn month_trips(&self, back: u32) -> Vec<&Trip> {
        let (year, month) = Self::month_of(back);
        self.completed
            .iter()
            .filter(|t| {
                chrono::DateTime::parse_from_rfc3339(&t.at)
                    .map(|d| d.with_timezone(&Local))
                    .is_ok_and(|d| d.year() == year && d.month() == month)
            })
            .collect()
    }

    /// Mois les plus anciens ayant des trajets : combien de mois en arrière il faut remonter au plus.
    pub fn oldest_month_back(&self) -> u32 {
        let now = Local::now();
        let here = now.year() * 12 + now.month0() as i32;
        self.completed
            .iter()
            .filter_map(|t| chrono::DateTime::parse_from_rfc3339(&t.at).ok())
            .map(|d| {
                let d = d.with_timezone(&Local);
                (here - (d.year() * 12 + d.month0() as i32)).max(0) as u32
            })
            .max()
            .unwrap_or(0)
    }

    pub fn month_saving_back(&self, back: u32) -> f64 {
        self.month_trips(back).iter().map(|t| t.saving).sum()
    }

    /// Dernier trajet terminé vers un lieu à moins de 300 m de `p` (`lastTripTo`).
    pub fn last_trip_to(&self, lat: f64, lon: f64) -> Option<&Trip> {
        self.completed.iter().rev().find(|t| hc_core::geo::distance([t.destination.lat, t.destination.lon], [lat, lon]) < 300.0)
    }

    pub fn month_saving(&self) -> f64 {
        self.this_month().iter().map(|t| t.saving).sum()
    }

    pub fn total_km(&self) -> f64 {
        self.completed.iter().map(|t| t.km).sum()
    }

    /// Économies par semaine du mois (cinq barres : jours 1-7, 8-14, …).
    pub fn weeks(&self, back: u32) -> [f64; 5] {
        let mut w = [0.0; 5];
        for t in self.month_trips(back) {
            if let Ok(d) = chrono::DateTime::parse_from_rfc3339(&t.at) {
                w[(((d.with_timezone(&Local).day() - 1) / 7) as usize).min(4)] += t.saving;
            }
        }
        w
    }
}

/// Date lisible « 29/11/2026 » d'un horodatage RFC 3339.
pub fn short_date(at: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(at).map(|d| d.with_timezone(&Local).format("%d/%m/%Y").to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_round_trip() {
        let mut p = Profile { name: "Test".into(), no_tolls: true, price: 1.9, ..Profile::default() };
        p.toll_class = 2.0;
        assert_eq!(profile_from(&profile_json(&p)), p);
    }

    #[test]
    fn weeks_and_goal() {
        let mut s = Store { path: None, ..Store::load() };
        s.completed.clear();
        let now = Local::now();
        s.completed.push(Trip {
            id: "a".into(),
            at: now.to_rfc3339(),
            label: "A → B".into(),
            destination: Saved { label: "B".into(), lat: 0.0, lon: 0.0, at: String::new() },
            km: 120.0,
            saving: 3.5,
            saving_available: true,
        });
        assert!((s.month_saving() - 3.5).abs() < 1e-9);
        assert!((s.weeks(0).iter().sum::<f64>() - 3.5).abs() < 1e-9);
        assert_eq!(s.total_km(), 120.0);
    }
}
