//! Trafic en direct par TomTom « Flow Segment Data » (port de `TrafficFlow.java`) : quelques points du
//! trajet sont interrogés, bornés en débit, et alimentent `hc_core::traffic`. Sans clé, rien n'est envoyé.
//! Ces mesures ne sont pas une prévision : le moteur les pondère selon leur âge.

use hc_core::geo::LatLon;
use hc_core::planner::Traffic;
use hc_core::profile::Profile;
use hc_core::route::Route;
use hc_core::traffic::{self, Observation};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TTL_MS: f64 = 180_000.0;
const MAX_POINTS: usize = 12;
/// Au plus 24 requêtes réseau par fenêtre de 5 minutes.
const WINDOW_MS: f64 = 300_000.0;
const WINDOW_MAX: u32 = 24;
const KEEP: usize = 96;

static SHARED: std::sync::LazyLock<Mutex<TomTom>> = std::sync::LazyLock::new(|| Mutex::new(TomTom::default()));

/// Verrou du trafic partagé par la planification et le recalcul en guidage (cache et limites de débit communs) ; un fil mort en plein calcul ne doit pas figer l'interface.
pub fn lock() -> std::sync::MutexGuard<'static, TomTom> {
    SHARED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Accès au trafic partagé pour le planificateur : le verrou n'est tenu que pour préparer et fusionner,
/// jamais pendant les requêtes réseau (sinon l'interface, qui lit les observations, attendrait la fin du calcul).
pub struct SharedTraffic;

impl Traffic for SharedTraffic {
    fn refresh(&mut self, routes: &[&Route], progress: usize, max: usize) -> Result<(), String> {
        let Some(job) = lock().begin_refresh(routes, progress, max) else { return Ok(()) };
        let found = job.fetch()?;
        lock().finish_refresh(job, found);
        Ok(())
    }

    fn apply(&mut self, route: &mut Route, p: &Profile, at: Option<f64>) {
        lock().apply(route, p, at);
    }

    fn avoid(&self, route: &Route) -> Vec<String> {
        traffic::avoid(route)
    }

    fn status(&self) -> Value {
        Traffic::status(&*lock())
    }

    fn enabled(&self) -> bool {
        Traffic::enabled(&*lock())
    }
}

/// Une actualisation préparée sous verrou : points déjà en cache et points à interroger.
pub struct RefreshJob {
    now: f64,
    points: usize,
    fresh: Vec<Observation>,
    todo: Vec<(String, LatLon)>,
    key: String,
    limits: Arc<Mutex<Limits>>,
    failure: Arc<Mutex<String>>,
}

impl RefreshJob {
    /// Requêtes réseau (à lancer sans verrou).
    fn fetch(&self) -> Result<Vec<(String, Option<Observation>)>, String> {
        if self.todo.is_empty() {
            return Ok(Vec::new());
        }
        let client = hc_map::net::client_builder()
            .user_agent("Hypercruise (trafic)")
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(8))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        let (key, limits, failure) = (&self.key, &self.limits, &self.failure);
        Ok(std::thread::scope(|s| {
            let handles: Vec<_> = self
                .todo
                .chunks(self.todo.len().div_ceil(3).max(1))
                .map(|chunk| {
                    let client = &client;
                    s.spawn(move || chunk.iter().map(|(id, p)| (id.clone(), fetch(client, key, *p, limits, failure))).collect::<Vec<_>>())
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        }))
    }
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64)
}

#[derive(Default)]
struct Limits {
    window_start: f64,
    count: u32,
    blocked_until: f64,
}

pub struct TomTom {
    key: String,
    enabled: bool,
    observations: Vec<Observation>,
    cache: HashMap<String, (f64, Observation)>,
    limits: Arc<Mutex<Limits>>,
    status: &'static str,
    failure: Arc<Mutex<String>>,
}

impl Default for TomTom {
    fn default() -> Self {
        Self {
            key: String::new(),
            enabled: false,
            observations: Vec::new(),
            cache: HashMap::new(),
            limits: Arc::default(),
            status: "disabled",
            failure: Arc::default(),
        }
    }
}

impl TomTom {
    /// Applique la clé et l'interrupteur des réglages ; changer de clé vide le cache.
    pub fn configure(&mut self, key: &str, enabled: bool) {
        let key = key.trim();
        if key != self.key {
            self.cache.clear();
            self.observations.clear();
            *self.limits.lock().unwrap() = Limits::default();
            self.key = key.to_string();
        }
        self.enabled = enabled && !key.is_empty();
        if !self.enabled {
            self.observations.clear();
            self.status = "disabled";
        }
    }

    pub fn snapshot(&self, now: f64) -> Vec<Observation> {
        self.observations.iter().filter(|o| traffic::valid(o, now)).cloned().collect()
    }
}

fn fetch(client: &reqwest::blocking::Client, key: &str, p: LatLon, limits: &Mutex<Limits>, failure: &Mutex<String>) -> Option<Observation> {
    let now = now_ms();
    {
        let mut l = limits.lock().unwrap();
        if now < l.blocked_until {
            return None;
        }
        if now - l.window_start >= WINDOW_MS {
            l.window_start = now;
            l.count = 0;
        }
        if l.count >= WINDOW_MAX {
            return None;
        }
        l.count += 1;
    }
    let url = "https://api.tomtom.com/traffic/services/4/flowSegmentData/absolute/18/json";
    let resp = client
        .get(url)
        .query(&[("unit", "kmph"), ("thickness", "1"), ("point", &format!("{},{}", p[0], p[1])), ("key", key)])
        .header("Accept", "application/json")
        .send()
        .map_err(|_| *failure.lock().unwrap() = "réseau".to_string())
        .ok()?;
    let code = resp.status().as_u16();
    if code != 200 {
        *failure.lock().unwrap() = format!("HTTP_{code}");
        if matches!(code, 401 | 403 | 429) {
            limits.lock().unwrap().blocked_until = now + if code == 429 { 60_000.0 } else { 300_000.0 };
        }
        return None;
    }
    let bytes = resp.bytes().ok().filter(|b| b.len() <= 196_608)?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    parse_flow(&v["flowSegmentData"], now)
}

/// `flowSegmentData` → observation ; `None` si une valeur sort des bornes plausibles.
pub fn parse_flow(d: &Value, observed_at: f64) -> Option<Observation> {
    let speed = d["currentSpeed"].as_f64()?;
    let free = d["freeFlowSpeed"].as_f64()?;
    let confidence = d["confidence"].as_f64()?;
    let plausible = (0.0..=250.0).contains(&speed) && free > 0.0 && free <= 250.0 && (0.0..=1.0).contains(&confidence);
    if !plausible {
        return None;
    }
    let coords = d["coordinates"]["coordinate"].as_array()?;
    if !(2..=2500).contains(&coords.len()) {
        return None;
    }
    let mut line = Vec::with_capacity(coords.len());
    for c in coords {
        let (la, lo) = (c["latitude"].as_f64()?, c["longitude"].as_f64()?);
        if la.abs() > 85.0 || lo.abs() > 180.0 {
            return None;
        }
        line.push([la, lo]);
    }
    Some(Observation {
        line,
        observed_at,
        confidence,
        current_speed: Some(speed),
        free_flow_speed: Some(free),
        speed_ratio: None,
        road_closure: d["roadClosure"].as_bool().unwrap_or(false),
    })
}

impl TomTom {
    /// Première étape d'une actualisation : `None` si rien à faire (désactivé ou aucun point).
    fn begin_refresh(&mut self, routes: &[&Route], progress: usize, max: usize) -> Option<RefreshJob> {
        if !self.enabled {
            self.observations.clear();
            self.status = "disabled";
            return None;
        }
        let points = traffic::sample(routes, progress as f64, max.min(MAX_POINTS));
        if points.is_empty() {
            return None;
        }
        let now = now_ms();
        let mut fresh: Vec<Observation> = Vec::new();
        let mut todo: Vec<(String, LatLon)> = Vec::new();
        for p in &points {
            let id = format!("{}:{}", (p[0] * 1000.0).round(), (p[1] * 1000.0).round());
            match self.cache.get(&id) {
                Some((t, o)) if now - t < TTL_MS => fresh.push(o.clone()),
                _ => todo.push((id, *p)),
            }
        }
        Some(RefreshJob {
            now,
            points: points.len(),
            fresh,
            todo,
            key: self.key.clone(),
            limits: self.limits.clone(),
            failure: self.failure.clone(),
        })
    }

    /// Dernière étape : fusionne les mesures obtenues avec celles encore valides.
    fn finish_refresh(&mut self, job: RefreshJob, found: Vec<(String, Option<Observation>)>) {
        let RefreshJob { now, points, mut fresh, .. } = job;
        for (id, o) in found {
            if let Some(o) = o {
                self.cache.insert(id, (now, o.clone()));
                fresh.push(o);
            }
        }
        // Les observations encore valides sont conservées, dédoublonnées par (extrémités, longueur).
        let mut unique: HashMap<String, Observation> = HashMap::new();
        for o in self.snapshot(now).into_iter().chain(fresh.into_iter().filter(|o| traffic::valid(o, now))) {
            let k = format!("{:?}|{:?}|{}", o.line[0], o.line[o.line.len() - 1], o.line.len());
            if unique.get(&k).is_none_or(|old| o.observed_at >= old.observed_at) {
                unique.insert(k, o);
            }
        }
        let mut all: Vec<Observation> = unique.into_values().collect();
        all.sort_by(|a, b| a.observed_at.total_cmp(&b.observed_at));
        let skip = all.len().saturating_sub(KEEP);
        self.observations = all.split_off(skip);
        self.status = match (self.observations.len(), points) {
            (0, _) => "unavailable",
            (n, m) if n >= m => "live",
            _ => "partial",
        };
    }
}

impl Traffic for TomTom {
    /// Interroge les points d'échantillonnage des trajets (`progress` = départ en m, `max` = nombre de points).
    fn refresh(&mut self, routes: &[&Route], progress: usize, max: usize) -> Result<(), String> {
        let Some(job) = self.begin_refresh(routes, progress, max) else { return Ok(()) };
        let found = job.fetch()?;
        self.finish_refresh(job, found);
        Ok(())
    }

    fn apply(&mut self, route: &mut Route, p: &Profile, at: Option<f64>) {
        let now = at.unwrap_or_else(now_ms);
        let obs = if self.enabled { self.snapshot(now_ms()) } else { Vec::new() };
        traffic::apply(route, &obs, p, now);
    }

    fn avoid(&self, route: &Route) -> Vec<String> {
        traffic::avoid(route)
    }

    fn status(&self) -> Value {
        json!({ "status": self.status, "observations": self.observations.len(), "reason": *self.failure.lock().unwrap() })
    }

    fn enabled(&self) -> bool {
        self.enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_flow_segment() {
        let v = json!({
            "currentSpeed": 22, "freeFlowSpeed": 70, "confidence": 0.93, "roadClosure": false,
            "coordinates": { "coordinate": [ {"latitude": 43.3, "longitude": -0.37}, {"latitude": 43.301, "longitude": -0.369} ] }
        });
        let o = parse_flow(&v, 1.0e12).unwrap();
        assert_eq!(o.line, vec![[43.3, -0.37], [43.301, -0.369]]);
        assert_eq!(o.current_speed, Some(22.0));
        assert!(traffic::valid(&o, 1.0e12 + 1000.0));
        assert_eq!(o.jam(), Some(true));
    }

    #[test]
    fn rejects_implausible_values() {
        let mut v = json!({
            "currentSpeed": 400, "freeFlowSpeed": 70, "confidence": 0.9,
            "coordinates": { "coordinate": [ {"latitude": 43.3, "longitude": -0.37}, {"latitude": 43.301, "longitude": -0.369} ] }
        });
        assert!(parse_flow(&v, 0.0).is_none());
        v["currentSpeed"] = json!(30);
        v["coordinates"]["coordinate"][0]["latitude"] = json!(95);
        assert!(parse_flow(&v, 0.0).is_none());
    }

    #[test]
    fn disabled_without_key() {
        let mut t = TomTom::default();
        t.configure("  ", true);
        assert!(!Traffic::enabled(&t));
        t.configure("abc", true);
        assert!(Traffic::enabled(&t));
    }
}
