//! « Choisis ta route » : phrase du copilote, colonnes Éco / Compromis / Rapide, liste dépliée et compromis.

use super::*;
use crate::glyphs;
use egui::text::{LayoutJob, TextFormat};

/// Un détour du Compromis : on sort à `exit`, on reprend l'autoroute à `entry`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Bypass {
    pub exit: String,
    pub entry: String,
    /// Péage évité (€).
    pub toll: f64,
}

/// Sens d'une barrière : « Muret vers Toulouse » se lit « Muret ».
fn place_name(label: &str) -> &str {
    label.split(" vers ").next().and_then(|s| s.split(" depuis ").next()).unwrap_or(label).trim()
}

pub(super) fn bypasses(strategy: Option<&serde_json::Map<String, serde_json::Value>>) -> Vec<Bypass> {
    let list = strategy.and_then(|s| s.get("bypasses")).and_then(|v| v.as_array());
    list.into_iter()
        .flatten()
        .filter_map(|b| {
            let name = |k: &str| b.get(k).and_then(|v| v.as_str()).map(|s| place_name(s).to_string());
            Some(Bypass { exit: name("exit")?, entry: name("entry")?, toll: b.get("toll")?.as_f64()? })
        })
        .collect()
}

/// Kilomètres d'autoroute parcourus sans rien payer, d'après le devis de péage (un tronçon à 0 € est gratuit).
pub(super) fn free_motorway_km(r: &Route) -> f64 {
    let m: f64 = r.roads.segments.iter().filter(|s| s.road_class == "motorway" && !s.toll).map(|s| s.to - s.from).sum();
    m / 1000.0
}

/// Ce que la carte doit dire de sa route : détours, ou même route qu'une autre à une autre allure.
pub(super) fn note(reasons: &[String], bypasses: &[Bypass], route: &Route) -> String {
    use hc_core::selector::{SAME_AS_ECO, SAME_AS_FAST};
    if reasons.iter().any(|r| r == SAME_AS_FAST) {
        let gentle = route.plan.cruise == hc_core::planner::GENTLE_CRUISE;
        let how = if gentle { "à 70 au lieu de 80 sur les routes" } else { "à 110 au lieu de 130 sur autoroute" };
        return format!("Même route que le Rapide, {how}.");
    }
    if reasons.iter().any(|r| r == SAME_AS_ECO) {
        return "Même route que l'Éco, sans lever le pied.".into();
    }
    let parts: Vec<String> = bypasses
        .iter()
        .map(|b| {
            if b.exit == b.entry {
                format!("contourne le péage de {}", b.exit)
            } else {
                format!("sors à {}, reprends à {}", b.exit, b.entry)
            }
        })
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    let saved: f64 = bypasses.iter().map(|b| b.toll).sum();
    let text = parts.join(", puis ");
    let mut c = text.chars();
    let text: String = c.next().into_iter().flat_map(char::to_uppercase).chain(c).collect();
    format!("{text} : {} de péage en moins.", euros(saved))
}

/// Ton d'un morceau de phrase.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tone {
    Plain,
    Strong,
    Money,
}

fn rich(parts: &[(String, Tone)], size: f32, width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (t, tone) in parts {
        let (family, color) = match tone {
            Tone::Plain => (FontFamily::Proportional, TEXT2()),
            Tone::Strong => (bold_family(), TEXT()),
            Tone::Money => (xbold_family(), ECO_INK()),
        };
        job.append(t, 0.0, TextFormat { font_id: FontId::new(size, family), color, ..TextFormat::default() });
    }
    job
}

fn span(minutes: i64) -> String {
    duration(minutes as f64 * 60.0)
}

impl App {
    fn role_name(role: Role) -> (&'static str, char, Color32) {
        match role {
            Role::Eco => ("Éco", glyphs::LEAF, ECO_INK()),
            Role::Compromise => ("Compromis", glyphs::BALANCE, COMP_INK()),
            Role::Fast => ("Rapide", glyphs::SPEED, FAST_INK()),
            Role::Variant => ("Variante", glyphs::ROUTE, TEXT2()),
        }
    }

    fn role_colors(role: Role) -> (Color32, Color32) {
        match role {
            Role::Eco => (ECO(), ECO_SOFT()),
            Role::Compromise => (COMP(), COMP_SOFT()),
            Role::Fast => (FAST(), FAST_SOFT()),
            Role::Variant => (TEXT2(), SURFACE2()),
        }
    }

    /// Gain d'une route face au Rapide ; `None` si un des deux coûts est incomplet (jamais un chiffre inventé).
    fn gain(&self, it: &Item) -> Option<f64> {
        match (self.fast_total, it.cost.total_euros) {
            (Some(f), Some(c)) if it.cost.complete => Some(f - c),
            _ => None,
        }
    }

    /// Phrase du copilote pour la route choisie (`updateRouteStory`).
    fn copilot_say(&self) -> Option<Vec<(String, Tone)>> {
        use Tone::{Money, Plain, Strong};
        let it = self.items.get(self.selected)?;
        let minutes = |x: &Item| ((x.route.seconds - self.fast_seconds) / 60.0).round() as i64;
        let say = |t: &str, tone: Tone| (t.to_string(), tone);
        if it.role == Role::Fast {
            let best = self.items.iter().find(|i| i.role == Role::Eco).and_then(|e| Some((self.gain(e)?, minutes(e))));
            return Some(match best {
                Some((g, m)) if g > 0.005 => vec![
                    say("Le ", Plain),
                    say("Rapide", Strong),
                    say(" coûte ", Plain),
                    say(&euros(g), Strong),
                    say(&if m > 0 { format!(" de plus, pour {} de moins.", span(m)) } else { " de plus.".into() }, Plain),
                ],
                _ => vec![say("Le ", Plain), say("Rapide", Strong), say(" sert de référence aux gains des autres routes.", Plain)],
            });
        }
        let article = match it.role {
            Role::Eco => "L'",
            Role::Variant => "La ",
            _ => "Le ",
        };
        let name = Self::role_name(it.role).0;
        Some(match self.gain(it) {
            Some(g) => {
                let m = minutes(it);
                let end = if m > 1 { format!(" pour {} de plus.", span(m)) } else { " sans perdre de temps.".into() };
                vec![
                    say(article, Plain),
                    say(name, Strong),
                    say(" te fait gagner ", Plain),
                    say(&euros(g.max(0.0)), Money),
                    say(&end, Plain),
                ]
            }
            None => vec![say(article, Plain), say(name, Strong), say(" : gain à confirmer, un tarif manque.", Plain)],
        })
    }

    /// Ligne « route » (`routeLine`) : carburant, péage, distance.
    fn route_line(&self) -> Option<String> {
        let it = self.items.get(self.selected)?;
        let toll = match it.cost.toll_euros {
            _ if !it.cost.complete => "péages à confirmer".to_string(),
            Some(t) if t > 0.005 => format!("péage {}", euros(t)),
            _ => "sans péage".to_string(),
        };
        let fuel = it.cost.fuel_euros.map(|f| format!("Carburant {}", euros(f)));
        Some([fuel, Some(toll), Some(format!("{:.0} km", it.route.km))].into_iter().flatten().collect::<Vec<_>>().join(" · "))
    }

    /// Hauteur du panneau replié : phrase, colonnes, note éventuelle, bouton.
    pub(super) fn choice_height(&self) -> f32 {
        let note = self.items.get(self.selected).is_some_and(|i| !i.note.is_empty());
        292.0 + if note { 40.0 } else { 0.0 } + if self.refining { 34.0 } else { 0.0 }
    }

    pub(super) fn choice_panel(&mut self, ui: &mut egui::Ui) {
        let open = self.sheet.screen != Some(Screen::Choice) || self.sheet.snap > 0;
        if open {
            self.choice_list(ui);
        } else {
            self.choice_compact(ui);
        }
    }

    /// « Je cherche mieux… » : la recherche continue pendant que les premières cartes sont déjà utilisables.
    fn refining_line(&mut self, ui: &mut egui::Ui) {
        if !self.refining || self.job.is_none() {
            return;
        }
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 26.0), Sense::hover());
        let p = ui.painter();
        p.text(rect.left_center(), Align2::LEFT_CENTER, "Je cherche encore mieux…", FontId::new(13.0, bold_family()), theme::ACCENT_INK());
        let bar = Rect::from_min_max(
            Pos2::new(rect.left() + 172.0, rect.center().y - 2.0),
            Pos2::new(rect.right() - 62.0, rect.center().y + 2.0),
        );
        p.rect_filled(bar, CornerRadius::same(2), ACCENT_SOFT());
        let t = (ui.input(|i| i.time) * 0.8).fract() as f32;
        let w = bar.width() * 0.35;
        let x = bar.left() + (bar.width() + w) * t - w;
        let run = Rect::from_min_max(Pos2::new(x.max(bar.left()), bar.top()), Pos2::new((x + w).min(bar.right()), bar.bottom()));
        if run.is_positive() {
            p.rect_filled(run, CornerRadius::same(2), ACCENT());
        }
        let stop = Rect::from_min_max(Pos2::new(rect.right() - 56.0, rect.top()), rect.max);
        p.text(stop.right_center(), Align2::RIGHT_CENTER, "Arrêter", FontId::new(13.0, bold_family()), TEXT2());
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        if ui.interact(stop, ui.id().with("stop"), Sense::click()).clicked()
            && let Some(j) = self.job.take()
        {
            j.cancel.store(true, Ordering::Relaxed);
            self.abort.abort();
            self.refining = false;
        }
    }

    fn choice_compact(&mut self, ui: &mut egui::Ui) {
        self.refining_line(ui);
        if let Some(say) = self.copilot_say() {
            let g = ui.painter().layout_job(rich(&say, 14.5, ui.available_width() - 50.0));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::hover());
            self.paint_mascot(ui.painter(), Pos2::new(rect.left() + 20.0, rect.center().y), 32.0);
            ui.painter().galley(Pos2::new(rect.left() + 46.0, rect.center().y - g.size().y / 2.0), g, TEXT2());
        }
        let shown: Vec<usize> = (0..self.items.len()).filter(|&i| !self.items[i].option).take(3).collect();
        let gap = 8.0;
        let w = (ui.available_width() - gap * (shown.len().max(1) - 1) as f32) / shown.len().max(1) as f32;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in shown {
                if self.column_card(ui, i, w).clicked() {
                    self.selected = i;
                }
            }
        });
        if let Some(it) = self.items.get(self.selected).filter(|i| !i.note.is_empty()) {
            let g = ui.painter().layout(it.note.clone(), FontId::new(13.0, bold_family()), TEXT(), ui.available_width() - 8.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::hover());
            ui.painter().galley(Pos2::new(rect.left() + 4.0, rect.center().y - g.size().y / 2.0), g, TEXT());
        }
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click());
        if let Some(line) = self.route_line() {
            ui.painter().text(
                rect.left_center() + Vec2::new(4.0, 0.0),
                Align2::LEFT_CENTER,
                line,
                FontId::new(13.0, bold_family()),
                TEXT2(),
            );
        }
        let right = rect.right_center() - Vec2::new(8.0, 0.0);
        theme::icon(ui.painter(), right, glyphs::CHEVRON, 13.0, theme::ACCENT_INK());
        ui.painter().text(
            right - Vec2::new(11.0, 0.0),
            Align2::RIGHT_CENTER,
            "Détails",
            FontId::new(13.5, bold_family()),
            theme::ACCENT_INK(),
        );
        if resp.clicked() {
            self.sheet.snap = 1;
        }
    }

    /// Colonne de la vue repliée : rôle, durée, gain.
    fn column_card(&self, ui: &mut egui::Ui, i: usize, w: f32) -> egui::Response {
        let it = &self.items[i];
        let (name, _, ink) = Self::role_name(it.role);
        let (edge, soft) = Self::role_colors(it.role);
        let sel = i == self.selected;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 90.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(18), if sel { soft } else { SURFACE() });
        let line = if sel { Stroke::new(2.0, edge) } else { Stroke::new(1.0, LINE()) };
        p.rect_stroke(rect, CornerRadius::same(18), line, StrokeKind::Inside);
        let x = rect.left() + 13.0;
        p.text(Pos2::new(x, rect.top() + 22.0), Align2::LEFT_CENTER, name, FontId::new(14.5, xbold_family()), ink);
        p.text(Pos2::new(x, rect.top() + 46.0), Align2::LEFT_CENTER, duration(it.route.seconds), FontId::new(18.0, xbold_family()), TEXT());
        let (gain, col) = self.gain_text(it);
        p.text(Pos2::new(x, rect.top() + 69.0), Align2::LEFT_CENTER, gain, FontId::new(14.0, xbold_family()), col);
        resp
    }

    fn gain_text(&self, it: &Item) -> (String, Color32) {
        match self.gain(it) {
            _ if it.role == Role::Fast => ("référence".into(), TEXT2()),
            Some(g) if g >= 0.005 => (format!("+{}", euros(g)), ECO_INK()),
            Some(g) => (format!("−{}", euros(-g)), TOLL()),
            None => ("à confirmer".into(), TEXT2()),
        }
    }

    fn choice_list(&mut self, ui: &mut egui::Ui) {
        let n = self.items.iter().filter(|i| !i.option).count();
        ui.horizontal(|ui| {
            ui.label(xbold("Choisis ta route", 25.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if shell::soft_round(ui, glyphs::SETTINGS).on_hover_text("Modifier le trajet").clicked() {
                    self.screen = Screen::Plan;
                }
                ui.label(body(format!("{n} trajet{}", if n > 1 { "s" } else { "" }), 12.0));
            });
        });
        ui.label(body("Gains estimés · carburant + péages", 12.5));
        self.refining_line(ui);
        ui.add_space(4.0);
        for i in 0..self.items.len() {
            if !self.items[i].option && self.list_card(ui, i).clicked() {
                self.selected = i;
            }
        }
        let options: Vec<usize> = (0..self.items.len()).filter(|&i| self.items[i].option).collect();
        // Sans péage sur le Rapide, il n'y a rien à arbitrer. Un péage inconnu reste une raison de chercher.
        let toll_free = self.items.iter().any(|i| i.role == Role::Fast && i.cost.complete && i.cost.toll_euros.is_some_and(|t| t < 0.005));
        let comparable = [Role::Eco, Role::Fast].iter().all(|r| self.items.iter().any(|i| i.role == *r));
        if !options.is_empty() || (comparable && !toll_free && !self.profile.extreme) {
            let empty = options.is_empty();
            self.compromise_card(ui, options.len());
            if self.others_open {
                for i in options {
                    if self.gauge_card(ui, i).clicked() {
                        self.selected = i;
                    }
                }
                let busy = self.refining && self.job.is_some();
                let status = match self.more_msg {
                    _ if busy => "Je compare d'autres compromis…",
                    Some(m) => m,
                    None if empty => "Aucun autre compromis utile vérifié pour le moment.",
                    None => "Coût total = carburant + péages estimés. Les tracés sont distincts.",
                };
                ui.label(body(status, 12.5));
                if !busy && theme::secondary_button(ui, "Chercher d'autres compromis").clicked() {
                    self.start_more(&ui.ctx().clone());
                }
            }
        }
        ui.add_space(6.0);
        if home::menu_row(ui, glyphs::TOLL, "Péages et détail du trajet", &self.route_line().unwrap_or_default()).clicked() {
            self.export_msg = None;
            self.screen = Screen::Detail;
        }
        for e in self.errors.iter().take(2) {
            ui.label(body(e, 12.5));
        }
    }

    /// Rangée de la liste dépliée.
    fn list_card(&self, ui: &mut egui::Ui, i: usize) -> egui::Response {
        let it = &self.items[i];
        let (name, glyph, ink) = Self::role_name(it.role);
        let sel = i == self.selected;
        let w = ui.available_width();
        let free = free_motorway_km(&it.route);
        let free = if free >= 5.0 { format!("Dont {free:.0} km d'autoroute gratuite.") } else { String::new() };
        let info = [it.note.as_str(), free.as_str(), it.sub.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
        let g = ui.painter().layout(info, FontId::new(13.0, FontFamily::Proportional), TEXT2(), w - 62.0 - 14.0);
        let extra = if g.is_empty() { 0.0 } else { g.size().y + 6.0 };
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 92.0 + extra), Sense::click());
        let p = ui.painter();
        if sel || resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(18), if sel { Self::role_colors(it.role).1 } else { SURFACE2() });
        }
        theme::icon(p, Pos2::new(rect.left() + 28.0, rect.top() + 46.0), glyph, 26.0, ink);
        let x = rect.left() + 56.0;
        let title = if it.role == Role::Fast { "Le plus rapide" } else { name };
        p.text(Pos2::new(x, rect.top() + 21.0), Align2::LEFT_CENTER, title, FontId::new(17.0, xbold_family()), ink);
        let t = format!("{} · {:.0} km", duration(it.route.seconds), it.route.km);
        p.text(Pos2::new(x, rect.top() + 45.0), Align2::LEFT_CENTER, t, FontId::new(15.0, bold_family()), TEXT());
        let cost = match (it.cost.complete, it.cost.total_euros, it.cost.toll_euros) {
            (true, Some(c), t) => format!("Total {} · péages {}", euros(c), euros(t.unwrap_or(0.0))),
            _ => "Péages à confirmer".to_string(),
        };
        p.text(Pos2::new(x, rect.top() + 68.0), Align2::LEFT_CENTER, cost, FontId::new(13.5, FontFamily::Proportional), TEXT2());
        p.galley(Pos2::new(x, rect.top() + 82.0), g, TEXT2());
        let right = rect.right() - 12.0;
        let (gain, col) = self.gain_text(it);
        let (gain, small) = if it.role == Role::Fast { ("+0,00 €".to_string(), "référence") } else { (gain, "gain estimé") };
        p.text(Pos2::new(right, rect.top() + 32.0), Align2::RIGHT_CENTER, gain, FontId::new(21.0, xbold_family()), col);
        p.text(Pos2::new(right, rect.top() + 53.0), Align2::RIGHT_CENTER, small, FontId::new(11.5, bold_family()), TEXT2());
        resp
    }

    fn compromise_card(&mut self, ui: &mut egui::Ui, n: usize) {
        ui.add_space(4.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 72.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(18), theme::mix(COMP_SOFT(), SURFACE(), 0.45));
        p.rect_stroke(rect, CornerRadius::same(18), Stroke::new(1.3, theme::mix(COMP(), SURFACE(), 0.35)), StrokeKind::Inside);
        let c = Pos2::new(rect.left() + 34.0, rect.center().y);
        p.circle_filled(c, 20.0, COMP());
        theme::icon(p, c, glyphs::BALANCE, 22.0, Color32::from_rgb(0x14, 0x10, 0x29));
        let x = rect.left() + 66.0;
        let title = match n {
            0 if self.items.iter().any(|i| i.role == Role::Compromise) => "Autres compromis".to_string(),
            0 => "Trouver un compromis".to_string(),
            1 => "1 autre compromis".to_string(),
            _ => format!("{n} autres compromis"),
        };
        p.text(Pos2::new(x, rect.center().y - 11.0), Align2::LEFT_CENTER, title, FontId::new(16.0, xbold_family()), TEXT());
        let sub = "Moins de péages que le Rapide";
        p.text(Pos2::new(x, rect.center().y + 11.0), Align2::LEFT_CENTER, sub, FontId::new(13.0, FontFamily::Proportional), TEXT2());
        let (c, s) = (Pos2::new(rect.right() - 22.0, rect.center().y), Stroke::new(2.0, TEXT2()));
        let d = if self.others_open { -3.0 } else { 3.0 };
        p.line_segment([c + Vec2::new(-6.0, -d), c + Vec2::new(0.0, d)], s);
        p.line_segment([c + Vec2::new(0.0, d), c + Vec2::new(6.0, -d)], s);
        if resp.clicked() {
            self.others_open = !self.others_open;
            // Ouvrir un tiroir vide lance la première recherche, comme dans l'app d'origine.
            if self.others_open && n == 0 && self.rounds == 0 {
                self.start_more(&ui.ctx().clone());
            }
        }
    }

    /// Compromis avec sa part de péage : du vert (sans péage) au rouge (tout le péage du Rapide).
    fn gauge_card(&self, ui: &mut egui::Ui, i: usize) -> egui::Response {
        let it = &self.items[i];
        let sel = i == self.selected;
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 92.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(18), if sel { COMP_SOFT() } else { SURFACE() });
        let line = if sel { Stroke::new(2.0, COMP()) } else { Stroke::new(1.0, LINE()) };
        p.rect_stroke(rect, CornerRadius::same(18), line, StrokeKind::Inside);
        let (x, right) = (rect.left() + 15.0, rect.right() - 15.0);
        p.text(Pos2::new(x, rect.top() + 22.0), Align2::LEFT_CENTER, &it.title, FontId::new(15.0, xbold_family()), COMP_INK());
        let late = ((it.route.seconds - self.fast_seconds) / 60.0).round() as i64;
        let t = format!("{} · +{} face au Rapide", duration(it.route.seconds), span(late.max(0)));
        p.text(Pos2::new(x, rect.top() + 44.0), Align2::LEFT_CENTER, t, FontId::new(13.0, bold_family()), TEXT());
        let toll = it.cost.toll_euros.filter(|_| it.cost.complete);
        let shown = toll.map_or("à confirmer".to_string(), euros);
        p.text(Pos2::new(right, rect.top() + 22.0), Align2::RIGHT_CENTER, shown, FontId::new(17.0, xbold_family()), TEXT());
        p.text(Pos2::new(right, rect.top() + 43.0), Align2::RIGHT_CENTER, "de péage", FontId::new(12.0, bold_family()), TEXT2());
        let bar = Rect::from_min_max(Pos2::new(x, rect.top() + 66.0), Pos2::new(right, rect.top() + 72.0));
        let (a, b) = (theme::mix(ECO(), SURFACE(), 0.65), theme::mix(FAST(), SURFACE(), 0.65));
        let steps = 24;
        for k in 0..steps {
            let part = bar.width() / steps as f32;
            let r = Rect::from_min_size(Pos2::new(bar.left() + part * k as f32, bar.top()), Vec2::new(part + 0.5, bar.height()));
            p.rect_filled(r, 0.0, theme::mix(a, b, k as f32 / steps as f32));
        }
        let full = self.items.iter().find(|i| i.role == Role::Fast).and_then(|f| f.cost.toll_euros).filter(|f| *f > 0.005);
        if let (Some(t), Some(f)) = (toll, full) {
            let c = Pos2::new(bar.left() + bar.width() * (t / f).clamp(0.0, 1.0) as f32, bar.center().y);
            p.circle_filled(c, 9.0, SURFACE());
            p.circle_filled(c, 7.0, COMP());
        }
        resp
    }

    /// Bouton de départ, toujours visible sous la liste.
    pub(super) fn choice_footer(&mut self, ui: &mut egui::Ui) {
        let label = match self.items.get(self.selected).map(|i| i.role) {
            Some(Role::Eco) => "Démarrer en Éco",
            Some(Role::Fast) => "Démarrer en Rapide",
            Some(Role::Variant) => "Démarrer cette variante",
            _ => "Démarrer en Compromis",
        };
        if theme::primary_button(ui, label, !self.items.is_empty()).clicked() {
            self.start_nav();
        }
    }

    /// Rappel du trajet en haut de la carte : les deux lieux, le mode choisi, le crayon.
    pub(super) fn trip_card(&mut self, ctx: &egui::Context, rect: Rect) {
        let at = rect.min + Vec2::new(14.0, 80.0);
        egui::Area::new(egui::Id::new("trip-card")).fixed_pos(at).show(ctx, |ui| {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(rect.width() - 28.0, 78.0), Sense::click());
            let p = ui.painter();
            p.add(theme::card_shadow().as_shape(r, CornerRadius::same(28)));
            p.rect_filled(r, CornerRadius::same(28), SURFACE());
            for (dy, name, hollow) in [(-13.0, &self.from.text, true), (13.0, &self.to.text, false)] {
                let c = Pos2::new(r.left() + 20.0, r.center().y + dy);
                p.circle_filled(c, 4.0, ACCENT());
                if hollow {
                    p.circle_filled(c, 1.8, SURFACE());
                }
                p.text(c + Vec2::new(13.0, 0.0), Align2::LEFT_CENTER, short(name), FontId::new(14.5, bold_family()), TEXT());
            }
            let pen = Rect::from_center_size(Pos2::new(r.right() - 34.0, r.center().y), Vec2::splat(38.0));
            p.rect_filled(pen, CornerRadius::same(14), SURFACE2());
            theme::icon(p, pen.center(), glyphs::EDIT, 18.0, TEXT2());
            if let Some(it) = self.items.get(self.selected) {
                let (name, _, ink) = Self::role_name(it.role);
                let g = p.layout_no_wrap(name.to_string(), FontId::new(12.5, xbold_family()), ink);
                let size = g.size() + Vec2::new(18.0, 9.0);
                let pill = Rect::from_center_size(Pos2::new(pen.left() - 10.0 - size.x / 2.0, r.center().y), size);
                p.rect_filled(pill, CornerRadius::same(11), Self::role_colors(it.role).1);
                p.galley(pill.center() - g.size() / 2.0, g, ink);
            }
            if resp.on_hover_text("Modifier le trajet").clicked() {
                self.screen = Screen::Plan;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_tells_where_to_leave_and_join() {
        let strategy = json!({ "bypasses": [
            { "exit": "Capvern", "entry": "Saint Gaudens", "toll": 5.1 },
            { "exit": "Muret vers Toulouse", "entry": "Muret vers Toulouse", "toll": 1.8 },
        ]});
        let b = bypasses(strategy.as_object());
        let text = note(&[], &b, &Route::default());
        assert_eq!(text, "Sors à Capvern, reprends à Saint Gaudens, puis contourne le péage de Muret : 6,90 € de péage en moins.");
        assert_eq!(note(&[], &[], &Route::default()), "");
    }

    #[test]
    fn note_says_when_the_road_is_the_same() {
        let mut r = Route::default();
        r.plan.cruise = 110.0;
        assert!(note(&[hc_core::selector::SAME_AS_FAST.into()], &[], &r).contains("110 au lieu de 130"));
        r.plan.cruise = hc_core::planner::GENTLE_CRUISE;
        assert!(note(&[hc_core::selector::SAME_AS_FAST.into()], &[], &r).contains("70 au lieu de 80"));
    }
}
