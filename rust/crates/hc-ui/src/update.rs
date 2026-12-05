//! Recherche de mise à jour : compare la version installée au dernier tag `rs-v…` publié sur GitHub.
//! Aucune installation automatique : l'application indique la nouvelle version et ouvre la page de téléchargement.
//! Un dépôt privé répond 404 sans jeton : le message le dit au lieu de prétendre « à jour ».

use std::cmp::Ordering;
use std::time::Duration;

pub const REPO: &str = "theomaynadier/hypercruise";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    UpToDate,
    Available { version: String, url: String },
    Unreachable(String),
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

/// Plus récente des versions listées par l'API (`tag_name` + `html_url`), brouillons ignorés.
pub fn latest(releases: &serde_json::Value) -> Option<(String, String)> {
    releases
        .as_array()?
        .iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str()?;
            if !tag.starts_with("rs-v") {
                return None;
            }
            Some((parse(tag)?, tag.to_string(), r["html_url"].as_str()?.to_string()))
        })
        .max_by_key(|(p, ..)| *p)
        .map(|(_, tag, url)| (tag.trim_start_matches("rs-v").to_string(), url))
}

/// Interroge GitHub (bloquant : à appeler dans un fil).
pub fn check() -> Outcome {
    let client = match hc_map::net::client_builder().user_agent(format!("Hypercruise/{CURRENT}")).timeout(Duration::from_secs(10)).build() {
        Ok(c) => c,
        Err(e) => return Outcome::Unreachable(e.to_string()),
    };
    let resp = match client
        .get(format!("https://api.github.com/repos/{REPO}/releases?per_page=30"))
        .header("Accept", "application/vnd.github+json")
        .send()
    {
        Ok(r) => r,
        Err(_) => return Outcome::Unreachable("Pas de connexion à GitHub.".into()),
    };
    match resp.status().as_u16() {
        200 => {}
        404 => return Outcome::Unreachable("Le dépôt des versions n'est pas public : impossible de vérifier sans jeton.".into()),
        403 | 429 => return Outcome::Unreachable("GitHub limite les requêtes ; réessaie plus tard.".into()),
        c => return Outcome::Unreachable(format!("GitHub a répondu HTTP {c}.")),
    }
    let Ok(v) = resp.json::<serde_json::Value>() else { return Outcome::Unreachable("Réponse GitHub illisible.".into()) };
    match latest(&v) {
        Some((version, url)) if newer(&version, CURRENT) => Outcome::Available { version, url },
        _ => Outcome::UpToDate,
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

    #[test]
    fn picks_the_latest_non_draft_rs_tag() {
        let v = json!([
            {"tag_name": "rs-v0.1.0-alpha.2", "html_url": "u2"},
            {"tag_name": "v0.8.90", "html_url": "old"},
            {"tag_name": "rs-v0.1.0-alpha.3", "html_url": "u3"},
            {"tag_name": "rs-v0.2.0", "html_url": "draft", "draft": true},
        ]);
        assert_eq!(latest(&v), Some(("0.1.0-alpha.3".to_string(), "u3".to_string())));
        assert_eq!(latest(&json!([])), None);
    }
}
