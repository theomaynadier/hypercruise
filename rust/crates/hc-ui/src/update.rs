//! Mises à jour : dernière version publiée sur GitHub Releases (dépôt public), vérification au lancement puis toutes
//! les 6 h, installation de l'APK sur Android (l'hôte télécharge par `DownloadManager` puis ouvre l'installeur système).
//! Sur bureau, l'appli indique la version et ouvre la page de la release.
//!
//! Les assets ont des noms fixes (`hypercruise-rs.apk`, `hypercruise-rs-linux-x86_64.tar.gz`, `SHA256SUMS`) :
//! voir `.github/workflows/rust-release.yml`. L'installeur Android refuse un APK signé par une autre clé.

use crate::platform::{InstallEvent, installer};
use std::cmp::Ordering;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub const REPO: &str = "theomaynadier/hypercruise";
pub const ASSET_APK: &str = "hypercruise-rs.apk";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// Intervalle entre deux vérifications automatiques.
const PERIOD: Duration = Duration::from_secs(6 * 3600);

/// Version installée ; `HC_UPDATE_FROM` (ou, sur Android, la propriété `debug.hc.update_from`) simule une version plus
/// ancienne pour essayer tout le parcours sur une vraie release.
pub fn current_version() -> String {
    std::env::var("HC_UPDATE_FROM").ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| CURRENT.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// `0.1.0-alpha.5`
    pub version: String,
    pub tag: String,
    /// Page web de la release.
    pub page: String,
    /// Notes de version (Markdown brut).
    pub notes: String,
    /// (adresse, taille) de l'APK, s'il est joint.
    pub apk: Option<(String, u64)>,
}

/// Adresses acceptées : HTTPS sur github.com uniquement. Le JSON vient du réseau ; une adresse d'un autre hôte
/// (ou `http:`, `file:`, `intent:`) ne doit jamais être téléchargée ni ouverte.
fn trusted(url: &str) -> bool {
    url.strip_prefix("https://github.com/").is_some_and(|rest| !rest.is_empty())
}

/// Version `X.Y.Z[-alpha.N|-beta.N]` → (X, Y, Z, rang de pré-version, N) ; une version finale passe après ses pré-versions.
fn parse(v: &str) -> Option<(u64, u64, u64, u8, u64)> {
    let v = v.trim().trim_start_matches("rs-").trim_start_matches('v');
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let mut it = core.split('.').map(|x| x.parse::<u64>());
    let (a, b, c) = (it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?);
    if it.next().is_some() {
        return None;
    }
    let (rank, n) = match pre {
        None => (3, 0),
        Some(p) => {
            let (kind, n) = p.split_once('.')?;
            (
                match kind {
                    "alpha" => 1,
                    "beta" => 2,
                    _ => return None,
                },
                n.parse().ok()?,
            )
        }
    };
    Some((a, b, c, rank, n))
}

pub fn newer(candidate: &str, current: &str) -> bool {
    matches!((parse(candidate), parse(current)), (Some(a), Some(b)) if a.cmp(&b) == Ordering::Greater)
}

/// Plus haute version `rs-v…` strictement supérieure à `current`, brouillons ignorés ; les pré-versions ne sont
/// proposées qu'aux builds eux-mêmes en pré-version (`/releases/latest` les ignore, d'où la liste complète).
pub fn pick(releases: &serde_json::Value, current: &str) -> Option<Release> {
    let allow_pre = current.contains('-');
    releases
        .as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter(|r| allow_pre || !r["prerelease"].as_bool().unwrap_or(false))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            if !tag.starts_with("rs-v") {
                return None;
            }
            let key = parse(tag)?;
            let version = tag.trim_start_matches("rs-v").to_string();
            let apk = r["assets"].as_array().and_then(|a| {
                a.iter()
                    .find(|x| x["name"].as_str() == Some(ASSET_APK))
                    .and_then(|x| Some((x["browser_download_url"].as_str()?.to_string(), x["size"].as_u64().unwrap_or(0))))
                    .filter(|(url, _)| trusted(url))
            });
            Some((
                key,
                Release {
                    version,
                    tag: tag.to_string(),
                    page: r["html_url"].as_str().filter(|u| trusted(u))?.to_string(),
                    notes: r["body"].as_str().unwrap_or("").to_string(),
                    apk,
                },
            ))
        })
        .filter(|(_, rel)| newer(&rel.version, current))
        .max_by_key(|(k, _)| *k)
        .map(|(_, rel)| rel)
}

/// Interroge GitHub (bloquant : à appeler dans un fil). `Ok(None)` = à jour.
pub fn check(current: &str) -> Result<Option<Release>, String> {
    let client = hc_map::net::client_builder()
        .user_agent(format!("Hypercruise/{CURRENT}"))
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client
        .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=30"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|_| "Pas de connexion à GitHub.".to_string())?;
    match resp.status().as_u16() {
        200 => {}
        403 | 429 => return Err("GitHub limite les requêtes ; réessaie plus tard.".into()),
        c => return Err(format!("GitHub a répondu HTTP {c}.")),
    }
    let v = resp.json::<serde_json::Value>().map_err(|_| "Réponse GitHub illisible.".to_string())?;
    Ok(pick(&v, current))
}

/// Avancement de l'installation.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Install {
    #[default]
    Idle,
    Running(u64, Option<u64>),
    /// L'installeur système est ouvert : la suite se passe hors de l'appli.
    Launched,
    Failed(String),
}

enum Msg {
    Checked(Result<Option<Release>, String>),
    Install(InstallEvent),
}

pub struct Updater {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    /// Version plus récente publiée (si connue).
    pub available: Option<Release>,
    pub checking: bool,
    /// Résultat de la dernière vérification manuelle (« À jour », erreur…).
    pub message: Option<String>,
    manual: bool,
    last: Option<Instant>,
    /// « Plus tard » : bandeau masqué jusqu'au prochain lancement.
    pub hidden: bool,
    pub install: Install,
}

impl Default for Updater {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx, available: None, checking: false, message: None, manual: false, last: None, hidden: false, install: Install::Idle }
    }
}

impl Updater {
    /// Lance une vérification (`manual` : demandée par l'utilisateur, le résultat est affiché).
    pub fn check(&mut self, ctx: &egui::Context, manual: bool) {
        if self.checking {
            return;
        }
        self.checking = true;
        self.manual = manual;
        self.last = Some(Instant::now());
        if manual {
            self.message = None;
        }
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Checked(check(&current_version())));
            ctx.request_repaint();
        });
    }

    /// Vérification automatique : au lancement puis toutes les 6 h.
    pub fn auto(&mut self, ctx: &egui::Context, enabled: bool) {
        if enabled && self.last.is_none_or(|t| t.elapsed() >= PERIOD) {
            self.check(ctx, false);
        }
    }

    pub fn poll(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Checked(r) => {
                    self.checking = false;
                    match r {
                        Ok(Some(rel)) => {
                            self.message = None;
                            self.available = Some(rel);
                        }
                        Ok(None) => {
                            self.available = None;
                            self.message = self.manual.then(|| "Tu as la dernière version.".to_string());
                        }
                        // En automatique, une erreur réseau reste silencieuse.
                        Err(e) => self.message = self.manual.then_some(e),
                    }
                }
                Msg::Install(InstallEvent::Progress(a, b)) => self.install = Install::Running(a, b),
                Msg::Install(InstallEvent::Launched) => self.install = Install::Launched,
                Msg::Install(InstallEvent::Failed(e)) => self.install = Install::Failed(e),
            }
        }
    }

    /// Le bandeau « nouvelle version » doit-il s'afficher ?
    pub fn banner(&self) -> Option<&Release> {
        let r = self.available.as_ref()?;
        (!self.hidden && matches!(self.install, Install::Idle | Install::Failed(_))).then_some(r)
    }

    pub fn running(&self) -> bool {
        matches!(self.install, Install::Running(..))
    }

    /// Android : télécharge et ouvre l'installeur système. Ailleurs (ou sans APK joint) : page de la release.
    pub fn install(&mut self, ctx: &egui::Context) {
        let Some(rel) = self.available.clone() else { return };
        if self.running() {
            return;
        }
        match (installer(), &rel.apk) {
            (Some(inst), Some((url, size))) => {
                self.install = Install::Running(0, (*size > 0).then_some(*size));
                let (tx, ctx) = (self.tx.clone(), ctx.clone());
                inst(
                    url.clone(),
                    Box::new(move |e| {
                        let _ = tx.send(Msg::Install(e));
                        ctx.request_repaint();
                    }),
                );
            }
            (Some(_), None) => self.install = Install::Failed("Cette release ne contient pas d'APK.".into()),
            (None, _) => ctx.open_url(egui::OpenUrl::new_tab(&rel.page)),
        }
    }

    /// Page de la release dans le navigateur (repli manuel).
    pub fn open_page(&self, ctx: &egui::Context) {
        let url = self.available.as_ref().map_or_else(|| format!("https://github.com/{REPO}/releases"), |r| r.page.clone());
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ordering() {
        assert!(newer("0.1.0-alpha.3", "0.1.0-alpha.2"));
        assert!(newer("0.1.0", "0.1.0-beta.9"));
        assert!(newer("0.1.0-beta.1", "0.1.0-alpha.9"));
        assert!(newer("rs-v0.2.0-alpha.1", "0.1.9"));
        assert!(!newer("0.1.0-alpha.2", "0.1.0-alpha.2"));
        assert!(!newer("0.1.0-alpha.1", "0.1.0-alpha.2"));
        assert!(!newer("n'importe quoi", "0.1.0"));
    }

    fn rel(tag: &str, pre: bool, draft: bool) -> serde_json::Value {
        json!({
            "tag_name": tag, "html_url": format!("https://github.com/page-{tag}"), "prerelease": pre, "draft": draft, "body": "notes",
            "assets": [{"name": "SHA256SUMS", "browser_download_url": "s", "size": 1},
                       {"name": ASSET_APK, "browser_download_url": format!("https://github.com/apk-{tag}"), "size": 4242}],
        })
    }

    #[test]
    fn picks_the_highest_newer_non_draft_rs_tag() {
        let v = json!([
            rel("rs-v0.1.0-alpha.4", true, false),
            rel("v0.8.90", false, false),
            rel("rs-v0.1.0-alpha.6", true, false),
            rel("rs-v0.2.0", false, true)
        ]);
        let r = pick(&v, "0.1.0-alpha.4").unwrap();
        assert_eq!((r.version.as_str(), r.page.as_str()), ("0.1.0-alpha.6", "https://github.com/page-rs-v0.1.0-alpha.6"));
        assert_eq!(r.apk, Some(("https://github.com/apk-rs-v0.1.0-alpha.6".to_string(), 4242)));
        assert_eq!(pick(&v, "0.1.0-alpha.6"), None, "déjà à jour");
        assert_eq!(pick(&json!([]), "0.1.0"), None);
    }

    #[test]
    fn rejects_foreign_or_insecure_urls() {
        assert!(trusted("https://github.com/theomaynadier/hypercruise/releases/download/x/a.apk"));
        for bad in
            ["http://github.com/x", "https://evil.example/github.com/x", "https://github.com.evil.io/x", "file:///x", "https://github.com/"]
        {
            assert!(!trusted(bad), "{bad}");
        }
    }

    #[test]
    fn prereleases_only_for_prerelease_builds() {
        let v = json!([rel("rs-v0.2.0-beta.1", true, false)]);
        assert!(pick(&v, "0.1.0-alpha.1").is_some());
        assert!(pick(&v, "0.1.0").is_none());
    }
}
