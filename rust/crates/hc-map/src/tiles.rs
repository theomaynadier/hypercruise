//! Téléchargement, cache disque et décodage des tuiles vectorielles OpenFreeMap, sur des fils de travail.

use crate::{mvt, style};
use std::collections::{HashMap, VecDeque};
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub type TileId = (u8, u32, u32);

enum Slot {
    Loading,
    Ready(Arc<style::TileData>),
    Failed(Instant),
}

struct Shared {
    slots: Mutex<HashMap<TileId, Slot>>,
    queue: Mutex<VecDeque<TileId>>,
    wake: Condvar,
    template: Mutex<Option<String>>,
    /// Incrémenté à chaque tuile prête : invalide le cache de rendu.
    generation: AtomicU64,
}

pub struct TileStore {
    shared: Arc<Shared>,
}

fn cache_dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("hypercruise").join("tiles")
}

fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .user_agent("Hypercruise (carte)")
        .timeout(Duration::from_secs(20))
        .build()
        .expect("client http")
}

fn template(c: &reqwest::blocking::Client, shared: &Shared) -> Option<String> {
    let mut t = shared.template.lock().ok()?;
    if t.is_none() {
        let memo = cache_dir().join("template.txt");
        let fetched = c
            .get("https://tiles.openfreemap.org/planet")
            .send()
            .ok()
            .and_then(|r| r.text().ok())
            .and_then(|s| {
                let i = s.find("\"tiles\":[\"")? + 10;
                let j = s[i..].find('"')? + i;
                Some(s[i..j].to_string())
            });
        match fetched {
            Some(u) => {
                let _ = std::fs::create_dir_all(cache_dir());
                let _ = std::fs::write(&memo, &u);
                *t = Some(u);
            }
            None => *t = std::fs::read_to_string(&memo).ok(),
        }
    }
    t.clone()
}

fn gunzip(b: Vec<u8>) -> Vec<u8> {
    if b.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        if flate2::read::GzDecoder::new(&b[..]).read_to_end(&mut out).is_ok() {
            return out;
        }
    }
    b
}

fn load(c: &reqwest::blocking::Client, shared: &Shared, id: TileId) -> Option<style::TileData> {
    let path = cache_dir().join(format!("{}/{}/{}.pbf", id.0, id.1, id.2));
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(_) => {
            let url = template(c, shared)?.replace("{z}", &id.0.to_string()).replace("{x}", &id.1.to_string()).replace("{y}", &id.2.to_string());
            let r = c.get(url).send().ok()?;
            if !r.status().is_success() {
                return None;
            }
            let b = gunzip(r.bytes().ok()?.to_vec());
            if let Some(d) = path.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(&path, &b);
            b
        }
    };
    Some(style::build(&mvt::decode(&gunzip(bytes)), id.0))
}

impl TileStore {
    pub fn new(ctx: egui::Context) -> Self {
        let shared = Arc::new(Shared {
            slots: Mutex::new(HashMap::new()),
            queue: Mutex::new(VecDeque::new()),
            wake: Condvar::new(),
            template: Mutex::new(None),
            generation: AtomicU64::new(0),
        });
        for _ in 0..4 {
            let (s, ctx) = (shared.clone(), ctx.clone());
            std::thread::spawn(move || {
                let c = client();
                loop {
                    let id = {
                        let mut q = s.queue.lock().unwrap();
                        loop {
                            if let Some(id) = q.pop_back() {
                                break id;
                            }
                            q = s.wake.wait(q).unwrap();
                        }
                    };
                    let slot = match load(&c, &s, id) {
                        Some(d) => Slot::Ready(Arc::new(d)),
                        None => Slot::Failed(Instant::now()),
                    };
                    s.slots.lock().unwrap().insert(id, slot);
                    s.generation.fetch_add(1, Ordering::Relaxed);
                    ctx.request_repaint();
                }
            });
        }
        Self { shared }
    }

    pub fn generation(&self) -> u64 {
        self.shared.generation.load(Ordering::Relaxed)
    }

    /// Tuile prête, ou `None` (elle est alors mise en file).
    pub fn get(&self, id: TileId) -> Option<Arc<style::TileData>> {
        let mut slots = self.shared.slots.lock().unwrap();
        match slots.get(&id) {
            Some(Slot::Ready(d)) => return Some(d.clone()),
            Some(Slot::Loading) => return None,
            Some(Slot::Failed(t)) if t.elapsed() < Duration::from_secs(30) => return None,
            _ => {}
        }
        slots.insert(id, Slot::Loading);
        drop(slots);
        self.shared.queue.lock().unwrap().push_back(id);
        self.shared.wake.notify_one();
        None
    }

    /// Vide les tuiles inutilisées si le cache mémoire devient grand.
    pub fn trim(&self, keep: &std::collections::HashSet<TileId>) {
        let mut slots = self.shared.slots.lock().unwrap();
        if slots.len() > 400 {
            slots.retain(|k, v| keep.contains(k) || matches!(v, Slot::Loading));
        }
    }
}
