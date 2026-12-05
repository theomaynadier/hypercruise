//! Écrans autour du planificateur : accueil, menu, réglages, bilan et historique.

use super::*;
use crate::store::{self, Saved};

/// Rangée cliquable (titre, sous-titre, chevron) des listes de menu.
fn row(ui: &mut egui::Ui, title: &str, sub: &str) -> egui::Response {
    let h = if sub.is_empty() { 48.0 } else { 58.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(12), SURFACE2());
    }
    let y = if sub.is_empty() { rect.center().y } else { rect.center().y - 9.0 };
    ui.painter().text(Pos2::new(rect.left() + 12.0, y), Align2::LEFT_CENTER, title, FontId::new(16.0, bold_family()), TEXT());
    if !sub.is_empty() {
        ui.painter().text(
            Pos2::new(rect.left() + 12.0, rect.center().y + 11.0),
            Align2::LEFT_CENTER,
            sub,
            FontId::new(12.5, FontFamily::Proportional),
            TEXT2(),
        );
    }
    let c = Pos2::new(rect.right() - 16.0, rect.center().y);
    let s = Stroke::new(2.0, TEXT2());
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
    ui.painter().circle_stroke(c, r, Stroke::new(8.0, ACCENT_SOFT()));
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
    ui.painter().text(c, Align2::CENTER_CENTER, label, FontId::new(15.0, xbold_family()), TEXT());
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
        self.to = Endpoint::with_place(Self::saved_to_place(s));
        self.map.set_view([s.lat, s.lon], 13.0);
        self.screen = Screen::Plan;
    }

    /// Nouvelle version disponible : notes, bouton d'installation, avancement.
    pub(super) fn update_card(&mut self, ui: &mut egui::Ui) {
        use crate::update::Install;
        let Some(rel) = self.updater.available.clone() else { return };
        ui.add_space(6.0);
        egui::Frame::new().fill(ECO_SOFT()).corner_radius(CornerRadius::same(14)).inner_margin(egui::Margin::symmetric(12, 10)).show(
            ui,
            |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new(format!("Version {} disponible", rel.version)).size(15.0).color(ECO_INK).family(bold_family()));
                // Notes : les « Changements » seulement (pas les instructions d'installation), sans balisage Markdown.
                let notes: String = rel
                    .notes
                    .lines()
                    .take_while(|l| !l.starts_with("## Installation"))
                    .filter(|l| l.trim_start().starts_with("- "))
                    .take(4)
                    .map(|l| l.replace("**", "").replace('`', ""))
                    .collect::<Vec<_>>()
                    .join("\n");
                if !notes.is_empty() {
                    ui.label(body(notes, 12.5));
                }
                match self.updater.install.clone() {
                    Install::Running(done, total) => {
                        let frac = total.map_or(0.0, |t| done as f32 / t.max(1) as f32);
                        ui.add(egui::ProgressBar::new(frac).show_percentage());
                        ui.label(body("Téléchargement…", 12.5));
                    }
                    Install::Launched => {
                        ui.label(body("Installeur Android ouvert : valide l'installation.", 12.5));
                    }
                    st => {
                        if let Install::Failed(e) = &st {
                            ui.label(RichText::new(e).color(DANGER).size(12.5));
                        }
                        ui.horizontal(|ui| {
                            if theme::chip(ui, if crate::platform::installer().is_some() { "Installer" } else { "Télécharger" }, true)
                                .clicked()
                            {
                                self.updater.install(ui.ctx());
                            }
                            if theme::chip(ui, "Page de la release", false).clicked() {
                                self.updater.open_page(ui.ctx());
                            }
                            if self.updater.banner().is_some() && theme::chip(ui, "Plus tard", false).clicked() {
                                self.updater.hidden = true;
                            }
                        });
                    }
                }
            },
        );
    }

    pub(super) fn home_panel(&mut self, ui: &mut egui::Ui) {
        // En-tête : mascotte, salutation, menu.
        ui.horizontal(|ui| {
            if let Some(m) = &self.mascot {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 23.0, ACCENT_SOFT());
                ui.painter().image(m.id(), rect.shrink(2.0), Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(xbold(greeting(), 22.0));
                ui.label(body(vehicle_short(&self.profile.name), 13.0));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if theme::round_button(ui, 44.0, |p, c| icons::list(p, c, 8.0, TEXT())).clicked() {
                    self.screen = Screen::Menu;
                }
            });
        });
        if self.updater.available.is_some() && !self.updater.hidden {
            self.update_card(ui);
        }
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
                        ui.label(RichText::new("ÉCONOMISÉ CE MOIS-CI").size(12.5).color(BANNER_SUB).family(bold_family()));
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
        ui.painter().rect_filled(rect, CornerRadius::same(18), if resp.hovered() { ACCENT_SOFT() } else { SURFACE2() });
        icons::search(ui.painter(), rect.left_center() + Vec2::new(26.0, 0.0), 8.0, ACCENT);
        ui.painter().text(
            rect.left_center() + Vec2::new(50.0, 0.0),
            Align2::LEFT_CENTER,
            "Où va-t-on ?",
            FontId::new(17.0, bold_family()),
            TEXT2(),
        );
        if resp.clicked() {
            self.screen = Screen::Plan;
        }
        ui.add_space(8.0);
        // Maison / Travail.
        ui.horizontal(|ui| {
            for (key, label, saved) in [("home", "Maison", self.store.home.clone()), ("work", "Travail", self.store.work.clone())] {
                let sub = saved.as_ref().map_or("Définir l'adresse".to_string(), |s| short(&s.label));
                let w = if key == "home" { (ui.available_width() - 8.0) / 2.0 } else { ui.available_width() };
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 56.0), Sense::click());
                let col = if key == "home" { ECO_SOFT() } else { COMP_SOFT() };
                ui.painter().rect_filled(rect, CornerRadius::same(16), col);
                ui.painter().text(
                    rect.left_center() + Vec2::new(14.0, -9.0),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::new(15.0, bold_family()),
                    TEXT(),
                );
                ui.painter().text(
                    rect.left_center() + Vec2::new(14.0, 11.0),
                    Align2::LEFT_CENTER,
                    sub,
                    FontId::new(12.5, FontFamily::Proportional),
                    TEXT2(),
                );
                if resp.clicked() {
                    match saved {
                        Some(s) => self.use_destination(&s),
                        None => {
                            // Pas encore d'adresse : on la demande tout de suite, sans passer par les Réglages.
                            self.assign = Some(key);
                            self.to = Endpoint::default();
                            self.plan_entered = false;
                            self.screen = Screen::Plan;
                        }
                    }
                }
                resp.on_hover_text("Toucher : y aller · Réglages › Mes lieux pour modifier");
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
        if p.voice && theme::secondary_button(ui, "Tester la voix").clicked() {
            crate::platform::play("preview");
        }
        section(ui, "Apparence");
        ui.horizontal(|ui| {
            for (label, v) in [("Auto", Appearance::Auto), ("Jour", Appearance::Light), ("Nuit", Appearance::Dark)] {
                if theme::chip(ui, label, self.store.appearance == v).clicked() {
                    self.store.appearance = v;
                    self.store.save();
                }
            }
        });
        let mut tunnel = self.store.tunnel_theme;
        if theme::chip(ui, "Thème nuit dans les tunnels", tunnel).clicked() {
            tunnel = !tunnel;
            self.store.tunnel_theme = tunnel;
            self.store.save();
        }
        ui.label(body("Auto : nuit quand le soleil est couché à l'endroit où tu es.", 12.5));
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
        section(ui, "Guidage");
        if theme::chip(ui, "Caméra inclinée (3D)", self.store.view_3d).clicked() {
            self.store.view_3d = !self.store.view_3d;
            self.store.save();
        }
        section(ui, "Mises à jour");
        ui.label(body(format!("Version installée : {}", crate::update::current_version()), 13.0));
        if theme::chip(ui, "Vérifier automatiquement", self.store.auto_update).clicked() {
            self.store.auto_update = !self.store.auto_update;
            self.store.save();
        }
        if self.updater.checking {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(body("Recherche en cours…", 13.0));
            });
        } else if theme::secondary_button(ui, "Rechercher une mise à jour").clicked() {
            self.updater.hidden = false;
            self.updater.check(ui.ctx(), true);
        }
        if let Some(m) = &self.updater.message {
            ui.label(RichText::new(m).color(if m.starts_with("Tu as") { ECO_INK } else { DANGER }).size(13.0));
        }
        self.update_card(ui);
        section(ui, "Zones radar");
        if theme::chip(ui, "Signaler les zones radar", self.store.danger_zones).clicked() {
            self.store.danger_zones = !self.store.danger_zones;
            self.store.save();
        }
        ui.label(body(
            "Radars fixes publiés (data.gouv.fr) : zone large, pas une adresse précise. Les contrôles mobiles ne sont pas listés.",
            12.0,
        ));
        section(ui, "Trafic");
        if theme::chip(ui, "Tenir compte du trafic", self.store.traffic_routing).clicked() {
            self.store.traffic_routing = !self.store.traffic_routing;
            self.store.save();
        }
        ui.label(body("Clé TomTom (Traffic Flow)", 13.0));
        let mut key = self.store.tomtom_key.clone();
        let r =
            ui.add(egui::TextEdit::singleline(&mut key).password(true).hint_text("Colle ta clé ici").desired_width(ui.available_width()));
        if r.changed() {
            self.store.tomtom_key = key.trim().to_string();
        }
        if r.lost_focus() {
            self.store.save();
        }
        ui.label(body(
            if self.store.tomtom_key.is_empty() {
                "Sans clé, aucun trafic n'est utilisé : les durées sont celles de la route libre."
            } else if self.store.traffic_routing {
                "Mesures en direct sur quelques points du trajet (au plus 24 requêtes toutes les 5 min). Ce n'est pas une prévision."
            } else {
                "Trafic désactivé."
            },
            12.0,
        ));
        section(ui, "Cartes de routage");
        let dir = segments_dir();
        let n = crate::maps::count_cached(&dir);
        let total = crate::maps::FILES.len();
        ui.label(body(
            if n == 0 {
                "Aucune carte RD5 : le calcul d'itinéraire est impossible.".to_string()
            } else {
                format!("{n}/{total} cartes installées")
            },
            13.5,
        ));
        ui.label(body(dir.display().to_string(), 12.5));
        if let Some(job) = &self.maps_job {
            let done = job.result.lock().unwrap().take();
            if let Some(r) = done {
                self.maps_msg = Some(r.map(|()| format!("{} terminé", job.label)));
                self.maps_job = None;
            } else {
                ui.label(body(job.label, 13.0));
                ui.label(body(job.progress.lock().unwrap().clone(), 12.5));
                ui.spinner();
                if theme::secondary_button(ui, "Annuler").clicked() {
                    job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
        if self.maps_job.is_none() {
            if n < total
                && theme::secondary_button(
                    ui,
                    &format!(
                        "Télécharger les cartes manquantes (≈ {} Go)",
                        (crate::maps::ESTIMATED_BYTES as f64 / 1e9 * 10.0).round() / 10.0
                    ),
                )
                .clicked()
            {
                self.maps_msg = None;
                self.maps_job = Some(crate::maps::Job::spawn(dir.clone(), None, crate::maps::FILES.to_vec(), ui.ctx().clone()));
            }
            #[cfg(not(target_os = "android"))]
            if theme::secondary_button(ui, "Importer un ZIP de cartes…").clicked()
                && let Some(p) = rfd::FileDialog::new().add_filter("Cartes RD5 (ZIP)", &["zip"]).pick_file()
            {
                self.maps_msg = None;
                self.maps_job = Some(crate::maps::Job::spawn(dir.clone(), Some(p), Vec::new(), ui.ctx().clone()));
            }
            #[cfg(target_os = "android")]
            ui.label(body("Import : copie les .rd5 dans le dossier ci-dessus (adb push).", 12.0));
        }
        match &self.maps_msg {
            Some(Ok(m)) => {
                ui.label(RichText::new(m).color(ECO_INK).size(13.0));
            }
            Some(Err(e)) => {
                ui.label(RichText::new(e).color(DANGER).size(13.0));
            }
            None => {}
        }
    }

    pub(super) fn bilan_panel(&mut self, ui: &mut egui::Ui) {
        if self.header(ui, "Mon bilan", Some(self.profile.name.clone()), true) {
            self.screen = Screen::Home;
            return;
        }
        ui.add_space(8.0);
        let back = self.bilan_back.min(self.store.oldest_month_back());
        let month = self.store.month_saving_back(back);
        let trips = self.store.month_trips(back).len();
        let goal = self.store.goal;
        let (year, mnum) = Store::month_of(back);
        const MONTHS: [&str; 12] =
            ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
        let heading = if back == 0 {
            "ÉCONOMISÉ CE MOIS-CI".to_string()
        } else {
            format!("ÉCONOMISÉ EN {} {year}", MONTHS[mnum as usize - 1].to_uppercase())
        };
        ui.horizontal(|ui| {
            if theme::chip(ui, "‹ Mois précédent", false).clicked() && back < self.store.oldest_month_back() {
                self.bilan_back = back + 1;
            }
            if back > 0 && theme::chip(ui, "Mois suivant ›", false).clicked() {
                self.bilan_back = back - 1;
            }
        });
        ui.add_space(4.0);
        egui::Frame::new().fill(HERO).corner_radius(CornerRadius::same(20)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(heading).size(12.5).color(BANNER_SUB).family(bold_family()));
            ui.label(RichText::new(euros(month)).size(32.0).color(Color32::WHITE).family(xbold_family()));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(5), Color32::from_white_alpha(40));
            let f = (month / goal).clamp(0.0, 1.0) as f32;
            ui.painter().rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width() * f, rect.height())), CornerRadius::same(5), ECO);
            ui.label(
                RichText::new(format!(
                    "{} / {:.0} € · {trips} trajet{}{}",
                    euros(month).replace(" €", ""),
                    goal,
                    if trips > 1 { "s" } else { "" },
                    if back == 0 { " ce mois-ci" } else { "" }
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
        let weeks = self.store.weeks(back);
        let max = weeks.iter().copied().fold(1.0_f64, f64::max);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 70.0), Sense::hover());
        let bw = rect.width() / 5.0;
        for (i, w) in weeks.iter().enumerate() {
            let h = ((w / max) as f32 * 44.0).max(3.0);
            let x = rect.left() + bw * i as f32 + bw * 0.2;
            ui.painter().rect_filled(
                Rect::from_min_max(Pos2::new(x, rect.top() + 48.0 - h), Pos2::new(x + bw * 0.6, rect.top() + 48.0)),
                CornerRadius::same(5),
                if *w > 0.0 { ECO } else { SURFACE2() },
            );
            ui.painter().text(
                Pos2::new(x + bw * 0.3, rect.top() + 60.0),
                Align2::CENTER_CENTER,
                format!("S{}", i + 1),
                FontId::new(12.5, FontFamily::Proportional),
                TEXT2(),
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
                ui.painter().rect_filled(rect, CornerRadius::same(14), if earned { ECO_SOFT() } else { SURFACE2() });
                let col = if earned { ECO_INK } else { TEXT2() };
                ui.painter().text(rect.center() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, title, FontId::new(14.0, bold_family()), col);
                ui.painter().text(
                    rect.center() + Vec2::new(0.0, 11.0),
                    Align2::CENTER_CENTER,
                    sub,
                    FontId::new(12.5, FontFamily::Proportional),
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

/// Trace GPX (`<trk>`) d'une route.
fn gpx(name: &str, points: &[hc_map::LatLon]) -> String {
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<gpx version=\"1.1\" creator=\"Hypercruise RS\" xmlns=\"http://www.topografix.com/GPX/1/1\">\n",
    );
    out.push_str(&format!("<trk><name>{}</name><trkseg>\n", esc(name)));
    for p in points {
        out.push_str(&format!("<trkpt lat=\"{:.6}\" lon=\"{:.6}\"/>\n", p[0], p[1]));
    }
    out.push_str("</trkseg></trk>\n</gpx>\n");
    out
}

fn stat_tile(ui: &mut egui::Ui, w: f32, value: &str, label: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 58.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(14), SURFACE2());
    ui.painter().text(rect.center() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, value, FontId::new(17.0, xbold_family()), TEXT());
    ui.painter().text(
        rect.center() + Vec2::new(0.0, 14.0),
        Align2::CENTER_CENTER,
        label,
        FontId::new(12.5, FontFamily::Proportional),
        TEXT2(),
    );
}

fn fmt_m(m: f64) -> String {
    if m >= 1000.0 { format!("{:.1} km", m / 1000.0).replace('.', ",") } else { format!("{} m", (m / 10.0).round() as i64 * 10) }
}

impl App {
    /// Exporte la route choisie en GPX dans `<données>/exports` ; renvoie le chemin.
    pub(super) fn export_gpx(&self, i: usize) -> Result<std::path::PathBuf, String> {
        let it = self.items.get(i).ok_or("Aucune route")?;
        let dir = store::data_dir().join("exports");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let name = format!("hypercruise-{}.gpx", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        let path = dir.join(name);
        let title = format!("{} → {} ({})", self.from.text, self.to.text, it.title);
        std::fs::write(&path, gpx(&title, &it.points)).map_err(|e| e.to_string())?;
        Ok(path)
    }

    /// Exporte le plan (toutes les routes comparées, avec le diagnostic du modèle physique) en JSON.
    pub(super) fn export_plan(&self) -> Result<std::path::PathBuf, String> {
        if self.items.is_empty() {
            return Err("Aucune route".into());
        }
        let dir = store::data_dir().join("exports");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(format!("hypercruise-plan-{}.json", chrono::Local::now().format("%Y%m%d-%H%M%S")));
        let routes: Vec<serde_json::Value> = self
            .items
            .iter()
            .enumerate()
            .map(|(i, it)| {
                serde_json::json!({
                    "selected": i == self.selected,
                    "title": it.title,
                    "route": it.route,
                    "fuelEuros": it.cost.fuel_euros,
                    "tollEuros": it.cost.toll_euros,
                    "costComplete": it.cost.complete,
                })
            })
            .collect();
        let doc = serde_json::json!({
            "schema": "hypercruise-plan-rs-1",
            "createdAt": chrono::Local::now().to_rfc3339(),
            "from": self.from.text,
            "to": self.to.text,
            "profile": crate::store::profile_json(&self.profile),
            "routes": routes,
        });
        std::fs::write(&path, serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        Ok(path)
    }

    pub(super) fn detail_panel(&mut self, ui: &mut egui::Ui) {
        let Some(it) = self.items.get(self.selected) else {
            self.screen = Screen::Choice;
            return;
        };
        let (title, route, cost) = (it.title.clone(), it.route.clone(), it.cost.clone());
        let fast = self.items.iter().find(|i| i.role == Role::Fast).map(|i| i.cost.clone());
        if self.header(ui, "Détail de la route", Some(title), true) {
            self.screen = Screen::Choice;
            return;
        }
        ui.add_space(8.0);
        // Gain total face au Rapide.
        let gain = match (&fast, cost.total_euros, cost.complete) {
            (Some(f), Some(c), true) if f.complete => f.total_euros.map(|t| t - c),
            _ => None,
        };
        ui.label(xbold(
            match gain {
                Some(g) => format!("{}{}", if g >= 0.0 { "+" } else { "−" }, euros(g.abs())),
                None => "—".into(),
            },
            30.0,
        ));
        ui.label(body("Gain total estimé vs Le plus rapide", 13.0));
        ui.add_space(8.0);
        let w = (ui.available_width() - 16.0) / 3.0;
        ui.horizontal(|ui| {
            stat_tile(ui, w, &format!("{:.0} km", route.km), "distance");
            stat_tile(ui, w, &duration(route.seconds), "durée estimée");
            stat_tile(ui, w, &format!("{:.1} L", route.native_fuel.liters).replace('.', ","), "carburant estimé");
        });
        ui.add_space(8.0);
        let money = |v: Option<f64>, ok: bool| if ok { v.map_or("à confirmer".to_string(), euros) } else { "à confirmer".to_string() };
        egui::Grid::new("detail-costs").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
            ui.label(body("Carburant", 14.0));
            ui.label(bold(money(cost.fuel_euros, true), 14.0));
            ui.end_row();
            ui.label(body("Péages", 14.0));
            ui.label(bold(money(cost.toll_euros, cost.complete), 14.0));
            ui.end_row();
            ui.label(body("Total", 14.0));
            ui.label(bold(money(cost.total_euros, cost.complete), 14.0));
            ui.end_row();
            ui.label(body("Dénivelé positif", 14.0));
            ui.label(bold(format!("{:.0} m", route.elevation.ascent), 14.0));
            ui.end_row();
            ui.label(body("Rues urbaines identifiées", 14.0));
            ui.label(bold(format!("{:.1} km", route.roads.urban_km).replace('.', ","), 14.0));
            ui.end_row();
        });
        // Péages.
        ui.add_space(10.0);
        ui.label(bold("Péages", 15.0));
        let q = &cost.toll;
        ui.label(body(
            if q.complete {
                format!("Péages estimés : {} (classe {})", q.euros.map_or("—".into(), euros), q.vehicle_class)
            } else {
                format!("Péages à confirmer · {}", q.reason.clone().unwrap_or_else(|| "données incomplètes".into()))
            },
            13.5,
        ));
        match q.charges.as_deref() {
            Some(c) if !c.is_empty() => {
                for ch in c {
                    ui.horizontal(|ui| {
                        ui.label(body(if ch.label.is_empty() { "Barrière de péage" } else { &ch.label }, 13.5));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(bold(euros(ch.cents / 100.0), 13.5))
                        });
                    });
                }
            }
            _ => {
                ui.label(body(
                    if q.complete {
                        "Aucun paiement de péage identifié sur ce tracé."
                    } else {
                        "Aucun total fiable disponible pour ce tracé."
                    },
                    13.0,
                ));
            }
        }
        for seg in route.roads.segments.iter().filter(|s| s.km >= 0.1 && (s.road_class == "motorway" || s.expressway)).take(8) {
            let name = if seg.road_ref.is_empty() {
                if seg.road_class == "motorway" { "Autoroute" } else { "Voie rapide" }
            } else {
                seg.road_ref.as_str()
            };
            ui.label(body(
                format!(
                    "{name} · du km {:.1} au km {:.1} · {}",
                    seg.from / 1000.0,
                    seg.to / 1000.0,
                    if seg.toll { "portion payante" } else { "sans péage cartographié" }
                )
                .replace('.', ","),
                12.5,
            ));
        }
        // Profil d'altitude.
        let e = &route.elevation;
        if e.status == "ready" && e.samples.len() > 1 {
            ui.add_space(10.0);
            ui.label(bold("Profil d'altitude", 15.0));
            ui.label(body(format!("D+ {:.0} m · D− {:.0} m · max {:.0} m", e.ascent, e.descent, e.max), 13.0));
            let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), Sense::hover());
            ui.painter().rect_filled(rect, CornerRadius::same(12), SURFACE2());
            let span = (e.max - e.min).max(20.0);
            let total = e.samples.last().map_or(1.0, |s| s.distance).max(1.0);
            let pad = 10.0;
            let pts: Vec<Pos2> = e
                .samples
                .iter()
                .map(|s| {
                    Pos2::new(
                        rect.left() + pad + (s.distance / total) as f32 * (rect.width() - 2.0 * pad),
                        rect.bottom() - pad - ((s.height - e.min) / span) as f32 * (rect.height() - 2.0 * pad),
                    )
                })
                .collect();
            let base = rect.bottom() - pad;
            for w in pts.windows(2) {
                let quad = vec![w[0], w[1], Pos2::new(w[1].x, base), Pos2::new(w[0].x, base)];
                ui.painter().add(egui::Shape::convex_polygon(quad, ECO_SOFT(), Stroke::NONE));
            }
            ui.painter().add(egui::Shape::line(pts, Stroke::new(2.0, ECO)));
            ui.label(body(format!("0 km · {:.0} m min. → {:.0} km", e.min, route.km), 12.0));
        }
        // Étapes.
        ui.add_space(10.0);
        ui.label(bold(format!("Étapes ({})", route.steps.len()), 15.0));
        for (n, s) in route.steps.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(body(format!("{}.", n + 1), 13.0));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(bold(if s.instruction.is_empty() { "Continuer" } else { &s.instruction }, 13.5));
                    if let Some(l) = s.length {
                        ui.label(body(fmt_m(l), 12.0));
                    }
                });
            });
        }
        // Exports et départ.
        ui.add_space(10.0);
        if theme::secondary_button(ui, "Exporter en GPX").clicked() {
            self.export_msg = Some(match self.export_gpx(self.selected) {
                Ok(p) => format!("GPX enregistré : {}", p.display()),
                Err(e) => format!("Export impossible : {e}"),
            });
        }
        if theme::secondary_button(ui, "Exporter le plan et le diagnostic (JSON)").clicked() {
            self.export_msg = Some(match self.export_plan() {
                Ok(p) => format!("Plan enregistré : {}", p.display()),
                Err(e) => format!("Export impossible : {e}"),
            });
        }
        if let Some(m) = &self.export_msg {
            ui.label(body(m, 12.0));
        }
        ui.add_space(8.0);
        if theme::primary_button(ui, "Choisir cette route", true).clicked() {
            self.start_nav();
        }
    }
}
