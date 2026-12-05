//! Enregistreur de trace GPS (port de `recorder.js`) : points au plus une fois par seconde, export GPX,
//! point de reprise régulier pour ne pas perdre un trajet si l'application s'arrête.

use hc_core::nav::Fix;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

struct Point {
    lat: f64,
    lon: f64,
    time_ms: f64,
}

pub struct Recorder {
    points: Vec<Point>,
    dir: PathBuf,
    last_checkpoint: usize,
}

impl Recorder {
    /// `dir` : dossier des traces (`<données>/traces`).
    pub fn new(dir: PathBuf) -> Self {
        Self { points: Vec::new(), dir, last_checkpoint: 0 }
    }

    /// Ajoute un point valide, au plus un par seconde ; vrai s'il a été retenu.
    pub fn append(&mut self, fix: &Fix) -> bool {
        if !(fix.lat.is_finite() && fix.lon.is_finite() && fix.time_ms.is_finite()) || fix.lat.abs() > 90.0 || fix.lon.abs() > 180.0 {
            return false;
        }
        if self.points.last().is_some_and(|l| fix.time_ms - l.time_ms < 1000.0) {
            return false;
        }
        self.points.push(Point { lat: fix.lat, lon: fix.lon, time_ms: fix.time_ms });
        if self.points.len() - self.last_checkpoint >= 30 {
            self.last_checkpoint = self.points.len();
            let _ = self.write(&self.dir.join("en-cours.gpx"));
        }
        true
    }

    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.points.len()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// GPX 1.1 ; une coupure de plus de 30 s ouvre un nouveau segment.
    pub fn gpx(&self) -> String {
        let mut out = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><gpx version=\"1.1\" creator=\"Hypercruise\" xmlns=\"http://www.topografix.com/GPX/1/1\">\
             <metadata><desc>Trace GPS personnelle, carburant non mesure par le GPS</desc></metadata><trk><name>Hypercruise GPS</name><trkseg>",
        );
        let mut prev: Option<f64> = None;
        for p in &self.points {
            if prev.is_some_and(|t| p.time_ms - t > 30_000.0) {
                out.push_str("</trkseg><trkseg>");
            }
            prev = Some(p.time_ms);
            let time = chrono::DateTime::from_timestamp_millis(p.time_ms as i64)
                .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
                .unwrap_or_default();
            let _ = write!(out, "<trkpt lat=\"{}\" lon=\"{}\"><time>{time}</time></trkpt>", p.lat, p.lon);
        }
        out.push_str("</trkseg></trk></gpx>");
        out
    }

    fn write(&self, path: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        let tmp = path.with_extension("gpx.tmp");
        std::fs::write(&tmp, self.gpx())?;
        std::fs::rename(tmp, path)
    }

    /// Écrit la trace finale (si elle a au moins 2 points) et retire le point de reprise.
    pub fn finish(&mut self) -> Option<PathBuf> {
        let _ = std::fs::remove_file(self.dir.join("en-cours.gpx"));
        if self.points.len() < 2 {
            return None;
        }
        let path = self.dir.join(format!("trace-{}.gpx", chrono::Local::now().format("%Y%m%d-%H%M%S")));
        self.write(&path).ok()?;
        self.points.clear();
        self.last_checkpoint = 0;
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(t: f64) -> Fix {
        Fix { lat: 43.3, lon: -0.37, accuracy: 5.0, speed: 50.0, bearing: None, time_ms: t }
    }

    #[test]
    fn one_point_per_second_and_segments() {
        let mut r = Recorder::new(std::env::temp_dir().join(format!("hc-rec-{}", std::process::id())));
        assert!(r.append(&fix(0.0)));
        assert!(!r.append(&fix(500.0)));
        assert!(r.append(&fix(1000.0)));
        assert!(r.append(&fix(40_000.0)));
        assert!(!r.append(&Fix { lat: 91.0, ..fix(90_000.0) }));
        assert_eq!(r.len(), 3);
        assert_eq!(r.gpx().matches("<trkseg>").count(), 2);
        let _ = std::fs::remove_dir_all(&r.dir);
    }
}
