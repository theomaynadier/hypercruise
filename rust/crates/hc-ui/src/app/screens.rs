//! Écrans autour du planificateur : accueil, menu, réglages, bilan et historique.

use super::*;
use crate::store::{self, Saved};

/// Rangée cliquable (titre, sous-titre, chevron) des listes de menu.
fn row(ui: &mut egui::Ui, title: &str, sub: &str) -> egui::Response {
    let h = if sub.is_empty() { 48.0 } else { 58.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(12), SURFACE2);
    }
    let y = if sub.is_empty() { rect.center().y } else { rect.center().y - 9.0 };
    ui.painter().text(Pos2::new(rect.left() + 12.0, y), Align2::LEFT_CENTER, title, FontId::new(16.0, bold_family()), TEXT);
    if !sub.is_empty() {
        ui.painter().text(
            Pos2::new(rect.left() + 12.0, rect.center().y + 11.0),
            Align2::LEFT_CENTER,
            sub,
            FontId::new(12.5, FontFamily::Proportional),
            TEXT2,
        );
    }
    let c = Pos2::new(rect.right() - 16.0, rect.center().y);
    let s = Stroke::new(2.0, TEXT2);
    ui.painter().line_segment([c + Vec2::new(-3.0, -6.0), c + Vec2::new(3.0, 0.0)], s);
    ui.painter().line_segment([c + Vec2::new(3.0, 0.0), c + Vec2::new(-3.0, 6.0)], s);
    resp
}

fn greeting() -> &'static str {
    use chrono::Timelike;
    let h = chrono::Local::now().hour();
    if !(5..22).contains(&h) {
        "Bonne nuit"
    } else if h >= 18 {
        "Bonsoir"
    } else {
        "Bonjour"
    }
}

/// « Ta 306 » : premier segment du nom du véhicule.
fn vehicle_short(name: &str) -> String {
    let n = name.split(" · ").next().unwrap_or("").trim();
    if n.is_empty() { "Ta voiture".into() } else { format!("Ta {n}") }
}

/// Anneau de progression de l'objectif mensuel.
fn ring(ui: &mut egui::Ui, size: f32, fraction: f32, label: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let c = rect.center();
    let r = size / 2.0 - 5.0;
    ui.painter().circle_stroke(c, r, Stroke::new(8.0, ACCENT_SOFT));
    let n = (fraction.clamp(0.0, 1.0) * 64.0).ceil() as usize;
    if n > 0 {
        let pts: Vec<Pos2> = (0..=n)
            .map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + fraction.clamp(0.0, 1.0) * std::f32::consts::TAU * i as f32 / n as f32;
                c + Vec2::new(a.cos(), a.sin()) * r
            })
            .collect();
        ui.painter().add(egui::Shape::line(pts, Stroke::new(8.0, ECO)));
    }
    ui.painter().text(c, Align2::CENTER_CENTER, label, FontId::new(15.0, xbold_family()), TEXT);
}

impl App {
    fn saved_to_place(s: &Saved) -> Place {
        Place { label: s.label.clone(), lat: s.lat, lon: s.lon }
    }

    /// `useDestination` : prépare le planificateur avec cette destination.
    pub(super) fn use_destination(&mut self, s: &Saved) {
        if self.job.is_some() {
            self.error = Some("Attends la fin du calcul.".into());
            return;
        }
        self.items.clear();
        self.to = Endpoint { text: s.label.clone(), place: Some(Self::saved_to_place(s)), ..Endpoint::default() };
        self.map.set_view([s.lat, s.lon], 13.0);
        self.screen = Screen::Plan;
    }

    pub(super) fn home_panel(&mut self, ui: &mut egui::Ui) {
        // En-tête : mascotte, salutation, menu.
        ui.horizontal(|ui| {
            if let Some(m) = &self.mascot {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 23.0, ACCENT_SOFT);
                ui.painter().image(m.id(), rect.shrink(2.0), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(xbold(greeting(), 22.0));
                ui.label(body(vehicle_short(&self.profile.name), 13.0));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::round_button(ui, 40.0, |p, c| icons::list(p, c, 8.0, TEXT)).clicked() {
                    self.screen = Screen::Menu;
                }
            });
        });
        ui.add_space(10.0);
        // Économie du mois et objectif.
        let month = self.store.month_saving();
        let trips = self.store.this_month().len();
        let frac = (month / self.store.goal) as f32;
        let hero = egui::Frame::new().fill(HERO).corner_radius(CornerRadius::same(20)).inner_margin(egui::Margin::same(14));
        let hero_resp = hero
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(RichText::new("ÉCONOMISÉ CE MOIS-CI").size(11.5).color(BANNER_SUB).family(bold_family()));
                        ui.label(RichText::new(euros(month)).size(30.0).color(Color32::WHITE).family(xbold_family()));
                        let t = if trips == 0 {
                            "Compare tes routes pour commencer".to_string()
                        } else {
                            format!("{trips} trajet{} terminé{}", if trips > 1 { "s" } else { "" }, if trips > 1 { "s" } else { "" })
                        };
                        ui.label(RichText::new(t).size(13.0).color(BANNER_SUB));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ring(ui, 64.0, frac, &format!("{:.0} %", (frac * 100.0).clamp(0.0, 100.0)));
                    });
                });
            })
            .response
            .interact(Sense::click());
        if hero_resp.clicked() {
            self.screen = Screen::Bilan;
        }
        ui.add_space(10.0);
        // Recherche.
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::click());
        ui.painter().rect_filled(rect, CornerRadius::same(18), if resp.hovered() { ACCENT_SOFT } else { SURFACE2 });
        icons::search(ui.painter(), rect.left_center() + Vec2::new(26.0, 0.0), 8.0, ACCENT);
        ui.painter().text(
            rect.left_center() + Vec2::new(50.0, 0.0),
            Align2::LEFT_CENTER,
            "Où va-t-on ?",
            FontId::new(17.0, bold_family()),
            TEXT2,
        );
        if resp.clicked() {
            self.screen = Screen::Plan;
        }
        ui.add_space(8.0);
        // Maison / Travail.
        ui.horizontal(|ui| {
            for (key, label, saved) in [("home", "Maison", self.store.home.clone()), ("work", "Travail", self.store.work.clone())] {
                let sub = saved.as_ref().map_or("Ajouter".to_string(), |s| short(&s.label));
                let w = if key == "home" { (ui.available_width() - 8.0) / 2.0 } else { ui.available_width() };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::click());
                let col = if key == "home" { ECO_SOFT } else { COMP_SOFT };
                ui.painter().rect_filled(rect, CornerRadius::same(16), col);
                ui.painter().text(
                    rect.left_center() + Vec2::new(14.0, -9.0),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::new(15.0, bold_family()),
                    TEXT,
                );
                ui.painter().text(
                    rect.left_center() + Vec2::new(14.0, 11.0),
                    Align2::LEFT_CENTER,
                    sub,
                    FontId::new(12.5, FontFamily::Proportional),
                    TEXT2,
                );
                if resp.clicked() {
                    match saved {
                        Some(s) => self.use_destination(&s),
                        None => self.screen = Screen::Settings,
                    }
                }
                resp.on_hover_text("Clic : y aller · Réglages › Mes lieux pour modifier");
                if key == "home" {
                    ui.add_space(8.0);
                }
            }
        });
        if !self.items.is_empty() {
            ui.add_space(8.0);
            if theme::secondary_button(ui, "Reprendre mes routes").clicked() {
                self.screen = Screen::Choice;
            }
        }
        // Récents.
        if !self.store.destinations.is_empty() {
            ui.add_space(10.0);
            ui.label(bold("Récents", 15.0));
            let recents: Vec<Saved> = self.store.destinations.iter().take(4).cloned().collect();
            for s in recents {
                let sub = self
                    .store
                    .completed
                    .iter()
                    .rev()
                    .find(|t| hc_core::geo::distance([t.destination.lat, t.destination.lon], [s.lat, s.lon]) < 200.0 && t.saving_available)
                    .map_or(store::short_date(&s.at), |t| format!("{} · +{}", store::short_date(&t.at), euros(t.saving)));
                if row(ui, &short(&s.label), &sub).clicked() {
                    self.use_destination(&s);
                }
            }
        }
    }

    pub(super) fn menu_panel(&mut self, ui: &mut egui::Ui) {
        if self.header(ui, "Menu", Some(self.profile.name.clone()), true) {
            self.screen = Screen::Home;
            return;
        }
        ui.add_space(6.0);
        let month = euros(self.store.month_saving());
        if row(ui, "Mon véhicule", &self.profile.name.clone()).clicked() {
            self.screen = Screen::Settings;
        }
        if row(ui, "Mon bilan", &format!("{month} économisés ce mois-ci")).clicked() {
            self.screen = Screen::Bilan;
        }
        if row(ui, "Mes trajets terminés", &format!("{} au total", self.store.completed.len())).clicked() {
            self.trips_view = true;
            self.screen = Screen::History;
        }
        if row(ui, "Mes destinations", &format!("{} enregistrées", self.store.destinations.len())).clicked() {
            self.trips_view = false;
            self.screen = Screen::History;
        }
        if row(ui, "Réglages", "Véhicule, préférences, lieux, données").clicked() {
            self.screen = Screen::Settings;
        }
        if row(ui, "À propos", "Hypercruise RS").clicked() {
            self.about_open = !self.about_open;
        }
        if self.about_open {
            ui.add_space(4.0);
            ui.label(body(
                format!(
                    "Hypercruise RS {}\nGPS qui compare Éco, Compromis et Rapide (carburant et péages). Les litres, durées et gains sont des estimations.\nCartes © contributeurs OpenStreetMap, fond OpenFreeMap.",
                    env!("CARGO_PKG_VERSION")
                ),
                13.0,
            ));
        }
    }

    pub(super) fn settings_panel(&mut self, ui: &mut egui::Ui) {
        if self.header(ui, "Réglages", Some("Véhicule, préférences, lieux".into()), true) {
            self.screen = Screen::Home;
            return;
        }
        ui.add_space(6.0);
        let section = |ui: &mut egui::Ui, t: &str| {
            ui.add_space(10.0);
            ui.label(bold(t, 15.0));
            ui.add_space(2.0);
        };
        section(ui, "Mon véhicule");
        let p = &mut self.profile;
        ui.add(egui::TextEdit::singleline(&mut p.name).desired_width(ui.available_width()));
        egui::Grid::new("veh").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
            ui.label(body("Consommation à 75 km/h (L/100)", 14.0));
            ui.add(egui::DragValue::new(&mut p.base).speed(0.05).range(1.0..=30.0));
            ui.end_row();
            ui.label(body("Prix du carburant (€/L)", 14.0));
            ui.add(egui::DragValue::new(&mut p.price).speed(0.01).range(0.3..=6.0));
            ui.end_row();
            ui.label(body("Masse du trajet (kg)", 14.0));
            ui.add(egui::DragValue::new(&mut p.mass).speed(10.0).range(300.0..=6000.0));
            ui.end_row();
            ui.label(body("Masse de référence (kg)", 14.0));
            ui.add(egui::DragValue::new(&mut p.calibration_mass).speed(10.0).range(300.0..=6000.0));
            ui.end_row();
        });
        ui.label(body("Classe de péage", 14.0));
        ui.horizontal(|ui| {
            for c in 1..=5 {
                if theme::chip(ui, &c.to_string(), p.toll_class as i32 == c).clicked() {
                    p.toll_class = f64::from(c);
                }
            }
        });
        section(ui, "Préférences de route");
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            for (label, flag) in [
                ("Sans péage", &mut p.no_tolls),
                ("Sans autoroute", &mut p.no_highways),
                ("Gros axes", &mut p.force_main_axes),
                ("Extremiling", &mut p.extreme),
                ("Voix", &mut p.voice),
                ("Cap en haut", &mut p.heading_up),
            ] {
                if theme::chip(ui, label, *flag).clicked() {
                    *flag = !*flag;
                }
            }
        });
        section(ui, "Mes lieux");
        let dest = self.to.place.clone();
        for (key, label) in [("home", "Maison"), ("work", "Travail")] {
            let cur = if key == "home" { self.store.home.clone() } else { self.store.work.clone() };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold(label, 15.0));
                    ui.label(body(cur.as_ref().map_or("Non défini".to_string(), |s| short(&s.label)), 12.5));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if cur.is_some() && theme::secondary_button(ui, "Retirer").clicked() {
                        if key == "home" {
                            self.store.home = None;
                        } else {
                            self.store.work = None;
                        }
                        self.store.save();
                    }
                    if let Some(d) = &dest
                        && theme::secondary_button(ui, "Destination actuelle").clicked()
                    {
                        let s = Saved { label: d.label.clone(), lat: d.lat, lon: d.lon, at: String::new() };
                        if key == "home" {
                            self.store.home = Some(s);
                        } else {
                            self.store.work = Some(s);
                        }
                        self.store.save();
                    }
                });
            });
        }
        if dest.is_none() {
            ui.label(body("Choisis d'abord une destination dans le planificateur pour l'enregistrer ici.", 12.5));
        }
        section(ui, "Cartes de routage");
        let dir = segments_dir();
        let n = std::fs::read_dir(&dir)
            .map(|d| d.filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|x| x == "rd5")).count())
            .unwrap_or(0);
        ui.label(body(
            if n > 0 {
                format!("{n} tuile(s) RD5 installée(s)")
            } else {
                "Aucune tuile RD5 : le calcul d'itinéraire est impossible.".to_string()
            },
            13.5,
        ));
        ui.label(body(dir.display().to_string(), 11.5));
    }

    pub(super) fn bilan_panel(&mut self, ui: &mut egui::Ui) {
        if self.header(ui, "Mon bilan", Some(self.profile.name.clone()), true) {
            self.screen = Screen::Home;
            return;
        }
        ui.add_space(8.0);
        let month = self.store.month_saving();
        let trips = self.store.this_month().len();
        let goal = self.store.goal;
        egui::Frame::new().fill(HERO).corner_radius(CornerRadius::same(20)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("ÉCONOMISÉ CE MOIS-CI").size(11.5).color(BANNER_SUB).family(bold_family()));
            ui.label(RichText::new(euros(month)).size(32.0).color(Color32::WHITE).family(xbold_family()));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(5), Color32::from_white_alpha(40));
            let f = (month / goal).clamp(0.0, 1.0) as f32;
            ui.painter().rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width() * f, rect.height())), CornerRadius::same(5), ECO);
            ui.label(
                RichText::new(format!(
                    "{} / {:.0} € · {trips} trajet{} ce mois-ci",
                    euros(month).replace(" €", ""),
                    goal,
                    if trips > 1 { "s" } else { "" }
                ))
                .size(13.0)
                .color(BANNER_SUB),
            );
        });
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(body("Objectif mensuel (€)", 14.0));
            let mut g = self.store.goal;
            if ui.add(egui::DragValue::new(&mut g).speed(1.0).range(1.0..=2000.0)).changed() {
                self.store.goal = g;
                self.store.save();
            }
        });
        // Semaines.
        ui.add_space(8.0);
        ui.label(bold("Par semaine", 15.0));
        let weeks = self.store.weeks();
        let max = weeks.iter().copied().fold(1.0_f64, f64::max);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 70.0), Sense::hover());
        let bw = rect.width() / 5.0;
        for (i, w) in weeks.iter().enumerate() {
            let h = ((w / max) as f32 * 44.0).max(3.0);
            let x = rect.left() + bw * i as f32 + bw * 0.2;
            ui.painter().rect_filled(
                Rect::from_min_max(Pos2::new(x, rect.top() + 48.0 - h), Pos2::new(x + bw * 0.6, rect.top() + 48.0)),
                CornerRadius::same(5),
                if *w > 0.0 { ECO } else { SURFACE2 },
            );
            ui.painter().text(
                Pos2::new(x + bw * 0.3, rect.top() + 60.0),
                Align2::CENTER_CENTER,
                format!("S{}", i + 1),
                FontId::new(11.5, FontFamily::Proportional),
                TEXT2,
            );
        }
        // Badges.
        ui.add_space(6.0);
        ui.label(bold("Badges", 15.0));
        let km = self.store.total_km();
        let n = self.store.completed.len();
        ui.horizontal_wrapped(|ui| {
            for (title, sub, earned) in
                [("Premier trajet", "1 trajet terminé", n >= 1), ("100 km", "parcourus", km >= 100.0), ("10 trajets", "terminés", n >= 10)]
            {
                let (rect, _) = ui.allocate_exact_size(Vec2::new((ui.available_width() / 3.0 - 6.0).max(90.0), 64.0), Sense::hover());
                ui.painter().rect_filled(rect, CornerRadius::same(14), if earned { ECO_SOFT } else { SURFACE2 });
                let col = if earned { ECO_INK } else { TEXT2 };
                ui.painter().text(rect.center() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, title, FontId::new(14.0, bold_family()), col);
                ui.painter().text(
                    rect.center() + Vec2::new(0.0, 11.0),
                    Align2::CENTER_CENTER,
                    sub,
                    FontId::new(11.5, FontFamily::Proportional),
                    col,
                );
            }
        });
        ui.add_space(6.0);
        ui.label(body(
            format!("{:.0} km parcourus · {n} trajet{} terminé{}", km, if n > 1 { "s" } else { "" }, if n > 1 { "s" } else { "" }),
            13.0,
        ));
        if row(ui, "Mes trajets terminés", "").clicked() {
            self.trips_view = true;
            self.screen = Screen::History;
        }
    }

    pub(super) fn history_panel(&mut self, ui: &mut egui::Ui) {
        let title = if self.trips_view { "Mes trajets terminés" } else { "Mes destinations" };
        if self.header(ui, title, None, true) {
            self.screen = Screen::Menu;
            return;
        }
        ui.add_space(8.0);
        if self.trips_view {
            if self.store.completed.is_empty() {
                ui.label(xbold("Ton premier trajet t'attend", 16.0));
                ui.label(body("Les trajets guidés jusqu'à l'arrivée apparaîtront ici.", 13.5));
            }
            let list: Vec<store::Trip> = self.store.completed.iter().rev().cloned().collect();
            for t in list {
                let sub = format!(
                    "{} · {:.1} km · {}",
                    store::short_date(&t.at),
                    t.km,
                    if t.saving_available { format!("{} estimés", euros(t.saving)) } else { "gain à confirmer".into() }
                );
                if row(ui, &short(&t.label), &sub).clicked() {
                    self.use_destination(&t.destination.clone());
                }
            }
        } else {
            if self.store.destinations.is_empty() {
                ui.label(xbold("On part où ?", 16.0));
                ui.label(body("Tes destinations apparaîtront après une comparaison.", 13.5));
            }
            let list = self.store.destinations.clone();
            for s in list {
                if row(ui, &short(&s.label), "Choisir cette destination").clicked() {
                    self.use_destination(&s);
                }
            }
        }
    }
}
