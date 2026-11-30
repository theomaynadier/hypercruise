//! Annonces vocales (`guidance-voice.js`) : choix du clip à jouer selon la prochaine manœuvre, la
//! distance et la vitesse. Les clips sont préenregistrés (`app/assets/voice/fr/<id>.ogg`).

use std::collections::HashSet;

const DISTANCES: [i64; 5] = [100, 200, 300, 500, 800];

/// Action vocale d'un type de manœuvre BRouter converti (`types` du JS), ou `round_N` pour un rond-point.
pub fn action(kind: i32, exit: Option<i64>, instruction: &str) -> Option<String> {
    if kind == 26 {
        let n = exit.or_else(|| {
            // « … sortie 3 » : repli du JS sur le texte.
            let lower = instruction.to_lowercase();
            let rest = lower.split("sortie").nth(1)?;
            rest.trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
        });
        if let Some(n) = n.filter(|n| (1..=8).contains(n)) {
            return Some(format!("round_{n}"));
        }
    }
    Some(
        match kind {
            8 | 22 => "continue",
            9 => "slight_right",
            10 => "right",
            11 => "sharp_right",
            12 | 13 => "uturn",
            14 => "slight_left",
            15 => "left",
            16 => "sharp_left",
            17 => "ramp",
            18 => "ramp_right",
            19 => "ramp_left",
            20 => "exit_right",
            21 => "exit_left",
            23 => "keep_right",
            24 => "keep_left",
            25 => "merge",
            26 => "roundabout",
            27 => "round_exit",
            _ => return None,
        }
        .to_string(),
    )
}

/// Annonces déjà faites pour le trajet en cours (`nav.announced`).
#[derive(Default, Debug, Clone)]
pub struct Announced(HashSet<String>);

impl Announced {
    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cue {
    pub id: String,
    pub stage: &'static str,
}

/// `HCGuidanceVoice.cue` : `speed` en km/h, `distance` en mètres jusqu'à la manœuvre `index`.
pub fn cue(
    kind: i32,
    exit: Option<i64>,
    instruction: &str,
    distance: f64,
    speed: f64,
    index: usize,
    announced: &mut Announced,
) -> Option<Cue> {
    if !distance.is_finite() || distance < 0.0 {
        return None;
    }
    let a = action(kind, exit, instruction)?;
    let v = if speed.is_finite() { speed.max(0.0) } else { 0.0 };
    let fast = v > 75.0;
    let immediate = (v / 3.6 * 2.5).clamp(30.0, 65.0);
    let stage = if distance <= immediate {
        "now"
    } else if distance <= 220.0 {
        if fast { "approach" } else { "soon" }
    } else if distance <= if fast { 800.0 } else { 300.0 } {
        "soon"
    } else {
        return None;
    };
    let key = format!("{index}:{stage}");
    if announced.0.contains(&key) || (stage != "now" && announced.0.contains(&format!("{index}:now"))) {
        return None;
    }
    // Distance annoncée : la plus proche de la liste (à égalité, la plus petite, comme `reduce` du JS).
    let bucket = if stage == "now" {
        "now".to_string()
    } else {
        DISTANCES
            .iter()
            .copied()
            .reduce(|x, y| if (y as f64 - distance).abs() < (x as f64 - distance).abs() { y } else { x })
            .unwrap()
            .to_string()
    };
    announced.0.insert(key);
    if stage == "now" {
        announced.0.insert(format!("{index}:soon"));
        announced.0.insert(format!("{index}:approach"));
    }
    Some(Cue { id: format!("{a}_{bucket}"), stage })
}

/// Clips d'état : `arrive`, `recalculated`, `demo`, `gps_lost`, `gps_found`, `start`, `preview`.
pub const STATUS: [&str; 7] = ["arrive", "recalculated", "demo", "gps_lost", "gps_found", "start", "preview"];

/// `HCGuidanceVoice.valid`.
pub fn valid(id: &str) -> bool {
    if STATUS.contains(&id) {
        return true;
    }
    let Some((name, stage)) = id.rsplit_once('_') else { return false };
    if !["now", "100", "200", "300", "500", "800"].contains(&stage) {
        return false;
    }
    let known = [
        "continue",
        "slight_right",
        "right",
        "sharp_right",
        "uturn",
        "slight_left",
        "left",
        "sharp_left",
        "ramp",
        "ramp_right",
        "ramp_left",
        "exit_right",
        "exit_left",
        "keep_right",
        "keep_left",
        "merge",
        "roundabout",
        "round_exit",
    ];
    known.contains(&name) || (name.len() == 7 && name.starts_with("round_") && matches!(name.as_bytes()[6], b'1'..=b'8'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundabout_exit_and_cue_stages() {
        assert_eq!(action(26, Some(3), "").as_deref(), Some("round_3"));
        assert_eq!(action(26, None, "Prends le rond-point, sortie 2").as_deref(), Some("round_2"));
        assert_eq!(action(26, Some(9), "").as_deref(), Some("roundabout"));
        assert_eq!(action(4, None, ""), None);
        let mut a = Announced::default();
        // 600 m à 50 km/h : trop loin ; 280 m : « soon » à 300 ; 30 m : « now » qui annule le reste.
        assert_eq!(cue(10, None, "", 600.0, 50.0, 3, &mut a), None);
        assert_eq!(cue(10, None, "", 280.0, 50.0, 3, &mut a), Some(Cue { id: "right_300".into(), stage: "soon" }));
        assert_eq!(cue(10, None, "", 270.0, 50.0, 3, &mut a), None, "déjà annoncé");
        assert_eq!(cue(10, None, "", 30.0, 50.0, 3, &mut a), Some(Cue { id: "right_now".into(), stage: "now" }));
        // Vite : annonce dès 800 m, « approach » sous 220 m.
        let mut b = Announced::default();
        assert_eq!(cue(15, None, "", 790.0, 110.0, 1, &mut b).map(|c| c.id), Some("left_800".into()));
        assert_eq!(cue(15, None, "", 210.0, 110.0, 1, &mut b).map(|c| (c.id, c.stage)), Some(("left_200".into(), "approach")));
    }

    #[test]
    fn valid_ids() {
        for id in ["arrive", "right_now", "round_8_500", "round_exit_100", "keep_left_300"] {
            assert!(valid(id), "{id}");
        }
        for id in ["round_9_100", "right_400", "banana_now", "../x"] {
            assert!(!valid(id), "{id}");
        }
    }
}
