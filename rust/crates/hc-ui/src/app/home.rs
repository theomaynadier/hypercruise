//! Accueil et menu, à l'image de l'app d'origine.

use super::*;
use crate::glyphs;
use crate::store::{Saved, Trip};
use chrono::{Datelike, Local};

pub(super) const MONTHS: [&str; 12] =
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];

fn greeting() -> &'static str {
    use chrono::Timelike;
    match Local::now().hour() {
        5..=17 => "Bonjour",
        18..=21 => "Bonsoir",
        _ => "Bonne nuit",
    }
}

/// « Ta Peugeot 306 » : premier segment du nom du véhicule.
fn vehicle_short(name: &str) -> String {
    let n = name.split(" · ").next().unwrap_or("").trim();
    if n.is_empty() { "Ta voiture".into() } else { format!("Ta {n}") }
}

/// « aujourd'hui », « hier », « il y a 3 jours », puis la date.
pub(super) fn ago(at: &str) -> String {
    let Ok(d) = chrono::DateTime::parse_from_rfc3339(at) else { return String::new() };
    match (Local::now().date_naive() - d.with_timezone(&Local).date_naive()).num_days() {
        ..=0 => "aujourd'hui".into(),
        1 => "hier".into(),
        n @ 2..=30 => format!("il y a {n} jours"),
        _ => store::short_date(at),
    }
}

/// Anneau de l'objectif mensuel.
fn ring(p: &egui::Painter, c: Pos2, r: f32, fraction: f32) {
    let stroke = 6.0;
    p.circle_stroke(c, r, Stroke::new(stroke, LINE()));
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        let n = (f * 64.0).ceil() as usize;
        let at = |i: usize| {
            let a = -std::f32::consts::FRAC_PI_2 + f * std::f32::consts::TAU * i as f32 / n as f32;
            c + Vec2::new(a.cos(), a.sin()) * r
        };
        p.add(egui::Shape::line((0..=n).map(at).collect(), Stroke::new(stroke, ECO())));
        p.circle_filled(at(0), stroke / 2.0, ECO());
        p.circle_filled(at(n), stroke / 2.0, ECO());
    }
    p.text(c, Align2::CENTER_CENTER, format!("{} %", (f * 100.0).round()), FontId::new(12.5, xbold_family()), TEXT());
}

/// Pastille de gain d'un trajet : montant en vert, ou « à confirmer » si l'estimation était incomplète.
pub(super) fn gain_pill(p: &egui::Painter, right: Pos2, trip: &Trip) {
    if !trip.saving_available {
        p.text(right - Vec2::new(8.0, 0.0), Align2::RIGHT_CENTER, "à confirmer", FontId::new(12.5, bold_family()), TEXT2());
        return;
    }
    let sign = if trip.saving >= 0.0 { "+" } else { "" };
    let g = p.layout_no_wrap(format!("{sign}{}", euros(trip.saving)), FontId::new(14.5, xbold_family()), ECO_INK());
    let r = Rect::from_min_max(right - Vec2::new(g.size().x + 20.0, 13.0), right + Vec2::new(0.0, 13.0));
    p.rect_filled(r, CornerRadius::same(13), ECO_SOFT());
    p.galley(r.center() - g.size() / 2.0, g, ECO_INK());
}

/// Rangée de lieu : rond de couleur, nom, date et gain.
pub(super) fn place_row(ui: &mut egui::Ui, index: usize, title: &str, sub: &str, trip: Option<&Trip>, line: bool) -> egui::Response {
    const PINS: [[u8; 3]; 5] = [[0xEC, 0x48, 0x99], [0x14, 0xB8, 0xA6], [0xF2, 0x6B, 0x4E], [0x0E, 0xA5, 0xE9], [0x8B, 0x5C, 0xF6]];
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 58.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(14), SURFACE2());
    }
    let [r, g, b] = PINS[index % PINS.len()];
    let c = Pos2::new(rect.left() + 21.0, rect.center().y);
    p.circle_filled(c, 20.0, Color32::from_rgb(r, g, b));
    theme::icon(p, c, glyphs::PIN, 19.0, Color32::WHITE);
    let x = rect.left() + 52.0;
    let y = if sub.is_empty() { 0.0 } else { 9.0 };
    p.text(Pos2::new(x, rect.center().y - y), Align2::LEFT_CENTER, title, FontId::new(15.5, bold_family()), TEXT());
    p.text(Pos2::new(x, rect.center().y + 10.0), Align2::LEFT_CENTER, sub, FontId::new(12.5, FontFamily::Proportional), TEXT2());
    if let Some(t) = trip {
        gain_pill(p, Pos2::new(rect.right() - 2.0, rect.center().y), t);
    }
    if line {
        p.hline(x..=rect.right(), rect.bottom() + 1.0, Stroke::new(1.0, LINE()));
    }
    resp
}

/// Rangée de menu : pictogramme, titre, sous-titre, chevron.
pub(crate) fn menu_row(ui: &mut egui::Ui, glyph: char, title: &str, sub: &str) -> egui::Response {
    menu_row_tinted(ui, glyph, TEXT2(), title, sub)
}

/// La même, avec un pictogramme de couleur.
pub(super) fn menu_row_tinted(ui: &mut egui::Ui, glyph: char, tint: Color32, title: &str, sub: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::click());
    let p = ui.painter();
    if resp.hovered() {
        p.rect_filled(rect, CornerRadius::same(14), SURFACE2());
    }
    theme::icon(p, Pos2::new(rect.left() + 23.0, rect.center().y), glyph, 23.0, tint);
    let x = rect.left() + 50.0;
    let y = if sub.is_empty() { 0.0 } else { 9.0 };
    p.text(Pos2::new(x, rect.center().y - y), Align2::LEFT_CENTER, title, FontId::new(15.5, bold_family()), TEXT());
    p.text(Pos2::new(x, rect.center().y + 10.0), Align2::LEFT_CENTER, sub, FontId::new(12.5, FontFamily::Proportional), TEXT2());
    theme::icon(p, Pos2::new(rect.right() - 18.0, rect.center().y), glyphs::CHEVRON, 15.0, TEXT2());
    p.hline(rect.x_range(), rect.bottom() + 1.0, Stroke::new(1.0, LINE()));
    resp
}

/// Premier et second morceau d'une adresse : « Bayonne · Centre » → (« Bayonne », « Centre »).
fn split_label(s: &str) -> (String, String) {
    let mut parts = s.splitn(2, [',', '·']).map(str::trim);
    (short(parts.next().unwrap_or("")), parts.next().map(short).unwrap_or_default())
}

impl App {
    pub(super) fn home_panel(&mut self, ui: &mut egui::Ui) {
        let month = self.store.month_saving();
        let frac = (month / self.store.goal) as f32;
        let name = MONTHS[Local::now().month0() as usize];
        let reduced = self.sheet.screen == Some(Screen::Home) && self.sheet.snap == 0;
        if !reduced {
            self.home_greeting(ui, month, frac, name);
        }
        if self.updater.available.is_some() && !self.updater.hidden && !reduced {
            self.update_card(ui);
        }
        self.search_bar(ui);
        if reduced {
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(euros(month)).size(13.5).color(ECO_INK()).family(xbold_family()));
                ui.label(body(format!("économisés en {name}"), 13.5));
            });
            return;
        }
        ui.add_space(4.0);
        self.home_places(ui);
        if !self.items.is_empty() {
            ui.add_space(8.0);
            if menu_row(ui, glyphs::ROUTE, "Reprendre mes routes", &format!("Vers {}", short(&self.to.text))).clicked() {
                self.screen = Screen::Choice;
            }
        }
        if !self.store.destinations.is_empty() {
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(bold("Récents", 15.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let t = RichText::new("Tout voir").size(13.5).color(theme::ACCENT_INK()).family(bold_family());
                    if ui.add(egui::Label::new(t).sense(Sense::click())).clicked() {
                        self.trips_view = false;
                        self.screen = Screen::History;
                    }
                });
            });
            let recents: Vec<Saved> = self.store.destinations.iter().take(3).cloned().collect();
            let n = recents.len();
            for (i, s) in recents.iter().enumerate() {
                let trip = self.store.last_trip_to(s.lat, s.lon).cloned();
                let (title, rest) = split_label(&s.label);
                let when = ago(trip.as_ref().map_or(&s.at, |t| &t.at));
                let sub = [when, rest].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                if place_row(ui, i, &title, &sub, trip.as_ref(), i + 1 < n).clicked() {
                    self.use_destination(s);
                }
            }
        }
        ui.add_space(10.0);
        self.month_card(ui, month, frac, name);
    }

    /// « Bonsoir », la phrase du mois et l'anneau de l'objectif.
    fn home_greeting(&mut self, ui: &mut egui::Ui, month: f64, frac: f32, name: &str) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 88.0), Sense::hover());
        let p = ui.painter();
        p.text(rect.min + Vec2::new(2.0, 4.0), Align2::LEFT_TOP, greeting(), FontId::new(28.0, xbold_family()), TEXT());
        let font = FontId::new(14.5, FontFamily::Proportional);
        let car = vehicle_short(&self.profile.name);
        let first = if month > 0.005 { format!("{car} a déjà économisé") } else { format!("{car} est prête.") };
        p.text(rect.min + Vec2::new(2.0, 42.0), Align2::LEFT_TOP, first, font.clone(), TEXT2());
        let y = rect.top() + 72.0;
        if month > 0.005 {
            let g = p.layout_no_wrap(euros(month), FontId::new(14.5, xbold_family()), ECO_INK());
            let pill = Rect::from_min_size(Pos2::new(rect.left(), y - 11.0), g.size() + Vec2::new(16.0, 4.0));
            p.rect_filled(pill, CornerRadius::same(11), ECO_SOFT());
            p.galley(pill.center() - g.size() / 2.0, g, ECO_INK());
            p.text(Pos2::new(pill.right() + 5.0, pill.center().y), Align2::LEFT_CENTER, format!("en {name}."), font, TEXT2());
        } else {
            p.text(Pos2::new(rect.left() + 2.0, y), Align2::LEFT_CENTER, "Compare tes routes pour commencer.", font, TEXT2());
        }
        let c = Pos2::new(rect.right() - 28.0, rect.top() + 44.0);
        ring(p, c, 23.0, frac);
        if ui.interact(Rect::from_center_size(c, Vec2::splat(56.0)), ui.id().with("goal"), Sense::click()).clicked() {
            self.screen = Screen::Bilan;
        }
    }

    /// « Où va-t-on ? » : la barre ouvre la recherche, la carte pliée pose un repère.
    fn search_bar(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 60.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(20), if resp.hovered() { ACCENT_SOFT() } else { pick(Color32::WHITE, SURFACE2()) });
        p.rect_stroke(rect, CornerRadius::same(20), Stroke::new(1.2, theme::mix(ACCENT(), SURFACE(), 0.62)), StrokeKind::Inside);
        let tile = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(44.0));
        p.rect_filled(tile.translate(Vec2::new(0.0, 3.0)), CornerRadius::same(14), theme::mix(ACCENT(), SURFACE(), 0.72));
        p.rect_filled(tile, CornerRadius::same(14), ACCENT());
        theme::icon(p, tile.center(), glyphs::SEARCH, 23.0, Color32::WHITE);
        p.text(
            Pos2::new(tile.right() + 13.0, rect.center().y),
            Align2::LEFT_CENTER,
            "Où va-t-on ?",
            FontId::new(18.0, xbold_family()),
            TEXT(),
        );
        let map = Rect::from_center_size(Pos2::new(rect.right() - 30.0, rect.center().y), Vec2::splat(44.0));
        theme::icon(p, map.center(), glyphs::MAP2D, 21.0, TEXT2());
        if ui.interact(map, ui.id().with("search-map"), Sense::click()).on_hover_text("Choisir sur la carte").clicked() {
            self.pin_for = Some(Which::To);
            self.screen = Screen::Plan;
        } else if resp.clicked() {
            self.to = Endpoint::default();
            self.plan_entered = false;
            self.screen = Screen::Plan;
        }
    }

    fn home_places(&mut self, ui: &mut egui::Ui) {
        let w = (ui.available_width() - 10.0) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (key, label, glyph, color, saved) in [
                ("home", "Maison", glyphs::HOME, HOME_PLACE(), self.store.home.clone()),
                ("work", "Travail", glyphs::WORK, WORK_PLACE(), self.store.work.clone()),
            ] {
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 118.0), Sense::click());
                let p = ui.painter();
                let round = CornerRadius::same(20);
                let tint = theme::mix(SURFACE(), color, if resp.hovered() { 0.24 } else { 0.14 });
                if saved.is_some() {
                    p.rect_filled(rect, round, tint);
                    p.rect_stroke(rect, round, Stroke::new(1.0, theme::mix(tint, TEXT(), 0.05)), StrokeKind::Inside);
                } else {
                    p.rect_stroke(rect, round, Stroke::new(1.5, LINE()), StrokeKind::Inside);
                }
                let tile = Rect::from_min_size(rect.min + Vec2::splat(14.0), Vec2::splat(42.0));
                p.rect_filled(tile.translate(Vec2::new(0.0, 3.0)), CornerRadius::same(13), theme::mix(tint, color, 0.3));
                p.rect_filled(tile, CornerRadius::same(13), color);
                theme::icon(p, tile.center(), glyph, 22.0, Color32::WHITE);
                let x = rect.left() + 14.0;
                p.text(Pos2::new(x, rect.bottom() - 40.0), Align2::LEFT_CENTER, label, FontId::new(16.0, xbold_family()), TEXT());
                let (sub, col) =
                    saved.as_ref().map_or(("Ajouter".to_string(), theme::ACCENT_INK()), |s| (split_label(&s.label).0, TEXT2()));
                p.text(Pos2::new(x, rect.bottom() - 20.0), Align2::LEFT_CENTER, sub, FontId::new(12.5, bold_family()), col);
                if resp.clicked() {
                    if let Some(s) = saved {
                        self.use_destination(&s);
                    } else {
                        // Pas encore d'adresse : on la demande tout de suite, sans passer par les Réglages.
                        self.assign = Some(key);
                        self.to = Endpoint::default();
                        self.plan_entered = false;
                        self.screen = Screen::Plan;
                    }
                }
            }
        });
    }

    /// Carte violette du mois : total, semaines, objectif.
    fn month_card(&mut self, ui: &mut egui::Ui, month: f64, frac: f32, name: &str) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 110.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(22), HERO());
        let x = rect.left() + 16.0;
        let small = FontId::new(12.5, bold_family());
        let title: String = name.chars().take(1).flat_map(char::to_uppercase).chain(name.chars().skip(1)).collect();
        p.text(Pos2::new(x, rect.top() + 24.0), Align2::LEFT_CENTER, title, small.clone(), HERO_SUB());
        p.text(Pos2::new(x, rect.top() + 51.0), Align2::LEFT_CENTER, euros(month), FontId::new(33.0, xbold_family()), HERO_MONEY);
        let goal = format!("{} % de ton objectif de {:.0} €", (frac * 100.0).max(0.0).round(), self.store.goal);
        p.text(Pos2::new(x, rect.bottom() - 22.0), Align2::LEFT_CENTER, goal, small, HERO_SUB());
        let weeks = self.store.weeks(0);
        let max = weeks.iter().copied().fold(0.01_f64, f64::max);
        for (i, w) in weeks.iter().enumerate() {
            let left = rect.right() - 16.0 - (5 - i) as f32 * 18.0 + 6.0;
            let h = if *w > 0.0 { ((w / max) as f32 * 50.0).max(6.0) } else { 4.0 };
            let bar = Rect::from_min_max(Pos2::new(left, rect.top() + 68.0 - h), Pos2::new(left + 12.0, rect.top() + 68.0));
            p.rect_filled(bar, CornerRadius::same(4), if *w > 0.0 { HERO_MONEY } else { Color32::from_white_alpha(46) });
        }
        if resp.clicked() {
            self.screen = Screen::Bilan;
        }
    }

    pub(super) fn menu_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 22.0, ACCENT());
            self.paint_mascot(ui.painter(), r.center(), 30.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(xbold("Hypercruise", 19.0));
                ui.label(body(&self.profile.name, 12.5));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if shell::soft_round(ui, glyphs::CLOSE).clicked() {
                    self.screen = Screen::Home;
                }
            });
        });
        ui.add_space(6.0);
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 80.0), Sense::click());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(20), HERO());
        let x = rect.left() + 18.0;
        let name = MONTHS[Local::now().month0() as usize];
        let title = format!("Économisé en {name}");
        p.text(Pos2::new(x, rect.top() + 24.0), Align2::LEFT_CENTER, title, FontId::new(13.5, bold_family()), HERO_SUB());
        let money = euros(self.store.month_saving());
        p.text(Pos2::new(x, rect.top() + 51.0), Align2::LEFT_CENTER, money, FontId::new(29.0, xbold_family()), HERO_MONEY);
        theme::icon(p, Pos2::new(rect.right() - 24.0, rect.center().y), glyphs::CHEVRON, 15.0, HERO_SUB());
        if resp.clicked() {
            self.screen = Screen::Bilan;
        }
        ui.add_space(4.0);
        if menu_row(ui, glyphs::ROUTE, "Planifier un trajet", "").clicked() {
            self.plan_entered = false;
            self.screen = Screen::Plan;
        }
        let lv = hc_core::rewards::level(self.store.completed.len());
        if menu_row(ui, glyphs::LEAF, "Mon éclair", &format!("Niveau {} · {}", lv.level, lv.title)).clicked() {
            self.screen = Screen::Garage;
        }
        if menu_row(ui, glyphs::HISTORY, "Mes destinations", "").clicked() {
            self.trips_view = false;
            self.screen = Screen::History;
        }
        let car = format!("{} · {} L", self.profile.name, self.profile.base.to_string().replace('.', ","));
        let vehicle = menu_row(ui, glyphs::CAR, "Mon véhicule", &car).clicked();
        if menu_row(ui, glyphs::SETTINGS, "Réglages", "").clicked() || vehicle {
            self.screen = Screen::Settings;
        }
        if menu_row(ui, glyphs::FLAG, "Mes trajets terminés", "").clicked() {
            self.trips_view = true;
            self.screen = Screen::History;
        }
        if menu_row(ui, glyphs::INFO, "Le moteur et les estimations", "").clicked() {
            self.about_open = !self.about_open;
        }
        if self.about_open {
            ui.add_space(4.0);
            ui.label(body(
                "Trois routes comparées sur ton appareil : carburant simulé pour ta voiture, péages lus dans les grilles \
                 officielles. Litres, durées et gains sont des estimations, pas des mesures.\n\
                 Cartes © contributeurs OpenStreetMap, fond OpenFreeMap.",
                13.0,
            ));
        }
        ui.add_space(8.0);
        ui.vertical_centered(|ui| ui.label(body(format!("Hypercruise {} · calcul local", env!("CARGO_PKG_VERSION")), 12.0)));
    }
}
