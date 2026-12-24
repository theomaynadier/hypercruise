//! Données de l'utilisateur conservées entre deux lancements (équivalent des clés `hc.*` du localStorage
//! de l'application d'origine) : profil véhicule, Maison/Travail, destinations récentes, trajets terminés,
//! objectif mensuel, apparence. Un seul fichier JSON, écrit de façon atomique.

use chrono::{Datelike, Local};
use hc_core::profile::Profile;
use hc_core::rewards::{self, Mode, TripFact};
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
    pub mode: Mode,
    /// Durées prévue et constatée (s) ; 0 = inconnue (anciens trajets).
    pub planned_s: f64,
    pub actual_s: f64,
}

impl Trip {
    pub fn fact(&self) -> TripFact {
        TripFact {
            mode: self.mode,
            saving: self.saving_available.then_some(self.saving),
            destination: [self.destination.lat, self.destination.lon],
            planned_s: self.planned_s,
            actual_s: self.actual_s,
        }
    }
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
    /// Tenue de l'éclair, succès déjà obtenus (jamais retirés) et dernières répliques d'arrivée.
    pub skin: String,
    pub badges: Vec<String>,
    pub said: Vec<String>,
    /// Animation d'arrivée et plaisanteries de l'éclair (réglages).
    pub animations: bool,
    pub jokes: bool,
    path: Option<PathBuf>,
}

/// Ce que l'arrivée d'un trajet a changé.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reward {
    pub line: String,
    /// Succès obtenus à l'instant.
    pub unlocked: Vec<&'static str>,
    pub trips: usize,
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

fn trip_json(t: &Trip) -> Value {
    json!({
        "id": t.id, "at": t.at, "label": t.label, "destination": saved_json(&t.destination),
        "km": t.km, "saving": t.saving, "saving_available": t.saving_available,
        "mode": t.mode.id(), "planned_s": t.planned_s, "actual_s": t.actual_s,
    })
}

fn trip_from(t: &Value) -> Option<Trip> {
    Some(Trip {
        id: t.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
        at: t.get("at")?.as_str()?.to_string(),
        label: t.get("label").and_then(Value::as_str).unwrap_or("").to_string(),
        destination: saved_from(t.get("destination")?)?,
        km: num(t, "km", 0.0),
        saving: num(t, "saving", 0.0),
        saving_available: flag(t, "saving_available", false),
        mode: Mode::from_id(t.get("mode").and_then(Value::as_str).unwrap_or("")),
        planned_s: num(t, "planned_s", 0.0),
        actual_s: num(t, "actual_s", 0.0),
    })
}

fn arrival_path() -> PathBuf {
    data_dir().join("arrivee.json")
}

/// Garde une arrivée survenue écran éteint, au cas où l'application serait fermée avant de l'afficher.
pub fn keep_arrival(t: &Trip) {
    let _ = std::fs::create_dir_all(data_dir());
    if let Err(e) = std::fs::write(arrival_path(), trip_json(t).to_string()) {
        eprintln!("arrivée non gardée : {e}");
    }
}

/// Arrivée gardée par `keep_arrival`, pas encore passée dans le bilan.
fn kept_arrival() -> Option<Trip> {
    trip_from(&serde_json::from_str(&std::fs::read_to_string(arrival_path()).ok()?).ok()?)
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
        let words = |k: &str| list(k).iter().filter_map(|x| x.as_str().map(str::to_string)).collect::<Vec<_>>();
        let completed = list("completed").iter().filter_map(trip_from).collect();
        let mut store = Self {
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
            skin: v.get("skin").and_then(Value::as_str).unwrap_or("classique").to_string(),
            badges: words("badges"),
            said: words("said"),
            animations: flag(&v, "animations", true),
            jokes: flag(&v, "jokes", true),
            path: Some(path),
        };
        // Les trajets d'avant les succès comptent aussi : leurs badges sont acquis sans annonce.
        store.earn_badges();
        if let Some(t) = kept_arrival() {
            store.record_trip(t);
        }
        store
    }

    pub fn save(&self) {
        let Some(path) = &self.path else { return };
        let v = json!({
            "profile": profile_json(&self.profile),
            "home": self.home.as_ref().map(saved_json),
            "work": self.work.as_ref().map(saved_json),
            "destinations": self.destinations.iter().map(saved_json).collect::<Vec<_>>(),
            "completed": self.completed.iter().map(trip_json).collect::<Vec<_>>(),
            "goal": self.goal,
            "appearance": match self.appearance { Appearance::Auto => "auto", Appearance::Light => "light", Appearance::Dark => "dark" },
            "tunnel_theme": self.tunnel_theme,
            "tomtom_key": self.tomtom_key,
            "traffic_routing": self.traffic_routing,
            "danger_zones": self.danger_zones,
            "view_3d": self.view_3d,
            "auto_update": self.auto_update,
            "skin": self.skin, "badges": self.badges, "said": self.said,
            "animations": self.animations, "jokes": self.jokes,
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

    /// Ajoute les succès nouvellement atteints et les renvoie.
    fn earn_badges(&mut self) -> Vec<rewards::Achievement> {
        let fresh: Vec<_> =
            rewards::achievements(&self.facts()).into_iter().filter(|a| a.unlocked() && !self.badges.iter().any(|b| b == a.id)).collect();
        self.badges.extend(fresh.iter().map(|a| a.id.to_string()));
        fresh
    }

    pub fn facts(&self) -> Vec<TripFact> {
        self.completed.iter().map(Trip::fact).collect()
    }

    /// Une tenue est disponible si elle est offerte ou si son succès a été obtenu un jour.
    pub fn skin_open(&self, s: &rewards::Skin) -> bool {
        s.needs.is_none_or(|n| self.badges.iter().any(|b| b == n))
    }

    pub fn skin(&self) -> &'static rewards::Skin {
        rewards::SKINS.iter().find(|s| s.id == self.skin && self.skin_open(s)).unwrap_or(&rewards::SKINS[0])
    }

    /// Enregistre un trajet terminé (500 au plus) ; un doublon ne compte pas et ne rapporte rien.
    pub fn record_trip(&mut self, trip: Trip) -> Option<Reward> {
        if !trip.id.is_empty() && self.completed.iter().any(|t| t.id == trip.id) {
            return None;
        }
        let fact = trip.fact();
        self.completed.push(trip);
        let fresh = self.earn_badges();
        let trips = self.completed.len();
        let line = rewards::line(rewards::classify(&fact, !fresh.is_empty()), trips, &self.said).to_string();
        self.said.push(line.clone());
        self.said.drain(..self.said.len().saturating_sub(5));
        self.last_plan = None;
        let n = self.completed.len();
        if n > 500 {
            self.completed.drain(0..n - 500);
        }
        self.save();
        if self.path.is_some() {
            let _ = std::fs::remove_file(arrival_path());
        }
        Some(Reward { line, unlocked: fresh.iter().map(|a| a.name).collect(), trips })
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
            mode: Mode::Eco,
            planned_s: 0.0,
            actual_s: 0.0,
        });
        assert!((s.month_saving() - 3.5).abs() < 1e-9);
        assert!((s.weeks(0).iter().sum::<f64>() - 3.5).abs() < 1e-9);
        assert_eq!(s.total_km(), 120.0);
    }
    #[test]
    fn a_trip_rewards_once() {
        let mut s = Store { path: None, ..Store::load() };
        (s.completed, s.badges, s.said) = (Vec::new(), Vec::new(), Vec::new());
        let to = Saved { label: "B".into(), lat: 43.0, lon: 0.0, at: String::new() };
        let trip = Trip {
            id: "a".into(),
            at: Local::now().to_rfc3339(),
            label: String::new(),
            destination: to,
            km: 1.0,
            saving: 2.0,
            saving_available: true,
            mode: Mode::Eco,
            planned_s: 0.0,
            actual_s: 0.0,
        };
        let r = s.record_trip(trip.clone()).unwrap();
        assert_eq!(r.unlocked, ["Premier centime"]);
        assert!(s.record_trip(trip).is_none(), "un doublon ne rapporte rien");
        assert_eq!((s.completed.len(), s.badges.len()), (1, 1));
    }
}
