//! Graphe des échangeurs (docs/MOTEUR-MODES.md §4.6) : le long du Rapide, où peut-on sortir de l'autoroute,
//! où peut-on y rentrer, et combien coûte exactement chaque morceau ?
//!
//! Le prix d'une autoroute fermée ne dépend que du couple entrée/sortie : deux sorties bien placées peuvent
//! effacer l'essentiel d'un péage alors qu'une troisième ne rapporte rien. On calcule donc une fois chaque
//! détour local (« sortir en i, rentrer en j »), puis on cherche la meilleure *combinaison* de détours avec
//! la grille tarifaire officielle. Les tronçons dont le tarif publié est 0 € restent sur l'autoroute.
//!
//! Ce module est pur (géométrie, prix, choix) ; `planner.rs` lance les recherches du moteur.

use crate::geo::LatLon;
use crate::js::number_to_string as n;
use crate::objectives;
use crate::profile::Profile;
use crate::route::Route;
use crate::tolls::data::{DATA, Station};
use crate::tolls::{PlazaEvent, projection};

/// Une gare trop loin du tracé n'est pas celle d'un échangeur de cette autoroute.
const RAMP_METERS: f64 = 1500.0;
/// Marge sur l'autoroute avant une sortie et après une entrée : la bretelle y est comprise.
const RAMP_MARGIN: f64 = 2300.0;
/// Autour d'une barrière en pleine voie, il faut remonter jusqu'à l'échangeur gratuit le plus proche.
const BARRIER_MARGIN: f64 = 10000.0;
/// Au-delà, un détour d'un seul tenant n'est plus local : la recherche « sans péage » le trouve mieux.
const MAX_SPAN: f64 = 65000.0;
/// Détours calculés au plus (les meilleurs rendements estimés d'abord).
const MAX_LINKS: usize = 56;

/// Point de sortie ou d'entrée possible le long du tracé.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub key: String,
    pub label: String,
    /// Position le long du tracé (m).
    pub at: f64,
    pub barrier: bool,
}

/// Portion payante : parcours en système fermé (entrée → sortie), ou barrière à tarif fixe (un seul nœud).
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub nodes: Vec<Node>,
    pub cents: f64,
}

/// Détour local à calculer : quitter le tracé après `cut.0`, le reprendre avant `cut.1`.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub exit: String,
    pub entry: String,
    pub cut: (f64, f64),
    pub nogo: String,
    /// Économie de péage de ce seul détour (centimes), d'après la grille.
    pub saving: f64,
}

/// Détour calculé : ce qu'il change au temps, au carburant et à la suite des gares franchies.
#[derive(Clone, Debug)]
pub struct Link {
    pub name: String,
    pub window: Window,
    pub seconds: f64,
    pub fuel: f64,
    pub toll: f64,
    /// Gares du tracé d'origine `[a, b)` remplacées par `events`.
    range: (usize, usize),
    events: Vec<PlazaEvent>,
}

/// Une combinaison de détours compatibles (indices croissants le long du tracé).
#[derive(Clone, Debug, PartialEq)]
pub struct Combo {
    pub links: Vec<usize>,
    pub seconds: f64,
    pub euros: f64,
    pub toll: f64,
}

fn keys(s: &Station) -> Vec<&str> {
    s.alternate_keys.as_ref().map_or_else(|| vec![s.key.as_str()], |k| k.iter().map(String::as_str).collect())
}

/// Tarif publié entre deux gares d'un système fermé (centimes) ; `None` s'il est inconnu ou ambigu.
fn pair_cents(a: &[&str], b: &[&str]) -> Option<f64> {
    let mut found = None;
    for x in a {
        for y in b {
            let (lo, hi) = if crate::js::utf16_cmp(x, y).is_le() { (x, y) } else { (y, x) };
            if let Some(c) = DATA.prices_cents.get(&format!("{lo}~{hi}")).filter(|c| c.is_finite()) {
                if found.is_some() {
                    return None;
                }
                found = Some(*c);
            }
        }
    }
    found
}

fn simple_closed(s: &Station) -> bool {
    s.kind == "closed" && s.matrix_network.is_none()
}

/// Prix d'une suite de gares (centimes) ; `None` si un réseau particulier (zone, duplex, horaire) intervient.
fn price_events<'a>(events: impl IntoIterator<Item = &'a PlazaEvent>) -> Option<f64> {
    let mut entry: Option<&Station> = None;
    let mut total = 0.0;
    for e in events {
        if e.st.kind == "open" && e.st.schedule.is_none() && e.st.summer_cents.is_none() {
            total += e.st.cents?;
        } else if simple_closed(&e.st) {
            match entry.take() {
                None => entry = Some(&e.st),
                Some(a) => total += pair_cents(&keys(a), &keys(&e.st))?,
            }
        } else {
            return None;
        }
    }
    entry.is_none().then_some(total)
}

fn events(route: &Route) -> &[PlazaEvent] {
    route.toll_quote.as_ref().filter(|q| q.complete).and_then(|q| q.events.as_deref()).unwrap_or_default()
}

/// Position d'un point le long du tracé et distance au tracé, si elle est inférieure à `max`.
fn locate(route: &Route, p: LatLon, max: f64) -> Option<(f64, f64)> {
    let (pts, cum) = (&route.geom.coordinates, &route.geom.cumulative);
    let (dlat, dlon) = (max / 111_000.0, max / 70_000.0);
    let mut best: Option<(f64, f64)> = None;
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1], pts[i]);
        if p[0] < a[0].min(b[0]) - dlat || p[0] > a[0].max(b[0]) + dlat || p[1] < a[1].min(b[1]) - dlon || p[1] > a[1].max(b[1]) + dlon {
            continue;
        }
        let q = projection(p, a, b);
        if q.meters <= max && best.is_none_or(|(_, m)| q.meters < m) {
            best = Some((cum[i - 1] + (cum[i] - cum[i - 1]) * q.t, q.meters));
        }
    }
    best
}

/// Portions payantes du tracé, avec tous les échangeurs tarifés longés entre l'entrée et la sortie.
pub fn stretches(route: &Route) -> Vec<Stretch> {
    let mut out = Vec::new();
    let mut entry: Option<&PlazaEvent> = None;
    let node = |e: &PlazaEvent| Node { key: e.st.key.clone(), label: e.st.label.clone(), at: e.distance, barrier: e.st.barrier };
    for e in events(route) {
        if e.st.kind == "open" {
            if let Some(c) = e.st.cents.filter(|c| *c > 0.0) {
                out.push(Stretch { nodes: vec![node(e)], cents: c });
            }
            continue;
        }
        if !simple_closed(&e.st) {
            entry = None;
            continue;
        }
        let Some(a) = entry.take() else {
            entry = Some(e);
            continue;
        };
        let (ka, kb) = (keys(&a.st), keys(&e.st));
        let Some(cents) = pair_cents(&ka, &kb).filter(|c| *c > 0.0) else { continue };
        let mut nodes = vec![node(a)];
        for s in DATA.stations.iter().filter(|s| simple_closed(s) && s.lat != 0.0) {
            let k = keys(s);
            if k.iter().any(|x| ka.contains(x) || kb.contains(x)) || pair_cents(&ka, &k).is_none() || pair_cents(&k, &kb).is_none() {
                continue;
            }
            let Some((at, off)) = locate(route, [s.lat, s.lon], RAMP_METERS) else { continue };
            if at <= a.distance + 800.0 || at >= e.distance - 800.0 {
                continue;
            }
            match nodes.iter_mut().find(|n| n.key == s.key) {
                Some(n) if off < 60.0 => n.at = at,
                Some(_) => {}
                None => nodes.push(Node { key: s.key.clone(), label: s.label.clone(), at, barrier: s.barrier }),
            }
        }
        nodes.sort_by(|x, y| x.at.total_cmp(&y.at));
        nodes.push(node(e));
        out.push(Stretch { nodes, cents });
    }
    out
}

/// Détours à calculer, les plus prometteurs d'abord. `no_tolls` : il faut pouvoir enjamber de longues portions
/// payantes pour rejoindre la portion gratuite suivante.
pub fn windows(route: &Route, no_tolls: bool) -> Vec<Window> {
    let max_span = if no_tolls { 2.0 * MAX_SPAN } else { MAX_SPAN };
    let total = route.geom.length();
    let cut_start = |at: f64| if at < 2500.0 { 0.0 } else { at };
    let cut_end = |at: f64| if total - at < 2500.0 { total } else { at };
    let circle = |p: LatLon| format!("{},{},40", n(p[1]), n(p[0]));
    let nogo = |at: f64| circle(route.geom.point_at(at));
    // Une barrière a souvent des bretelles payantes à côté d'elle : on ferme toutes les gares proches.
    let plazas = |at: f64| -> Vec<String> {
        let c = route.geom.point_at(at);
        let mut near: Vec<LatLon> = vec![c];
        for s in DATA.stations.iter().filter(|s| s.lat != 0.0 && crate::geo::distance([s.lat, s.lon], c) < RAMP_METERS) {
            if near.len() < 8 && near.iter().all(|p| crate::geo::distance(*p, [s.lat, s.lon]) > 35.0) {
                near.push([s.lat, s.lon]);
            }
        }
        near.into_iter().map(circle).collect()
    };
    let mut out: Vec<(f64, Window)> = Vec::new();
    for s in stretches(route) {
        let last = s.nodes.len() - 1;
        if last == 0 {
            let b = &s.nodes[0];
            let cut = (cut_start(b.at - BARRIER_MARGIN), cut_end(b.at + BARRIER_MARGIN));
            let w = Window { exit: b.label.clone(), entry: b.label.clone(), cut, nogo: plazas(b.at).join(";"), saving: s.cents };
            out.push((f64::INFINITY, w));
            continue;
        }
        let cents = |a: usize, b: usize| if a == b { Some(0.0) } else { pair_cents(&[&s.nodes[a].key], &[&s.nodes[b].key]) };
        // Sans péage, un détour n'est utile que s'il s'enchaîne avec une portion gratuite (ou une extrémité).
        let free = |a: usize, b: usize| cents(a, b).is_some_and(|c| c <= 0.0);
        let chains = |i: usize, j: usize| (i == 0 || (0..i).any(|h| free(h, i))) && (j == last || (j + 1..=last).any(|k| free(j, k)));
        for i in 0..last {
            for j in i + 1..=last {
                if no_tolls && !chains(i, j) {
                    continue;
                }
                let (a, b) = (&s.nodes[i], &s.nodes[j]);
                let (Some(before), Some(after)) = (cents(0, i), cents(j, last)) else { continue };
                let saving = s.cents - before - after;
                // Rien à gagner : le morceau contourné est gratuit, ou la grille ne le facture pas à part.
                if saving < 30.0 || b.at - a.at > max_span || cents(i, j).is_some_and(|c| c <= 0.0) {
                    continue;
                }
                let from = if i > 0 {
                    (a.at - RAMP_MARGIN).max((s.nodes[i - 1].at + a.at) / 2.0)
                } else {
                    cut_start(a.at - if a.barrier { BARRIER_MARGIN } else { 8000.0 })
                };
                let to = if j < last {
                    (b.at + RAMP_MARGIN).min((b.at + s.nodes[j + 1].at) / 2.0)
                } else {
                    cut_end(b.at + if b.barrier { BARRIER_MARGIN } else { 8000.0 })
                };
                let mut closed: Vec<String> = s.nodes[i..=j].windows(2).map(|w| nogo((w[0].at + w[1].at) / 2.0)).collect();
                closed.extend([a, b].iter().filter(|x| x.barrier).flat_map(|x| plazas(x.at)));
                // Rendement estimé : 70 km/h dehors contre 125 km/h sur l'autoroute, 3 min pour sortir et rentrer.
                let km = (b.at - a.at) / 1000.0;
                let hours = km * (1.15 / 70.0 - 1.0 / 125.0) + 0.05;
                let w = Window { exit: a.label.clone(), entry: b.label.clone(), cut: (from, to), nogo: closed.join(";"), saving };
                out.push((saving / 100.0 / hours, w));
            }
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.into_iter().take(MAX_LINKS).map(|x| x.1).collect()
}

/// Mesure un détour (tracé local seul) face au morceau qu'il remplace ; `None` s'il n'apporte rien ou si une de
/// ses gares n'est pas tarifée.
pub fn link(name: &str, window: &Window, reference: &Route, bypass: &Route, p: &Profile) -> Option<Link> {
    let (from, to) = window.cut;
    let (mut seconds, mut liters) = (0.0, 0.0);
    for s in reference.roads.segments.iter().filter(|s| s.to > from && s.from < to && s.to > s.from) {
        let share = (s.to.min(to) - s.from.max(from)) / (s.to - s.from);
        seconds += s.base_seconds * share;
        liters += s.base_liters * share;
    }
    let base = events(reference);
    let range = (base.partition_point(|e| e.distance < from), base.partition_point(|e| e.distance <= to));
    // Le détour commence souvent en pleine autoroute : son devis isolé n'a pas de sens, sa suite de gares si.
    let quote = bypass.toll_quote.as_ref()?;
    let crossed = quote.events.clone().unwrap_or_default();
    let after: Vec<&PlazaEvent> = base[..range.0].iter().chain(&crossed).chain(&base[range.1..]).collect();
    let l = Link {
        name: name.to_string(),
        window: window.clone(),
        seconds: bypass.seconds - seconds,
        fuel: (bypass.native_fuel.liters - liters) * p.price,
        toll: (price_events(after)? - price_events(base)?) / 100.0,
        range,
        events: crossed,
    };
    (l.toll <= -0.2 && l.seconds.is_finite() && l.fuel.is_finite()).then_some(l)
}

/// Toutes les combinaisons de détours qui ne se chevauchent pas (au plus `max`), la combinaison vide comprise.
pub fn combos(reference: &Route, links: &[Link], p: &Profile, max: usize) -> Vec<Combo> {
    let base = events(reference);
    let base_fuel = reference.native_fuel.liters * p.price;
    let mut order: Vec<usize> = (0..links.len()).collect();
    order.sort_by(|&a, &b| links[a].window.cut.0.total_cmp(&links[b].window.cut.0));
    let evaluate = |chosen: &[usize]| -> Combo {
        let mut list: Vec<&PlazaEvent> = Vec::new();
        let mut at = 0;
        for &i in chosen {
            let l = &links[i];
            list.extend(base.get(at..l.range.0.max(at)).unwrap_or_default());
            list.extend(&l.events);
            at = l.range.1.max(at);
        }
        list.extend(base.get(at..).unwrap_or_default());
        let sum = |f: fn(&Link) -> f64| chosen.iter().map(|&i| f(&links[i])).sum::<f64>();
        let toll = price_events(list).map_or(f64::INFINITY, |c| c / 100.0);
        Combo { links: chosen.to_vec(), seconds: reference.seconds + sum(|l| l.seconds), euros: base_fuel + sum(|l| l.fuel) + toll, toll }
    };
    let mut out = vec![evaluate(&[])];
    let mut stack: Vec<(Vec<usize>, usize)> = vec![(Vec::new(), 0)];
    while let Some((chosen, next)) = stack.pop() {
        for (k, &i) in order.iter().enumerate().skip(next) {
            let l = &links[i];
            if chosen.last().is_some_and(|&q| links[q].window.cut.1 > l.window.cut.0 || links[q].range.1 > l.range.0) {
                continue;
            }
            let mut c = chosen.clone();
            c.push(i);
            out.push(evaluate(&c));
            if c.len() < max {
                stack.push((c, k + 1));
            }
        }
    }
    out
}

/// Combinaisons à calculer pour de bon : le moindre péage, la moitié, le quart, et le meilleur rendement
/// à la valeur du temps d'Éco et du Compromis. Jamais une combinaison plus lente *et* plus chère qu'une autre.
pub fn shortlist(all: &[Combo], free_only: bool) -> Vec<Combo> {
    let mut front: Vec<&Combo> = all.iter().filter(|c| !free_only || c.toll < 0.005).collect();
    front.sort_by(|a, b| a.seconds.total_cmp(&b.seconds).then(a.euros.total_cmp(&b.euros)));
    let mut best = f64::INFINITY;
    front.retain(|c| {
        let keep = c.euros < best - 0.05;
        best = best.min(c.euros);
        keep
    });
    let Some(full) = all.first() else { return Vec::new() };
    let mut out: Vec<Combo> = Vec::new();
    let mut add = |c: Option<&&Combo>| {
        if let Some(c) = c.filter(|c| !c.links.is_empty())
            && !out.contains(c)
        {
            out.push((*c).clone());
        }
    };
    let least = |f: &dyn Fn(&Combo) -> f64| front.iter().filter(|c| !c.links.is_empty()).min_by(|a, b| f(a).total_cmp(&f(b)));
    if free_only {
        add(least(&|c| c.seconds));
        add(least(&|c| objectives::generalized(c.euros, c.seconds, objectives::eco::VALUE_OF_TIME)));
        return out;
    }
    add(least(&|c| objectives::generalized(c.euros, c.seconds, objectives::compromise::MAX_PRICE_PER_HOUR_SAVED)));
    add(least(&|c| objectives::generalized(c.euros, c.seconds, objectives::eco::VALUE_OF_TIME)));
    add(least(&|c| c.toll * 1000.0 + c.seconds / 3600.0));
    for ratio in [0.5, 0.25, 0.75] {
        // Meilleur rendement parmi les combinaisons proches de cette part de péage.
        let near = |c: &Combo| (c.toll / full.toll.max(0.01) - ratio).abs();
        add(least(&|c| near(c).max(0.12) * 60.0 + objectives::generalized(c.euros, c.seconds, 15.0)));
    }
    out
}

/// Combinaisons à essayer quand on en redemande : celles que `shortlist` a laissées de côté, par lots de quatre,
/// étalées sur toute la part de péage (rien de plus cher et plus lent qu'une autre).
pub fn next_best(all: &[Combo], round: usize) -> Vec<Combo> {
    let tried = shortlist(all, false);
    let mut rest: Vec<&Combo> = all
        .iter()
        .filter(|c| !c.links.is_empty() && c.euros.is_finite() && !tried.contains(c))
        .filter(|c| !all.iter().any(|o| o.seconds < c.seconds - 1.0 && o.euros < c.euros - 0.05))
        .collect();
    rest.sort_by(|a, b| a.toll.total_cmp(&b.toll).then(a.seconds.total_cmp(&b.seconds)));
    let step = rest.len().div_ceil(4).max(1);
    (0..4).filter_map(|i| rest.get(i * step + round).map(|c| (*c).clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(key: &str) -> PlazaEvent {
        let st = DATA.stations.iter().find(|s| s.key == key).unwrap_or_else(|| panic!("gare {key}")).clone();
        PlazaEvent { st, ..PlazaEvent::default() }
    }

    /// Constats de terrain de Théo : l'A64 ne coûte rien entre Tarbes-Est et Capvern, Muret est une barrière.
    #[test]
    fn a64_free_section_and_muret_barrier() {
        assert_eq!(price_events(&[event("A64|TARBES EST"), event("A64|CAPVERN")]), Some(0.0));
        assert_eq!(price_events(&[event("A64|CAPVERN"), event("A64|TARBES EST")]), Some(0.0));
        let muret = event("A64|MURET");
        assert!(muret.st.barrier && muret.st.kind == "open");
        assert_eq!(price_events(&[muret]), Some(180.0));
    }

    /// Sortir à Tarbes-Est coûte le tarif de Pau à Tarbes-Est, puis plus rien jusqu'à Capvern.
    #[test]
    fn leaving_and_joining_reprices_both_halves() {
        let all = [event("A64|PAU CENTRE"), event("A64|SOUMOULOU"), event("A64|TARBES EST"), event("A64|CAPVERN")];
        assert_eq!(price_events(&all), Some(120.0));
        assert_eq!(price_events(&all[..3]), None, "une entrée sans sortie n'a pas de prix");
    }

    fn combo(links: &[usize], minutes: f64, euros: f64, toll: f64) -> Combo {
        Combo { links: links.to_vec(), seconds: minutes * 60.0, euros, toll }
    }

    #[test]
    fn shortlist_never_keeps_a_dominated_combination() {
        let all =
            [combo(&[], 180.0, 46.0, 15.0), combo(&[0], 200.0, 38.0, 7.0), combo(&[1], 210.0, 39.0, 7.5), combo(&[0, 2], 240.0, 30.0, 0.0)];
        let kept = shortlist(&all, false);
        assert!(kept.iter().all(|c| c.links != [1]) && !kept.is_empty());
        assert_eq!(shortlist(&all, true), vec![all[3].clone()]);
        // Redemander donne d'autres combinaisons, jamais une déjà essayée ni une battue sur les deux tableaux.
        let more = next_best(&all, 0);
        assert!(more.iter().all(|c| !kept.contains(c) && c.links != [1]));
    }
}
