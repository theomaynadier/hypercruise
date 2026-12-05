//! Cartes de routage RD5 : téléchargement depuis l'adresse fixe de BRouter, import d'un ZIP, vérification
//! et remplacement avec retour arrière (port de `MapStore.java`).
//!
//! Vérification : taille bornée, version de `lookups.dat` (11) et CRC de l'index de tête (`PhysicalFile::open`).
//! Écart avec le Java : pas de décodage de tous les micro-caches (`checkFileIntegrity`), trop long ici ;
//! un reçu `.verified` (taille, date, SHA-256) est écrit à l'installation.

use hc_brouter::mapaccess::rd5::PhysicalFile;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const BASE: &str = "https://brouter.de/brouter/segments4/";
pub const FILES: [&str; 10] = [
    "W10_N45.rd5",
    "W5_N40.rd5",
    "W5_N45.rd5",
    "W5_N50.rd5",
    "E0_N40.rd5",
    "E0_N45.rd5",
    "E0_N50.rd5",
    "E5_N40.rd5",
    "E5_N45.rd5",
    "E5_N50.rd5",
];
pub const ESTIMATED_BYTES: u64 = 1_126_500_919;
const MAX_FILE: u64 = 450_000_000;
const MAX_ZIP_TOTAL: u64 = 2_000_000_000;
/// Version de `lookups.dat` attendue dans l'en-tête des RD5.
const LOOKUP_VERSION: i16 = 11;

pub type Progress<'a> = &'a mut dyn FnMut(String);

/// Nom de la tuile 5°×5° qui contient le point (`MapStore.tile`).
pub fn tile(lon: f64, lat: f64) -> String {
    let x = (lon / 5.0).floor() as i32 * 5;
    let y = (lat / 5.0).floor() as i32 * 5;
    format!("{}_{}.rd5", if x < 0 { format!("W{}", -x) } else { format!("E{x}") }, if y < 0 { format!("S{}", -y) } else { format!("N{y}") })
}

fn allowed(name: &str) -> bool {
    FILES.contains(&name)
}

/// Contrôle de format : taille plausible, version des tables et CRC de l'index de tête.
fn validate(path: &Path) -> Result<(), String> {
    let len = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if !(200..=MAX_FILE).contains(&len) {
        return Err("Carte incompatible avec cette version du moteur".into());
    }
    PhysicalFile::open(path, Some(LOOKUP_VERSION)).map(|_| ()).map_err(|_| "Carte incompatible avec cette version du moteur".to_string())
}

fn sha256(path: &Path) -> std::io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn mtime_ms(path: &Path) -> u128 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis())
}

fn receipt_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.verified"))
}

fn write_receipt(dir: &Path, name: &str) -> Result<(), String> {
    let f = dir.join(name);
    let len = fs::metadata(&f).map_err(|e| e.to_string())?.len();
    let text = format!("{len}\n{}\n{}\n", mtime_ms(&f), sha256(&f).map_err(|e| e.to_string())?);
    let tmp = dir.join(format!("{name}.verified.part"));
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, receipt_path(dir, name)).map_err(|e| e.to_string())
}

/// Vrai si la tuile est installée et lisible : en-tête valide ; avec un reçu, taille et date doivent concorder
/// (une carte posée à la main, sans reçu, reste acceptée).
pub fn present(dir: &Path, name: &str) -> bool {
    if !allowed(name) {
        return false;
    }
    let f = dir.join(name);
    let Ok(meta) = fs::metadata(&f) else { return false };
    if meta.len() < 200 {
        return false;
    }
    if let Ok(text) = fs::read_to_string(receipt_path(dir, name)) {
        let lines: Vec<&str> = text.lines().collect();
        if lines.len() != 3 || lines[0].parse::<u64>().ok() != Some(meta.len()) || lines[1].parse::<u128>().ok() != Some(mtime_ms(&f)) {
            return false;
        }
    }
    PhysicalFile::lookup_version(&f).is_ok_and(|v| v == LOOKUP_VERSION)
}

pub fn count(dir: &Path) -> usize {
    FILES.iter().filter(|n| present(dir, n)).count()
}

/// `count` mémorisé 2 s : l'écran Réglages le demande à chaque image, et chaque appel lit les 10 fichiers.
pub fn count_cached(dir: &Path) -> usize {
    use std::sync::Mutex;
    use std::time::Instant;
    static LAST: Mutex<Option<(std::path::PathBuf, usize, Instant)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((d, n, at)) = &*last
        && d == dir
        && at.elapsed() < Duration::from_secs(2)
    {
        return *n;
    }
    let n = count(dir);
    *last = Some((dir.to_path_buf(), n, Instant::now()));
    n
}

/// Relève les `.backup` laissés par une installation interrompue.
pub fn recover(dir: &Path) {
    for n in FILES {
        let old = dir.join(format!("{n}.backup"));
        if !old.is_file() {
            continue;
        }
        if present(dir, n) {
            let _ = fs::remove_file(&old);
        } else if fs::rename(&old, dir.join(n)).is_ok() {
            let _ = write_receipt(dir, n);
        }
    }
}

/// Remplace les cartes par les fichiers vérifiés ; en cas d'échec, remet les anciennes.
fn promote(dir: &Path, staged: &BTreeMap<String, PathBuf>) -> Result<(), String> {
    let mut backed: Vec<&String> = Vec::new();
    let mut moved: Vec<&String> = Vec::new();
    let result = (|| -> Result<(), String> {
        for (name, tmp) in staged {
            let target = dir.join(name);
            if target.exists() {
                fs::rename(&target, dir.join(format!("{name}.backup"))).map_err(|e| e.to_string())?;
                backed.push(name);
            }
            fs::rename(tmp, &target).map_err(|e| e.to_string())?;
            moved.push(name);
            write_receipt(dir, name)?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        for n in &moved {
            let _ = fs::remove_file(dir.join(n));
            let _ = fs::remove_file(receipt_path(dir, n));
        }
        for n in &backed {
            if fs::rename(dir.join(format!("{n}.backup")), dir.join(n)).is_ok() {
                let _ = write_receipt(dir, n);
            }
        }
        return Err(e);
    }
    for n in backed {
        let _ = fs::remove_file(dir.join(format!("{n}.backup")));
    }
    Ok(())
}

fn prepare(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|_| "Espace de stockage indisponible".to_string())?;
    recover(dir);
    Ok(())
}

/// Tuiles dont le calcul d'un trajet a besoin : celles du rectangle englobant départ et arrivée, élargi de 0,3°.
/// (Hors des 10 tuiles couvertes, il n'y en a pas : le trajet sort de la zone gérée.)
pub fn needed(from: (f64, f64), to: (f64, f64)) -> Vec<&'static str> {
    let (lat0, lat1) = (from.0.min(to.0) - 0.3, from.0.max(to.0) + 0.3);
    let (lon0, lon1) = (from.1.min(to.1) - 0.3, from.1.max(to.1) + 0.3);
    let mut out = Vec::new();
    let mut lat = (lat0 / 5.0).floor() * 5.0;
    while lat <= lat1 {
        let mut lon = (lon0 / 5.0).floor() * 5.0;
        while lon <= lon1 {
            let name = tile(lon + 0.1, lat + 0.1);
            if let Some(f) = FILES.iter().find(|f| **f == name)
                && !out.contains(f)
            {
                out.push(*f);
            }
            lon += 5.0;
        }
        lat += 5.0;
    }
    out
}

/// Parmi `names`, celles qui ne sont pas installées.
pub fn missing(dir: &Path, names: &[&'static str]) -> Vec<&'static str> {
    names.iter().copied().filter(|n| !present(dir, n)).collect()
}

/// Octets restants à télécharger (estimation moyenne par tuile, moins ce qu'un transfert interrompu a déjà posé).
pub fn estimate_bytes(dir: &Path, names: &[&'static str]) -> u64 {
    let each = ESTIMATED_BYTES / FILES.len() as u64;
    names.iter().map(|n| each.saturating_sub(fs::metadata(dir.join(format!("{n}.part"))).map_or(0, |m| m.len()))).sum()
}

/// Télécharge les cartes `names` qui manquent (adresse fixe, transfert borné et repris là où il s'est arrêté,
/// vérification avant remplacement).
pub fn install(dir: &Path, names: &[&'static str], progress: Progress, cancel: &AtomicBool) -> Result<(), String> {
    prepare(dir)?;
    let client = hc_map::net::client_builder()
        .user_agent("Hypercruise (cartes)")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(45 * 60))
        .build()
        .map_err(|e| e.to_string())?;
    let todo = missing(dir, names);
    let total = todo.len();
    for (i, name) in todo.into_iter().enumerate() {
        let tmp = dir.join(format!("{name}.part"));
        let res = (|| -> Result<(), String> {
            let have = fs::metadata(&tmp).map_or(0, |m| m.len());
            let mut req = client.get(format!("{BASE}{name}")).header("Accept-Encoding", "identity");
            if have > 0 {
                req = req.header("Range", format!("bytes={have}-"));
            }
            let mut resp = req.send().map_err(|_| "Serveur de cartes injoignable ; réessaie plus tard".to_string())?;
            let status = resp.status();
            let (mut out, mut count, expected) = if status.as_u16() == 206 {
                // Reprise : « Content-Range: bytes début-fin/total ».
                let range = resp.headers().get("content-range").and_then(|v| v.to_str().ok()).unwrap_or("");
                let start = range.strip_prefix("bytes ").and_then(|v| v.split('-').next()).and_then(|v| v.parse::<u64>().ok());
                if start != Some(have) {
                    // Le serveur ne reprend pas là où le `.part` s'arrête : le recoller corromprait la carte.
                    let _ = fs::remove_file(&tmp);
                    return Err("Reprise impossible ; relance le téléchargement".into());
                }
                let total_len = range.rsplit('/').next().and_then(|v| v.parse::<u64>().ok());
                let f = fs::OpenOptions::new().append(true).open(&tmp).map_err(|e| e.to_string())?;
                (f, have, total_len)
            } else if status.is_success() {
                (File::create(&tmp).map_err(|e| e.to_string())?, 0, resp.content_length())
            } else {
                if status.as_u16() == 416 {
                    let _ = fs::remove_file(&tmp); // reste incohérent : on repart de zéro au prochain essai
                }
                return Err("Serveur de cartes indisponible ; réessaie plus tard".into());
            };
            if expected.is_some_and(|e| !(200..=MAX_FILE).contains(&e)) {
                return Err("Réponse de cartes invalide".into());
            }
            let mut last = count;
            let mut buf = vec![0u8; 65536];
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Téléchargement interrompu".into());
                }
                let k = resp
                    .read(&mut buf)
                    .map_err(|_| "Connexion perdue : relance, le téléchargement reprendra où il s'est arrêté".to_string())?;
                if k == 0 {
                    break;
                }
                count += k as u64;
                if count > MAX_FILE {
                    let _ = fs::remove_file(&tmp);
                    return Err("Carte trop volumineuse".into());
                }
                out.write_all(&buf[..k]).map_err(|e| format!("Écriture impossible (disque plein ?) : {e}"))?;
                if count - last > 1_048_576 {
                    let of = expected.map_or(String::new(), |e| format!(" / {} Mo", e / 1_000_000));
                    progress(format!("Carte {}/{total} · {} Mo{of}", i + 1, count / 1_000_000));
                    last = count;
                }
            }
            out.sync_all().map_err(|e| e.to_string())?;
            drop(out);
            if expected.is_some_and(|e| e != count) {
                return Err("Connexion perdue : relance, le téléchargement reprendra où il s'est arrêté".into());
            }
            progress(format!("Vérification de la carte {}/{total}…", i + 1));
            let ok = validate(&tmp).and_then(|()| promote(dir, &BTreeMap::from([(name.to_string(), tmp.clone())])));
            let _ = fs::remove_file(&tmp);
            ok
        })();
        res?;
    }
    Ok(())
}

/// Importe un ZIP de cartes RD5 (au plus 48 entrées, chemins sûrs, métadonnées ignorées).
pub fn import_zip(dir: &Path, zip_path: &Path, progress: Progress, cancel: &AtomicBool) -> Result<(), String> {
    prepare(dir)?;
    let mut archive = zip::ZipArchive::new(File::open(zip_path).map_err(|e| e.to_string())?)
        .map_err(|_| "Archive invalide : sélectionne le ZIP de cartes RD5".to_string())?;
    if archive.len() > 48 {
        return Err("Trop de fichiers dans cette archive".into());
    }
    let mut staged: BTreeMap<String, PathBuf> = BTreeMap::new();
    let res = (|| -> Result<(), String> {
        let mut total = 0u64;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            let path = entry.name().to_string();
            if path.starts_with('/') || path.contains("..") || path.contains('\\') {
                return Err("Chemin d'archive invalide".into());
            }
            if entry.is_dir() {
                continue;
            }
            let name = path.rsplit('/').next().unwrap_or("").to_string();
            if !allowed(&name) {
                if name != "map-pins.json" && name != "README.txt" {
                    return Err("Archive invalide : sélectionne le ZIP de cartes RD5, pas un ZIP contenant des ZIP".into());
                }
                continue;
            }
            if staged.contains_key(&name) {
                return Err("Carte présente deux fois".into());
            }
            let tmp = dir.join(format!("{name}.import"));
            staged.insert(name.clone(), tmp.clone());
            let mut out = File::create(&tmp).map_err(|e| e.to_string())?;
            let (mut bytes, mut last) = (0u64, 0u64);
            let mut buf = vec![0u8; 65536];
            loop {
                if cancel.load(Ordering::Relaxed) {
                    return Err("Import interrompu".into());
                }
                let k = entry.read(&mut buf).map_err(|e| e.to_string())?;
                if k == 0 {
                    break;
                }
                bytes += k as u64;
                total += k as u64;
                if bytes > MAX_FILE || total > MAX_ZIP_TOTAL {
                    return Err("Archive trop volumineuse".into());
                }
                out.write_all(&buf[..k]).map_err(|e| format!("Écriture impossible (disque plein ?) : {e}"))?;
                if bytes - last > 1_048_576 {
                    progress(format!("Import : {} Mo", total / 1_000_000));
                    last = bytes;
                }
            }
            out.sync_all().map_err(|e| e.to_string())?;
            drop(out);
            progress(format!("Vérification de {name}…"));
            validate(&tmp)?;
        }
        if staged.is_empty() {
            return Err("Aucune carte RD5 dans cette archive".into());
        }
        promote(dir, &staged)
    })();
    for f in staged.values() {
        let _ = fs::remove_file(f);
    }
    res
}

/// Opération en cours (téléchargement ou import) exécutée dans un fil.
pub struct Job {
    pub label: &'static str,
    pub progress: std::sync::Arc<std::sync::Mutex<String>>,
    pub cancel: std::sync::Arc<AtomicBool>,
    pub result: std::sync::Arc<std::sync::Mutex<Option<Result<(), String>>>>,
}

impl Job {
    /// `zip` = `Some(chemin)` pour importer, `None` pour télécharger.
    pub fn spawn(dir: PathBuf, zip: Option<PathBuf>, names: Vec<&'static str>, ctx: egui::Context) -> Self {
        let job = Self {
            label: if zip.is_some() { "Import des cartes" } else { "Téléchargement des cartes" },
            progress: Default::default(),
            cancel: Default::default(),
            result: Default::default(),
        };
        let (progress, cancel, result) = (job.progress.clone(), job.cancel.clone(), job.result.clone());
        std::thread::spawn(move || {
            let mut report = |s: String| {
                *progress.lock().unwrap() = s;
                ctx.request_repaint();
            };
            let r = match &zip {
                Some(z) => import_zip(&dir, z, &mut report, &cancel),
                None => install(&dir, &names, &mut report, &cancel),
            };
            *result.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
        job
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needed_tiles() {
        // Pau → Toulouse : les deux tuiles de la bande 40-45° N, de part et d'autre de 0°.
        let mut n = needed((43.30, -0.37), (43.60, 1.44));
        n.sort();
        assert_eq!(n, vec!["E0_N40.rd5", "W5_N40.rd5"]);
        assert!(needed((0.0, 0.0), (1.0, 1.0)).is_empty());
    }

    #[test]
    fn tile_names() {
        assert_eq!(tile(-0.37, 43.3), "W5_N40.rd5");
        assert_eq!(tile(1.44, 43.6), "E0_N40.rd5");
        assert_eq!(tile(6.0, 45.0), "E5_N45.rd5");
        assert_eq!(tile(-7.0, -3.0), "W10_S5.rd5");
    }

    /// `HC_TEST_RD5=/chemin/W5_N40.rd5 cargo test -p hc-ui --lib maps -- --ignored` : import d'une vraie carte.
    #[test]
    #[ignore]
    fn imports_a_real_tile() {
        let src = PathBuf::from(std::env::var("HC_TEST_RD5").expect("HC_TEST_RD5"));
        let name = src.file_name().unwrap().to_string_lossy().into_owned();
        let dir = std::env::temp_dir().join(format!("hc-maps-real-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("maps.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            z.start_file(
                format!("maps/{name}"),
                zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
            )
            .unwrap();
            std::io::copy(&mut File::open(&src).unwrap(), &mut z).unwrap();
            z.finish().unwrap();
        }
        let target = dir.join("segments");
        import_zip(&target, &zip_path, &mut |_| {}, &AtomicBool::new(false)).unwrap();
        assert!(present(&target, &name));
        assert_eq!(count(&target), 1);
        assert!(receipt_path(&target, &name).is_file());
        // une corruption de l'en-tête est refusée et l'ancienne carte reste en place
        let mut bad = fs::read(&src).unwrap()[..1000].to_vec();
        bad[0] ^= 0xff;
        let bad_zip = dir.join("bad.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&bad_zip).unwrap());
            z.start_file(&name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(&bad).unwrap();
            z.finish().unwrap();
        }
        assert!(import_zip(&target, &bad_zip, &mut |_| {}, &AtomicBool::new(false)).is_err());
        assert!(present(&target, &name));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore]
    fn counts_the_repo_tiles() {
        let dir = PathBuf::from(std::env::var("HC_TEST_DIR").expect("HC_TEST_DIR"));
        println!("cartes reconnues : {}", count(&dir));
    }

    #[test]
    fn rejects_foreign_zip_entries() {
        let dir = std::env::temp_dir().join(format!("hc-maps-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("bad.zip");
        {
            let mut z = zip::ZipWriter::new(File::create(&zip_path).unwrap());
            z.start_file("evil.zip", zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(b"x").unwrap();
            z.finish().unwrap();
        }
        let err = import_zip(&dir, &zip_path, &mut |_| {}, &AtomicBool::new(false)).unwrap_err();
        assert!(err.contains("ZIP de cartes RD5"), "{err}");
        let _ = fs::remove_dir_all(&dir);
    }
}
