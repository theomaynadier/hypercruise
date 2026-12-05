//! Règles de perception (`toll-rules.js`) : systèmes fermés, barrières, zones, Duplex A86,
//! tarifs horaires, heure de Paris et jours fériés.

use super::PlazaEvent;
use super::data::{TollData, cell_cents};
use crate::clock::{civil_from_days, days_from_civil, iso_date, parse_iso_utc, utc_ms};
use crate::route::Route;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Clone, Debug, PartialEq)]
pub struct ParisTime {
    pub date: String,
    pub day: u32,
    pub minute: u32,
    pub year: i64,
}

/// Dernier dimanche d'un mois (jours depuis l'époque).
/// Jours de pointe du pont de l'île de Ré hors été (tarif été). Dates codées en dur, copiées du JS : elles ne valent
/// que pour 2026 ; à compter de 2027 ces jours retombent silencieusement au tarif normal tant qu'on ne les met pas à jour.
const PONT_RE_SPECIAL_DATES: [&str; 9] =
    ["2026-05-13", "2026-05-14", "2026-05-15", "2026-05-16", "2026-05-17", "2026-05-22", "2026-05-23", "2026-05-24", "2026-05-25"];

fn last_sunday(y: i64, m: u32) -> i64 {
    let next = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) };
    let last = next - 1;
    let dow = (last + 4).rem_euclid(7); // 0 = dimanche
    last - dow
}

/// `parisTime(stamp)` : date, jour de la semaine, minute du jour à Paris (règles UE de l'heure d'été).
pub fn paris_time(stamp: f64) -> ParisTime {
    let ms = stamp.floor();
    let days = (ms / 86_400_000.0).floor() as i64;
    let (y, _, _) = civil_from_days(days);
    let start = last_sunday(y, 3) as f64 * 86_400_000.0 + 3_600_000.0;
    let end = last_sunday(y, 10) as f64 * 86_400_000.0 + 3_600_000.0;
    let offset = if ms >= start && ms < end { 2.0 } else { 1.0 };
    let local = ms + offset * 3_600_000.0;
    let ld = (local / 86_400_000.0).floor() as i64;
    let (ly, lm, ldd) = civil_from_days(ld);
    let minute = ((local - ld as f64 * 86_400_000.0) / 60_000.0).floor() as u32;
    ParisTime { date: format!("{ly:04}-{lm:02}-{ldd:02}"), day: (ld + 4).rem_euclid(7) as u32, minute, year: ly }
}

/// `holidays(y)` : jours fériés français (Pâques + 1, + 39, + 50).
pub fn holidays(y: i64) -> HashSet<String> {
    let a = y % 19;
    let b = y.div_euclid(100);
    let c = y % 100;
    let d = b.div_euclid(4);
    let e = b % 4;
    let f = (b + 8).div_euclid(25);
    let g = (b - f + 1).div_euclid(3);
    let h = (19 * a + b - d - g + 15) % 30;
    let i = c.div_euclid(4);
    let k = c % 4;
    let l = (32 + 2 * e + 2 * i - h - k) % 7;
    let m = (a + 11 * h + 22 * l).div_euclid(451);
    let month = (h + l - 7 * m + 114).div_euclid(31);
    let day = (h + l - 7 * m + 114) % 31 + 1;
    let stamp = utc_ms(y, month as u32, day as u32);
    let mut out: HashSet<String> =
        ["01-01", "05-01", "05-08", "07-14", "08-15", "11-01", "11-11", "12-25"].iter().map(|s| format!("{y}-{s}")).collect();
    for n in [1.0, 39.0, 50.0] {
        out.insert(iso_date(stamp + n * 864e5));
    }
    out
}

const DAYS: [&str; 7] = ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"];

static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static HOURS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d{1,2})h(?:(\d{1,2}))?\s*[àa]\s*(\d{1,2})h(?:(\d{1,2}))?").unwrap());
static RANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"du (\w+) au (\w+)").unwrap());
static DE_DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"de ?\d").unwrap());
static FERIE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"féri|tous les jours|dimanche").unwrap());

/// `text.replace(/, (?=de \d)/g, ' ')`.
fn join_de_clauses(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(", ") {
        let after = &rest[i + 2..];
        let is_de = after.starts_with("de ") && after[3..].starts_with(|c: char| c.is_ascii_digit());
        out.push_str(&rest[..i]);
        out.push_str(if is_de { " " } else { ", " });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `split(/, | et (?=du |les |le )/)`.
fn split_clauses(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut i = 0;
    let b = text.as_bytes();
    while i < b.len() {
        if text[i..].starts_with(", ") {
            out.push(std::mem::take(&mut cur));
            i += 2;
            continue;
        }
        if text[i..].starts_with(" et ") {
            let after = &text[i + 4..];
            if after.starts_with("du ") || after.starts_with("les ") || after.starts_with("le ") {
                out.push(std::mem::take(&mut cur));
                i += 4;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        cur.push(ch);
        i += ch.len_utf8();
    }
    out.push(cur);
    out
}

/// `scheduleMatch(text, t)` : la plage horaire couvre-t-elle l'instant ?
pub fn schedule_match(text: &str, t: &ParisTime) -> bool {
    let text = join_de_clauses(&SPACES.replace_all(&text.to_lowercase(), " "));
    let bank = holidays(t.year).contains(&t.date);
    for clause in split_clauses(&text) {
        let parts: Vec<&str> = clause.split(" et de ").collect();
        for (pi, fragment) in parts.iter().enumerate() {
            let part =
                if pi > 0 { format!("{} de {fragment}", DE_DIGIT.split(&clause).next().unwrap_or("")) } else { fragment.to_string() };
            let Some(m) = HOURS.captures(&part) else { continue };
            let mut allowed: Vec<u32> = Vec::new();
            if part.contains("tous les jours") {
                allowed = (0..7).collect();
            } else {
                if let Some(r) = RANGE.captures(&part) {
                    let ia = DAYS.iter().position(|d| *d == &r[1]).map_or(-1, |x| x as i64);
                    let ib = DAYS.iter().position(|d| *d == &r[2]).map_or(-1, |x| x as i64);
                    for j in 0..7i64 {
                        if (j - ia + 7).rem_euclid(7) <= (ib - ia + 7).rem_euclid(7) {
                            allowed.push(j as u32);
                        }
                    }
                } else {
                    for (j, d) in DAYS.iter().enumerate() {
                        if part.contains(d) {
                            allowed.push(j as u32);
                        }
                    }
                }
                if bank && part.contains("féri") {
                    allowed.push(t.day);
                }
            }
            if !allowed.contains(&t.day) {
                continue;
            }
            if bank && !FERIE.is_match(&part) {
                continue;
            }
            let n = |g: Option<regex::Match>| g.map_or(0, |x| x.as_str().parse::<u32>().unwrap_or(0));
            let from = n(m.get(1)) * 60 + n(m.get(2));
            let to = n(m.get(3)) * 60 + n(m.get(4));
            if t.minute >= from && t.minute <= to {
                return true;
            }
        }
    }
    false
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Charge {
    pub label: String,
    pub cents: f64,
    pub from: f64,
    pub to: f64,
    pub source: String,
    pub kind: &'static str,
    pub key: Option<String>,
    pub time_dependent: bool,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Billing {
    pub error: Option<String>,
    pub charges: Vec<Charge>,
    pub covered: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Default)]
pub struct EvalOptions {
    pub departure_time: Option<f64>,
    pub as_of: Option<String>,
}

/// `evaluate(events, route, options, D)`.
pub fn evaluate(events: &[PlazaEvent], route: &Route, options: &EvalOptions, d: &TollData) -> Billing {
    let total = route.geom.length();
    let departure = options.departure_time.unwrap_or_else(|| {
        options.as_of.as_ref().map_or_else(crate::clock::now_ms, |a| parse_iso_utc(&format!("{a}T10:00:00Z")).unwrap_or(f64::NAN))
    });
    let mut out = Billing::default();
    let mut used: HashSet<usize> = HashSet::new();
    let mut entry: Option<&PlazaEvent> = None;
    let source = |id: Option<&str>| -> String {
        if let Some(id) = id
            && let Some(s) = d.sources.iter().find(|s| s.id == id)
            && let Some(u) = &s.url
            && !u.is_empty()
        {
            return u.clone();
        }
        match id {
            Some(i) if i.starts_with("https://") => i.to_string(),
            _ => d.price_source.clone(),
        }
    };
    #[allow(clippy::too_many_arguments)]
    fn add(
        out: &mut Billing,
        label: String,
        cents: f64,
        from: f64,
        to: f64,
        src: String,
        kind: &'static str,
        key: Option<String>,
        td: bool,
    ) -> bool {
        if !cents.is_finite() || cents < 0.0 {
            return false;
        }
        out.charges.push(Charge { label, cents, from, to, source: src, kind, key, time_dependent: td });
        out.covered.push([from - 650.0, to + 650.0]);
        true
    }
    let instant = |e: &PlazaEvent| -> ParisTime {
        let mut fraction = e.distance / total;
        let segs = &route.roads.segments;
        let sum: f64 = segs.iter().map(|s| s.base_seconds).sum();
        if sum > 0.0 {
            let edge = e.distance * (segs.last().unwrap().to / total);
            let mut elapsed = 0.0;
            for s in segs {
                if edge >= s.to {
                    elapsed += s.base_seconds;
                } else if edge > s.from {
                    let span = s.to - s.from;
                    elapsed += s.base_seconds * (edge - s.from) / if span == 0.0 { 1.0 } else { span };
                    break;
                } else {
                    break;
                }
            }
            fraction = elapsed / sum;
        }
        paris_time(departure + route.seconds * fraction * 1000.0)
    };
    let rate = |e: &PlazaEvent| -> f64 {
        let t = instant(e);
        match e.st.schedule.as_deref() {
            Some("A14") => {
                let peak = t.day >= 1
                    && t.day <= 5
                    && !holidays(t.year).contains(&t.date)
                    && ((600..960).contains(&t.minute) || t.minute >= 1260 || t.minute < 360);
                if peak { 660.0 } else { 1080.0 }
            }
            Some("A355") => {
                let want = if e.st.schedule_facility.as_deref() == Some("lateral") { "Latérale" } else { "Barrière" };
                let row = d.time_schedules.a355.iter().find(|r| {
                    r.get("Trajet").is_some_and(|tr| tr.contains(want))
                        && schedule_match(r.get("plage horaire").map_or("", String::as_str), &t)
                });
                row.map_or(f64::NAN, |r| cell_cents(r.get("Tarif_TTC").map_or("", String::as_str)))
            }
            Some("PONT_RE") => {
                let md = &t.date[5..];
                let special = PONT_RE_SPECIAL_DATES;
                if ("06-15"..="09-15").contains(&md) || special.contains(&t.date.as_str()) {
                    1600.0
                } else if md >= "11-15" || md <= "03-01" {
                    400.0
                } else {
                    800.0
                }
            }
            _ => match e.st.summer_cents {
                Some(s) if s != 0.0 && &t.date[5..] >= "06-15" && &t.date[5..] <= "09-15" => s,
                _ => e.st.cents.unwrap_or(f64::NAN),
            },
        }
    };
    let price = |k: &str| d.prices_cents.get(k).copied().unwrap_or(f64::NAN);
    let err = |out: Billing, m: &str| Billing { error: Some(m.to_string()), ..out };
    let mut i = 0;
    while i < events.len() {
        if used.contains(&i) {
            i += 1;
            continue;
        }
        let e = &events[i];
        if let Some(net) = &e.st.matrix_network {
            let mut j = i + 1;
            while j < events.len() && events[j].st.matrix_network.as_ref() == Some(net) {
                j += 1;
            }
            let group = &events[i..j];
            let last = group.last().unwrap();
            let mut ks = [e.st.key.clone(), last.st.key.clone()];
            ks.sort_by(|a, b| crate::js::utf16_cmp(a, b));
            let key = ks.join("~");
            let p = if group.len() > 1 && e.st.key != last.st.key {
                price(&key)
            } else {
                group.iter().find_map(|x| x.st.default_cents.filter(|c| c.is_finite())).unwrap_or(f64::NAN)
            };
            if !p.is_finite() {
                return err(out, "Tarif du parcours de ce réseau à confirmer");
            }
            let label = if group.len() > 1 { format!("{} → {}", e.st.label, last.st.label) } else { e.st.label.clone() };
            let src = d.pair_sources.get(&key).cloned().or_else(|| e.st.source.clone()).unwrap_or_else(|| "SAPN.pdf".into());
            add(&mut out, label, p, e.distance, last.distance, source(Some(&src)), "closed", None, false);
            let n = out.covered.len();
            out.covered[n - 1] =
                [e.distance - if e.st.barrier { 5000.0 } else { 650.0 }, last.distance + if last.st.barrier { 5000.0 } else { 650.0 }];
            i = j;
            continue;
        }
        if e.st.kind == "zone" {
            let mut group = Vec::new();
            for (j, x) in events.iter().enumerate().skip(i) {
                if x.st.kind == "zone" && x.st.zone == e.st.zone && x.distance - e.distance < 15000.0 {
                    group.push(x);
                    used.insert(j);
                }
            }
            let sides: HashSet<_> = group.iter().map(|x| x.st.side.clone()).collect();
            let p = if sides.len() > 1 {
                e.st.transit_cents
            } else if e.st.side.as_deref() == Some("west") {
                e.st.west_cents
            } else {
                e.st.east_cents
            };
            let label = e.st.label.split(" · ").next().unwrap_or("").to_string();
            add(
                &mut out,
                label,
                p.unwrap_or(f64::NAN),
                e.distance,
                group.last().unwrap().distance,
                source(e.st.source.as_deref()),
                "closed",
                None,
                false,
            );
            i += 1;
            continue;
        }
        if e.st.kind == "duplex" {
            let mut end = i + 1;
            while end < events.len() && events[end].st.kind == "duplex" {
                end += 1;
            }
            let last = &events[end - 1];
            if end - i < 2 || last.st.duplex_node == e.st.duplex_node {
                return err(out, "Entrée ou sortie du Duplex A86 manquante");
            }
            let t = instant(e);
            let bank = holidays(t.year).contains(&t.date);
            let next_day = iso_date(parse_iso_utc(&format!("{}T12:00:00Z", t.date)).unwrap_or(f64::NAN) + 864e5);
            let day = if bank || t.day == 0 {
                "dimanches+fêtes".to_string()
            } else if holidays(t.year).contains(&next_day) {
                "veilles de fêtes".to_string()
            } else if &t.date[5..7] == "08" && t.day > 0 && t.day < 6 {
                "jours ouvrables août".to_string()
            } else {
                DAYS[t.day as usize].to_string()
            };
            let name = |n: &Option<String>| match n.as_deref() {
                Some("RUEIL") => "Rueil",
                Some("VAUCRESSON") => "Vaucresson",
                Some("VELIZY") => "Vélizy",
                _ => "undefined",
            };
            let column = format!("{}_{}", name(&e.st.duplex_node), name(&last.st.duplex_node));
            let minute = |v: &str| -> f64 {
                static M: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)H(\d+)?").unwrap());
                M.captures(v)
                    .map_or(f64::NAN, |m| m[1].parse::<f64>().unwrap() * 60.0 + m.get(2).map_or(0.0, |x| x.as_str().parse().unwrap()))
            };
            let row = d.time_schedules.a86.iter().find(|r| {
                r.get("Type_jour").is_some_and(|x| x.to_lowercase() == day)
                    && r.get("paiement_badge").map(String::as_str) == Some("non")
                    && t.minute as f64 >= minute(r.get("Heure_début").map_or("", String::as_str))
                    && (t.minute as f64) < minute(r.get("heure_fin").map_or("", String::as_str))
            });
            let cents = row.and_then(|r| r.get(&column)).filter(|v| !v.is_empty()).map(|v| cell_cents(v));
            let Some(cents) = cents else { return err(out, "Tarif horaire du Duplex A86 indisponible") };
            let label = format!(
                "Duplex A86 · {} → {}",
                e.st.duplex_node.clone().unwrap_or_default(),
                last.st.duplex_node.clone().unwrap_or_default()
            );
            add(&mut out, label, cents, e.distance, last.distance, source(e.st.source.as_deref()), "closed", Some(e.st.key.clone()), true);
            i = end;
            continue;
        }
        if e.st.kind == "unsupported" {
            return err(out, "Tarif de ce réseau indisponible");
        }
        if e.st.kind == "open" {
            let cents = rate(e);
            if !add(
                &mut out,
                e.st.label.clone(),
                cents,
                e.distance,
                e.distance,
                source(e.st.source.as_deref()),
                "open",
                Some(e.st.key.clone()),
                e.st.schedule.is_some(),
            ) {
                return err(out, "Tarif horaire indisponible");
            }
            i += 1;
            continue;
        }
        if e.st.kind == "choice" && entry.is_none() {
            add(
                &mut out,
                e.st.label.clone(),
                e.st.open_cents.unwrap_or(f64::NAN),
                e.distance,
                e.distance,
                source(Some("Tarifs_ASF.txt")),
                "open",
                Some(e.st.key.clone()),
                false,
            );
            i += 1;
            continue;
        }
        let Some(en) = entry else {
            if e.st.kind == "closedExit"
                && let Some(c) = e.st.default_cents.filter(|c| c.is_finite())
            {
                add(
                    &mut out,
                    e.st.label.clone(),
                    c,
                    e.distance,
                    e.distance,
                    source(e.st.source.as_deref()),
                    "open",
                    Some(e.st.key.clone()),
                    false,
                );
                i += 1;
                continue;
            }
            entry = Some(e);
            i += 1;
            continue;
        };
        let ak = en.st.alternate_keys.clone().unwrap_or_else(|| vec![en.st.key.clone()]);
        let bk = e.st.alternate_keys.clone().unwrap_or_else(|| vec![e.st.key.clone()]);
        let mut pairs = Vec::new();
        for a in &ak {
            for b in &bk {
                let mut v = [a.clone(), b.clone()];
                v.sort_by(|x, y| crate::js::utf16_cmp(x, y));
                let k = v.join("~");
                if price(&k).is_finite() {
                    pairs.push(k);
                }
            }
        }
        let p = pairs.first().map_or(f64::NAN, |k| price(k));
        if pairs.len() != 1 || !p.is_finite() {
            return err(out, "Couple entrée / sortie non tarifé");
        }
        let key = &pairs[0];
        add(
            &mut out,
            format!("{} → {}", en.st.label, e.st.label),
            p,
            en.distance,
            e.distance,
            source(d.pair_sources.get(key).map(String::as_str)),
            "closed",
            None,
            false,
        );
        entry = None;
        i += 1;
    }
    if entry.is_some() {
        out.error = Some("Entrée ou sortie de péage manquante".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heure_de_paris_et_feries() {
        // 2026-07-14 08:30 UTC = 10:30 à Paris (heure d'été), mardi.
        let t = paris_time(utc_ms(2026, 7, 14) + 8.5 * 3_600_000.0);
        assert_eq!((t.date.as_str(), t.day, t.minute, t.year), ("2026-07-14", 2, 630, 2026));
        // 2026-12-31 23:30 UTC = 2027-01-01 00:30 à Paris.
        let t = paris_time(utc_ms(2026, 12, 31) + 23.5 * 3_600_000.0);
        assert_eq!((t.date.as_str(), t.minute), ("2027-01-01", 30));
        let h = holidays(2026);
        assert!(h.contains("2026-04-06") && h.contains("2026-05-14") && h.contains("2026-05-25"), "{h:?}");
    }

    #[test]
    fn plages_horaires_a355() {
        let text = "Tous les jours de 00h00 à 04h59, les dimanches et jours fériés de 05h00 à 05h59, du lundi au jeudi de19h30 à 19h59";
        let t = |day, minute| ParisTime { date: "2026-11-25".into(), day, minute, year: 2026 };
        assert!(schedule_match(text, &t(3, 4 * 60)));
        assert!(schedule_match(text, &t(3, 19 * 60 + 40)));
        assert!(!schedule_match(text, &t(5, 19 * 60 + 40)));
    }
}
