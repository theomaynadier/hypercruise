//! Progression du petit éclair (« Bible gamification ») : expérience, niveaux, succès, couleurs et répliques
//! d'arrivée. Tout se déduit des trajets terminés : pas de compteur à part qui pourrait mentir.
//!
//! Garde-fous : l'expérience est la même quel que soit le mode et ne dépend ni des kilomètres ni de la vitesse ;
//! un gain inconnu n'est jamais compté ; les démos et les doublons ne sont pas dans la liste fournie.

use crate::geo;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    Eco,
    Compromise,
    Fast,
    Extreme,
    /// Trajet enregistré avant que le mode ne soit noté.
    #[default]
    Unknown,
}

impl Mode {
    pub fn id(self) -> &'static str {
        match self {
            Mode::Eco => "eco",
            Mode::Compromise => "compromise",
            Mode::Fast => "fast",
            Mode::Extreme => "extreme",
            Mode::Unknown => "",
        }
    }
    pub fn from_id(s: &str) -> Self {
        [Mode::Eco, Mode::Compromise, Mode::Fast, Mode::Extreme].into_iter().find(|m| m.id() == s).unwrap_or_default()
    }
}

/// Un trajet terminé, réduit à ce qui compte ici.
#[derive(Clone, Debug, Default)]
pub struct TripFact {
    pub mode: Mode,
    /// Gain estimé face au Rapide (€) ; `None` s'il est inconnu.
    pub saving: Option<f64>,
    pub destination: [f64; 2],
    /// Durées prévue et constatée (s) ; 0 = inconnue.
    pub planned_s: f64,
    pub actual_s: f64,
}

/// Expérience d'un trajet terminé, identique pour tous les modes.
pub const XP_PER_TRIP: u32 = 100;

/// Expérience totale nécessaire pour atteindre un niveau (niveau 10 ≈ 14 trajets, 50 ≈ 410).
pub fn xp_for(level: u32) -> u32 {
    17 * (level.max(1) - 1).pow(2)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub level: u32,
    pub title: &'static str,
    pub xp: u32,
    /// Part du chemin vers le niveau suivant (0 à 1).
    pub progress: f32,
}

const TITLES: [(u32, &str); 6] = [
    (50, "Hypercruiser"),
    (35, "Légende du plein"),
    (20, "Maître des détours"),
    (10, "Chasseur de centimes"),
    (5, "Éclair curieux"),
    (1, "Petite étincelle"),
];

pub fn level(trips: usize) -> Level {
    let xp = trips as u32 * XP_PER_TRIP;
    let level = (1..).take_while(|&l| xp_for(l) <= xp).last().unwrap_or(1);
    let (low, high) = (xp_for(level), xp_for(level + 1));
    let title = TITLES.iter().find(|(l, _)| *l <= level).map_or("Petite étincelle", |t| t.1);
    Level { level, title, xp, progress: (xp - low) as f32 / (high - low) as f32 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Achievement {
    pub id: &'static str,
    pub name: &'static str,
    /// Ce qu'il faut faire, en clair.
    pub goal: &'static str,
    pub done: f64,
    pub target: f64,
}

impl Achievement {
    pub fn unlocked(&self) -> bool {
        self.done >= self.target
    }
}

/// Écart durée prévue / constatée assez faible pour dire que la prévision était juste.
fn on_time(t: &TripFact) -> bool {
    t.planned_s > 0.0 && t.actual_s > 0.0 && (t.actual_s / t.planned_s - 1.0).abs() <= 0.1
}

fn best_streak(trips: &[TripFact], keep: impl Fn(&TripFact) -> bool) -> f64 {
    let (mut best, mut run) = (0u32, 0u32);
    for t in trips {
        run = if keep(t) { run + 1 } else { 0 };
        best = best.max(run);
    }
    f64::from(best)
}

pub fn achievements(trips: &[TripFact]) -> Vec<Achievement> {
    let count = |f: &dyn Fn(&TripFact) -> bool| trips.iter().filter(|t| f(t)).count() as f64;
    let saved: f64 = trips.iter().filter_map(|t| t.saving).filter(|s| *s > 0.0).sum();
    let mut places: Vec<[f64; 2]> = Vec::new();
    for t in trips {
        if places.iter().all(|p| geo::distance(*p, t.destination) > 300.0) {
            places.push(t.destination);
        }
    }
    let economical = |t: &TripFact| matches!(t.mode, Mode::Eco | Mode::Extreme);
    let a = |id, name, goal, done, target| Achievement { id, name, goal, done, target };
    vec![
        a("cent", "Premier centime", "Une première économie estimée", count(&|t| t.saving.is_some_and(|s| s >= 0.01)).min(1.0), 1.0),
        a("tirelire", "La tirelire sourit", "10 € d'économies estimées", saved, 10.0),
        a("doux", "Tout doux", "10 trajets en Éco", count(&|t| t.mode == Mode::Eco), 10.0),
        a("heure", "Pile à l'heure", "5 trajets en Rapide", count(&|t| t.mode == Mode::Fast), 5.0),
        a("explorateur", "Explorateur", "10 destinations différentes", places.len() as f64, 10.0),
        a("velours", "Éclair de velours", "10 trajets de suite dans les temps prévus", best_streak(trips, on_time), 10.0),
        a("radin", "Radin professionnel", "25 trajets en Éco ou Extremiling", count(&economical), 25.0),
        a("fidele", "Fidèle compagnon", "50 trajets terminés", trips.len() as f64, 50.0),
        a(
            "demon",
            "Le Démoniaque",
            "100 trajets de suite sans choisir Rapide",
            best_streak(trips, |t| !matches!(t.mode, Mode::Fast | Mode::Unknown)),
            100.0,
        ),
        a("legende", "Légende du plein", "200 € d'économies estimées", saved, 200.0),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accessory {
    None,
    Horns,
    Crown,
    Glasses,
}

/// Tenue de l'éclair : même silhouette et même visage, deux couleurs et parfois un accessoire.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Skin {
    pub id: &'static str,
    pub name: &'static str,
    pub face: [u8; 3],
    pub side: [u8; 3],
    pub accessory: Accessory,
    /// Succès qui la débloque ; `None` = offerte.
    pub needs: Option<&'static str>,
}

const fn skin(
    id: &'static str,
    name: &'static str,
    face: [u8; 3],
    side: [u8; 3],
    accessory: Accessory,
    needs: Option<&'static str>,
) -> Skin {
    Skin { id, name, face, side, accessory, needs }
}

pub const SKINS: [Skin; 8] = [
    skin("classique", "Classique", [0x0F, 0x5B, 0xFF], [0x10, 0xE0, 0x90], Accessory::None, None),
    skin("menthe", "Menthe", [0x34, 0xD3, 0x99], [0x0F, 0x9F, 0x6E], Accessory::None, None),
    skin("rose", "Rose bonbon", [0xF4, 0x72, 0xB6], [0xFD, 0xBA, 0xDC], Accessory::None, Some("doux")),
    skin("or", "Pièce d'or", [0xF5, 0xB9, 0x1E], [0xFF, 0xE0, 0x8A], Accessory::None, Some("tirelire")),
    skin("azur", "Explorateur", [0x0E, 0xA5, 0xE9], [0xA5, 0xE3, 0xFF], Accessory::Glasses, Some("explorateur")),
    skin("radin", "Radin professionnel", [0x26, 0x2B, 0x33], [0x34, 0xD3, 0x99], Accessory::Glasses, Some("radin")),
    skin("demon", "Le Démoniaque", [0x8B, 0x3D, 0xF0], [0xF0, 0x5C, 0xC8], Accessory::Horns, Some("demon")),
    skin("legende", "Légende du plein", [0x34, 0xD3, 0x99], [0xF5, 0xB9, 0x1E], Accessory::Crown, Some("legende")),
];

/// Ce qu'il y a à dire de l'arrivée, du plus rare au plus courant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Unlocked,
    /// Arrivé nettement avant l'heure prévue : on plaisante sur la prévision, jamais sur la vitesse.
    Early,
    Late,
    ThreeCents,
    BigSaving,
    Eco,
    Compromise,
    Fast,
    NoSaving,
}

/// Classe un trajet terminé. `unlocked` : un succès vient d'être obtenu.
pub fn classify(t: &TripFact, unlocked: bool) -> Event {
    let known = t.planned_s > 0.0 && t.actual_s > 0.0;
    let gap = t.actual_s - t.planned_s;
    let saving = t.saving.unwrap_or(0.0);
    if unlocked {
        Event::Unlocked
    } else if known && gap < -120.0_f64.max(t.planned_s * 0.1) {
        Event::Early
    } else if known && gap > 300.0_f64.max(t.planned_s * 0.2) {
        Event::Late
    } else if t.mode == Mode::Fast {
        Event::Fast
    } else if (saving * 100.0).round() == 3.0 {
        Event::ThreeCents
    } else if saving < 0.01 {
        Event::NoSaving
    } else if saving >= 10.0 {
        Event::BigSaving
    } else if t.mode == Mode::Compromise {
        Event::Compromise
    } else {
        Event::Eco
    }
}

fn lines(e: Event) -> &'static [&'static str] {
    match e {
        Event::Unlocked => &[
            "Une nouvelle petite victoire !",
            "Tu ne conduis plus. Tu négocies avec chaque goutte de carburant.",
            "Je suis tellement fier de toi !",
        ],
        Event::Early => &[
            "Arrivé en avance ! Mais promis, on n'est pas chronométrés.",
            "Même moi, j'avais pas prévu ça. Et pourtant, je suis un GPS.",
            "Tu avais rendez-vous avec le président ou quoi ?",
        ],
        Event::Late => &[
            "T'as visité les monuments sur le chemin ?",
            "Pas de record aujourd'hui, mais on est arrivés. Et ça, c'est bien.",
            "On n'est pas pressés. Les économies non plus.",
        ],
        Event::ThreeCents => &["Trois centimes. TROIS. On commence à bâtir un empire."],
        Event::BigSaving => &[
            "À ce rythme, tu vas finir par racheter la station-service.",
            "Le pompiste vient de perdre son meilleur client.",
            "Moins de péage, plus de sous. On appelle ça du talent.",
        ],
        Event::Eco => &[
            "Le pompiste ne va pas nous aimer.",
            "Ton portefeuille vient de faire un petit sourire. Moi aussi.",
            "Les petites économies font les grandes aventures !",
            "Tu as choisi le chemin malin ! Chaque petite économie compte.",
            "Certains cherchent la route rapide. Toi, les centimes abandonnés.",
            "Le temps, c'est de l'argent. Et tu as gardé l'argent.",
        ],
        Event::Compromise => &[
            "Du temps ET des sous ? Tu sais négocier, toi.",
            "Un peu de temps gagné, un peu de sous gardés. Joli compromis !",
            "Le juste équilibre ! Même moi, je suis impressionné.",
        ],
        Event::Fast => &[
            "Mission accomplie ! Tu avais des choses à faire et te voilà.",
            "On a gagné du temps ! Mon portefeuille imaginaire s'en remettra.",
            "Arrivé à bon port. C'est déjà une belle journée.",
        ],
        Event::NoSaving => &[
            "Pas de record, mais une mission accomplie !",
            "On est arrivés. C'est déjà une belle journée.",
            "Un trajet de plus ensemble. Ton éclair grandit !",
        ],
    }
}

/// Réplique d'arrivée, sans redire une des cinq dernières tant qu'il en reste d'autres.
pub fn line(e: Event, trip_number: usize, recent: &[String]) -> &'static str {
    let all = lines(e);
    let last: Vec<&String> = recent.iter().rev().take(5).collect();
    let fresh: Vec<&'static str> = all.iter().copied().filter(|l| !last.iter().any(|r| r == l)).collect();
    let from = if fresh.is_empty() { all } else { &fresh };
    from[trip_number % from.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trip(mode: Mode, saving: Option<f64>) -> TripFact {
        TripFact { mode, saving, destination: [43.3, -0.37], planned_s: 1000.0, actual_s: 1010.0 }
    }

    #[test]
    fn levels_grow_with_trips_only() {
        assert_eq!((level(0).level, level(0).title), (1, "Petite étincelle"));
        assert_eq!(level(14).title, "Chasseur de centimes");
        assert_eq!(level(409).title, "Hypercruiser");
        assert!((0..600).all(|n| level(n).level <= level(n + 1).level && (0.0..1.0).contains(&level(n).progress)));
    }

    #[test]
    fn unknown_saving_never_counts() {
        let list = achievements(&[trip(Mode::Eco, None), trip(Mode::Fast, Some(0.0)), trip(Mode::Compromise, Some(-2.0))]);
        assert!(!list[0].unlocked());
        assert_eq!(list[1].done, 0.0);
    }

    #[test]
    fn demon_needs_an_unbroken_run() {
        let mut t = vec![trip(Mode::Eco, Some(1.0)); 60];
        t.push(trip(Mode::Fast, Some(0.0)));
        t.extend(vec![trip(Mode::Compromise, Some(1.0)); 73]);
        let demon = achievements(&t).into_iter().find(|a| a.id == "demon").unwrap();
        assert_eq!((demon.done, demon.unlocked()), (73.0, false));
    }

    #[test]
    fn every_skin_points_to_a_real_achievement() {
        let ids: Vec<_> = achievements(&[]).iter().map(|a| a.id).collect();
        assert!(SKINS.iter().filter_map(|s| s.needs).all(|n| ids.contains(&n)));
    }

    #[test]
    fn events_follow_facts() {
        assert_eq!(classify(&trip(Mode::Fast, Some(0.0)), false), Event::Fast);
        assert_eq!(classify(&trip(Mode::Eco, Some(0.03)), false), Event::ThreeCents);
        assert_eq!(classify(&trip(Mode::Eco, None), false), Event::NoSaving);
        assert_eq!(classify(&TripFact { actual_s: 700.0, ..trip(Mode::Eco, Some(3.0)) }, false), Event::Early);
        assert_eq!(classify(&TripFact { actual_s: 0.0, ..trip(Mode::Eco, Some(3.0)) }, false), Event::Eco);
    }

    #[test]
    fn lines_do_not_repeat() {
        let mut said: Vec<String> = Vec::new();
        for n in 0..30 {
            let l = line(Event::Eco, n, &said);
            assert!(!said.iter().rev().take(5).any(|s| s == l));
            said.push(l.into());
        }
    }
}
