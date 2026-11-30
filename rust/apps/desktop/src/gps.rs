//! Positions du bureau : `gpsd` (récepteur GPS branché) ou rejeu d'une trace GPX (`HC_GPS_GPX`, essais).

use hc_core::build::bearing;
use hc_core::geo::{LatLon, distance};
use hc_core::nav::Fix;
use hc_ui::platform::{GpsState, LocationSource};
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Shared {
    fix: Mutex<Option<Fix>>,
    running: AtomicBool,
    stop: AtomicBool,
    state: AtomicU8,
}

fn now_ms() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

fn set_state(s: &Shared, st: GpsState) {
    s.state.store(st as u8, Ordering::Relaxed);
}

fn get_state(s: &Shared) -> GpsState {
    match s.state.load(Ordering::Relaxed) {
        x if x == GpsState::Unavailable as u8 => GpsState::Unavailable,
        x if x == GpsState::Active as u8 => GpsState::Active,
        _ => GpsState::Searching,
    }
}

const GPSD: &str = "127.0.0.1:2947";

/// `gpsd` répond-il ? (essai court, au démarrage.)
pub fn gpsd_present() -> bool {
    GPSD.parse::<SocketAddr>().is_ok_and(|a| TcpStream::connect_timeout(&a, Duration::from_millis(200)).is_ok())
}

pub struct Gpsd(Arc<Shared>);

impl Gpsd {
    pub fn new() -> Self {
        Self(Arc::new(Shared::default()))
    }
}

/// Point d'un message `TPV` de gpsd (vitesse en m/s, `eph` = erreur horizontale en m).
fn parse_tpv(line: &str) -> Option<Fix> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    if v["class"] != "TPV" || v["mode"].as_i64().unwrap_or(0) < 2 {
        return None;
    }
    Some(Fix {
        lat: v["lat"].as_f64()?,
        lon: v["lon"].as_f64()?,
        accuracy: v["eph"].as_f64().or_else(|| v["epx"].as_f64()).unwrap_or(10.0),
        speed: v["speed"].as_f64().unwrap_or(0.0) * 3.6,
        bearing: v["track"].as_f64(),
        time_ms: now_ms(),
    })
}

impl LocationSource for Gpsd {
    fn start(&self) {
        let s = self.0.clone();
        s.stop.store(false, Ordering::Relaxed);
        if s.running.swap(true, Ordering::SeqCst) {
            return;
        }
        set_state(&s, GpsState::Searching);
        std::thread::spawn(move || {
            while !s.stop.load(Ordering::Relaxed) {
                let Ok(addr) = GPSD.parse::<SocketAddr>() else { break };
                match TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
                    Ok(mut c) => {
                        let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
                        let _ = c.write_all(b"?WATCH={\"enable\":true,\"json\":true};\n");
                        let mut lines = BufReader::new(c).lines();
                        while !s.stop.load(Ordering::Relaxed) {
                            match lines.next() {
                                Some(Ok(l)) => {
                                    if let Some(f) = parse_tpv(&l) {
                                        *s.fix.lock().unwrap() = Some(f);
                                        set_state(&s, GpsState::Active);
                                    }
                                }
                                Some(Err(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                                _ => break,
                            }
                        }
                    }
                    Err(_) => set_state(&s, GpsState::Unavailable),
                }
                std::thread::sleep(Duration::from_secs(2));
            }
            s.running.store(false, Ordering::SeqCst);
        });
    }

    fn stop(&self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }

    fn take_fix(&self) -> Option<Fix> {
        self.0.fix.lock().unwrap().take()
    }

    fn state(&self) -> GpsState {
        get_state(&self.0)
    }

    fn message(&self) -> String {
        "gpsd injoignable : branche un récepteur GPS et lance gpsd.".into()
    }
}

/// Rejoue une trace (points `<trkpt|rtept|wpt lat lon>`) à une vitesse constante, un point par seconde.
pub struct Replay {
    shared: Arc<Shared>,
    points: Vec<LatLon>,
    kmh: f64,
}

impl Replay {
    pub fn from_gpx(path: &str, kmh: f64) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut points = Vec::new();
        for chunk in text.split('<').skip(1) {
            if !(chunk.starts_with("trkpt") || chunk.starts_with("rtept") || chunk.starts_with("wpt")) {
                continue;
            }
            let attr = |name: &str| -> Option<f64> {
                let i = chunk.find(&format!("{name}=\""))? + name.len() + 2;
                chunk[i..].split('"').next()?.parse().ok()
            };
            if let (Some(lat), Some(lon)) = (attr("lat"), attr("lon")) {
                points.push([lat, lon]);
            }
        }
        (points.len() >= 2).then(|| Self { shared: Arc::new(Shared::default()), points, kmh })
    }
}

impl LocationSource for Replay {
    fn start(&self) {
        let s = self.shared.clone();
        s.stop.store(false, Ordering::Relaxed);
        if s.running.swap(true, Ordering::SeqCst) {
            return;
        }
        set_state(&s, GpsState::Active);
        let (pts, ms) = (self.points.clone(), self.kmh / 3.6);
        std::thread::spawn(move || {
            let (mut i, mut along) = (0usize, 0.0f64);
            while !s.stop.load(Ordering::Relaxed) && i + 1 < pts.len() {
                let seg = distance(pts[i], pts[i + 1]);
                if along >= seg {
                    along -= seg;
                    i += 1;
                    continue;
                }
                let t = if seg > 0.0 { along / seg } else { 0.0 };
                let p = [pts[i][0] + (pts[i + 1][0] - pts[i][0]) * t, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * t];
                *s.fix.lock().unwrap() = Some(Fix {
                    lat: p[0],
                    lon: p[1],
                    accuracy: 5.0,
                    speed: ms * 3.6,
                    bearing: Some(bearing(pts[i], pts[i + 1])),
                    time_ms: now_ms(),
                });
                std::thread::sleep(Duration::from_secs(1));
                along += ms;
            }
            s.running.store(false, Ordering::SeqCst);
        });
    }

    fn stop(&self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }

    fn take_fix(&self) -> Option<Fix> {
        self.shared.fix.lock().unwrap().take()
    }

    fn state(&self) -> GpsState {
        get_state(&self.shared)
    }
}
