//! Écrans autour du planificateur : accueil, menu, réglages, bilan et historique.

use super::widgets::*;
use super::*;
use crate::glyphs;
use crate::store::{self, Saved};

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
                ui.label(RichText::new(format!("Version {} disponible", rel.version)).size(15.0).color(ECO_INK()).family(bold_family()));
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

    pub(super) fn settings_panel(&mut self, ui: &mut egui::Ui) {
        if self.header(ui, "Réglages", None, true) {
            self.screen = Screen::Home;
            return;
        }
        ui.add_space(6.0);
        self.vehicle_card(ui);
        section(ui, "Mes lieux");
        self.places_card(ui);
        section(ui, "Affichage");
        block(ui, |ui| {
            let modes = [Appearance::Auto, Appearance::Light, Appearance::Dark];
            let now = modes.iter().position(|m| *m == self.store.appearance).unwrap_or(0);
            if let Some(i) = segmented(ui, &["Auto", "Jour", "Nuit"], now) {
                self.store.appearance = modes[i];
                self.store.save();
            }
            let sub = ["Nuit quand le soleil est couché là où tu es.", "Thème jour permanent.", "Thème nuit permanent."][now];
            if toggle_row(ui, None, "Mode nuit dans les tunnels", sub, &mut self.store.tunnel_theme) {
                self.store.save();
            }
        });
        section(ui, "Préférences de trajet");
        block(ui, |ui| {
            let p = &mut self.profile;
            for (i, (glyph, title, sub, flag)) in [
                (glyphs::MOTORWAY, "Éviter les autoroutes", "Voies rapides gratuites conservées", &mut p.no_highways),
                (glyphs::TOLL, "Éviter les péages", "Exclure les sections payantes", &mut p.no_tolls),
                (glyphs::ROAD, "Forcer les gros axes", "Routes principales et contournements prioritaires", &mut p.force_main_axes),
                (glyphs::LEAF, "Extremiling", "Chercher plus sobre qu'Éco · allure adaptée", &mut p.extreme),
            ]
            .into_iter()
            .enumerate()
            {
                if i > 0 {
                    ui.separator();
                }
                toggle_row(ui, Some(glyph), title, sub, flag);
            }
        });
        ui.label(body(
            "Autoroutes et péages sont deux choix indépendants, y compris en Extremiling. Forcer les gros axes garde les accès aux \
             adresses ; la durée ou le coût peuvent augmenter.",
            12.0,
        ));
        section(ui, "Guidage");
        block(ui, |ui| {
            toggle_row(ui, Some(glyphs::SOUND), "Voix", "Annonces des manœuvres", &mut self.profile.voice);
            if self.profile.voice && link(ui, "Écouter un exemple").clicked() {
                crate::platform::play("preview");
            }
            ui.separator();
            toggle_row(ui, Some(glyphs::NORTH), "Cap en haut", "La carte tourne avec la route", &mut self.profile.heading_up);
            let radars = "Radars fixes publiés (data.gouv.fr) : zone large, jamais une adresse. Pas de contrôle mobile.";
            let mut changed = false;
            for (glyph, title, sub, flag) in [
                (glyphs::MAP3D, "Carte inclinée", "Vue en relief pendant le guidage", &mut self.store.view_3d),
                (glyphs::RADAR, "Zones radar", radars, &mut self.store.danger_zones),
                (glyphs::FLAG, "Animation d'arrivée", "", &mut self.store.animations),
                (glyphs::PLAY, "Plaisanteries de l'éclair", "", &mut self.store.jokes),
            ] {
                ui.separator();
                changed |= toggle_row(ui, Some(glyph), title, sub, flag);
            }
            if changed {
                self.store.save();
            }
        });
        section(ui, "Trafic");
        block(ui, |ui| {
            if toggle_row(ui, Some(glyphs::CAR), "Tenir compte du trafic", "", &mut self.store.traffic_routing) {
                self.store.save();
            }
            ui.label(body("Clé TomTom (Traffic Flow)", 13.0));
            let mut key = self.store.tomtom_key.clone();
            let r = ui.add(
                egui::TextEdit::singleline(&mut key)
                    .password(true)
                    .hint_text("Colle ta clé ici")
                    .margin(egui::Margin::symmetric(12, 10))
                    .desired_width(ui.available_width()),
            );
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
        });
        section(ui, "Données routières");
        block(ui, |ui| {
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
                        &format!("Télécharger la France · ≈ {:.1} Go", (crate::maps::ESTIMATED_BYTES as f64 / 1e9 * 10.0).round() / 10.0),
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
                    ui.label(RichText::new(m).color(ECO_INK()).size(13.0));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(DANGER).size(13.0));
                }
                None => {}
            }
        });
        section(ui, "Mises à jour");
        block(ui, |ui| {
            ui.label(body(format!("Version installée : {}", crate::update::current_version()), 13.0));
            if toggle_row(ui, None, "Vérifier automatiquement", "", &mut self.store.auto_update) {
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
                ui.label(RichText::new(m).color(if m.starts_with("Tu as") { ECO_INK() } else { DANGER }).size(13.0));
            }
            self.update_card(ui);
        });
        ui.label(body(
            "Le calcul se fait sur ton appareil. La recherche d'adresses et le fond de carte passent par internet ; aucun trajet ni \
             profil de voiture n'est envoyé à un service d'itinéraire.",
            12.0,
        ));
    }

    /// Carte violette du véhicule ; la toucher ouvre ses réglages.
    fn vehicle_card(&mut self, ui: &mut egui::Ui) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 142.0), Sense::click());
        let p = ui.painter();
        let glass = Color32::from_white_alpha(30);
        p.rect_filled(rect, CornerRadius::same(22), HERO());
        let tile = Rect::from_min_size(rect.min + Vec2::splat(16.0), Vec2::splat(42.0));
        p.rect_filled(tile, CornerRadius::same(13), glass);
        theme::icon(p, tile.center(), glyphs::CAR, 23.0, Color32::WHITE);
        let x = tile.right() + 14.0;
        let car = &self.profile;
        let clip = p.with_clip_rect(Rect::from_min_max(rect.min, Pos2::new(rect.right() - 40.0, rect.bottom())));
        clip.text(Pos2::new(x, tile.top() + 12.0), Align2::LEFT_CENTER, &car.name, FontId::new(17.5, xbold_family()), Color32::WHITE);
        let sub = format!("Classe {} · {:.0} kg", car.toll_class, car.mass);
        p.text(Pos2::new(x, tile.top() + 33.0), Align2::LEFT_CENTER, sub, FontId::new(12.5, FontFamily::Proportional), HERO_SUB());
        theme::icon(p, Pos2::new(rect.right() - 24.0, tile.center().y), glyphs::CHEVRON, 15.0, HERO_SUB());
        let w = (rect.width() - 40.0) / 2.0;
        let liters = format!("{} L", car.base.to_string().replace('.', ","));
        for (i, (v, l)) in [(liters, "à 75 km/h"), (euros(car.price), "par litre")].into_iter().enumerate() {
            let r = Rect::from_min_size(Pos2::new(rect.left() + 16.0 + (w + 8.0) * i as f32, rect.top() + 70.0), Vec2::new(w, 56.0));
            p.rect_filled(r, CornerRadius::same(13), glass);
            p.text(r.min + Vec2::new(12.0, 20.0), Align2::LEFT_CENTER, v, FontId::new(17.0, xbold_family()), Color32::WHITE);
            p.text(r.min + Vec2::new(12.0, 40.0), Align2::LEFT_CENTER, l, FontId::new(12.5, FontFamily::Proportional), HERO_SUB());
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Modifier ma voiture"));
        if resp.clicked() {
            self.car_open = !self.car_open;
        }
        ui.add_space(2.0);
        if !self.car_open {
            return;
        }
        block(ui, |ui| {
            let p = &mut self.profile;
            ui.label(bold("Modifier ma voiture", 15.5));
            ui.add(egui::TextEdit::singleline(&mut p.name).margin(egui::Margin::symmetric(12, 10)).desired_width(ui.available_width()));
            for (label, value, speed, range) in [
                ("Consommation à 75 km/h (L/100)", &mut p.base, 0.05, 1.0..=30.0),
                ("Prix du carburant (€/L)", &mut p.price, 0.01, 0.3..=6.0),
                ("Masse du trajet (kg)", &mut p.mass, 10.0, 300.0..=6000.0),
                ("Masse de référence (kg)", &mut p.calibration_mass, 10.0, 300.0..=6000.0),
            ] {
                ui.horizontal(|ui| {
                    ui.label(body(label, 14.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::DragValue::new(value).speed(speed).range(range));
                    });
                });
            }
            ui.label(body("Classe de péage", 14.0));
            if let Some(i) = segmented(ui, &["1", "2", "3", "4", "5"], (p.toll_class as usize).saturating_sub(1)) {
                p.toll_class = (i + 1) as f64;
            }
        });
    }

    /// Maison et Travail : une rangée chacun, qui s'ouvre sur « remplacer, chercher, supprimer ».
    fn places_card(&mut self, ui: &mut egui::Ui) {
        block(ui, |ui| {
            for (key, label, glyph, color) in
                [("home", "Maison", glyphs::HOME, HOME_PLACE()), ("work", "Travail", glyphs::WORK, WORK_PLACE())]
            {
                let cur = if key == "home" { self.store.home.clone() } else { self.store.work.clone() };
                let sub = cur.as_ref().map_or("Ajouter une adresse".to_string(), |s| short(&s.label));
                if home::menu_row_tinted(ui, glyph, color, label, &sub).clicked() {
                    self.place_open = if self.place_open == Some(key) { None } else { Some(key) };
                }
                if self.place_open != Some(key) {
                    continue;
                }
                let mut set = None;
                if let Some(d) = &self.to.place
                    && theme::secondary_button(ui, "Mettre la destination actuelle").clicked()
                {
                    set = Some(Some(Saved { label: d.label.clone(), lat: d.lat, lon: d.lon, at: String::new() }));
                }
                if theme::secondary_button(ui, "Chercher un lieu").clicked() {
                    self.assign = Some(key);
                    self.to = Endpoint::default();
                    self.plan_entered = false;
                    self.screen = Screen::Plan;
                }
                if cur.is_some()
                    && ui.add(egui::Button::new(RichText::new("Supprimer ce lieu").color(FAST_INK()).size(14.0)).frame(false)).clicked()
                {
                    set = Some(None);
                }
                if let Some(v) = set {
                    *(if key == "home" { &mut self.store.home } else { &mut self.store.work }) = v;
                    self.store.save();
                    self.place_open = None;
                }
            }
        });
    }

    pub(super) fn bilan_panel(&mut self, ui: &mut egui::Ui) {
        if self.header(ui, "Mon bilan", None, true) {
            self.screen = Screen::Home;
            return;
        }
        ui.add_space(6.0);
        let oldest = self.store.oldest_month_back();
        let back = self.bilan_back.min(oldest);
        let saved = self.store.month_saving_back(back);
        let trips: Vec<store::Trip> = self.store.month_trips(back).into_iter().rev().cloned().collect();
        let (year, mnum) = Store::month_of(back);
        let month = home::MONTHS[mnum as usize - 1];
        self.month_hero(ui, saved, trips.len(), &if back == 0 { month.to_string() } else { format!("{month} {year}") }, back == 0);
        ui.horizontal(|ui| {
            ui.label(body(&self.profile.name, 13.5));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if link(ui, "Modifier l'objectif").clicked() {
                    self.goal_open = !self.goal_open;
                }
            });
        });
        if self.goal_open {
            block(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(bold("Objectif mensuel estimé (€)", 14.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::DragValue::new(&mut self.store.goal).speed(1.0).range(1.0..=2000.0)).changed() {
                            self.store.save();
                        }
                    });
                });
            });
        }
        let w = (ui.available_width() - 8.0) / 2.0;
        let km: f64 = trips.iter().map(|t| t.km).sum();
        let when = if back == 0 { "parcourus ce mois-ci" } else { "parcourus ce mois-là" };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            month_tile(ui, w, glyphs::ROUTE, ECO(), &format!("{km:.0} km"), when);
            month_tile(
                ui,
                w,
                glyphs::FLAG,
                ACCENT(),
                &trips.len().to_string(),
                if trips.len() > 1 { "trajets terminés" } else { "trajet terminé" },
            );
        });
        ui.add_space(4.0);
        block(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(xbold("Par semaine", 15.5));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if back > 0 && link(ui, "Suivant ›").clicked() {
                        self.bilan_back = back - 1;
                    }
                    ui.label(body(month, 13.0));
                    if back < oldest && link(ui, "‹ Précédent").clicked() {
                        self.bilan_back = back + 1;
                    }
                });
            });
            week_bars(ui, &self.store.weeks(back));
        });
        if !trips.is_empty() {
            block(ui, |ui| {
                ui.label(xbold("Derniers trajets", 15.5));
                let last = trips.len().min(3);
                for (n, t) in trips.iter().take(3).enumerate() {
                    let sub = format!("{} · {:.0} km", home::ago(&t.at), t.km);
                    if home::place_row(ui, n, &short(&t.label), &sub, Some(t), n + 1 < last).clicked() {
                        self.use_destination(&t.destination);
                    }
                }
            });
        }
        let lv = hc_core::rewards::level(self.store.completed.len());
        if home::menu_row(ui, glyphs::LEAF, "Mon éclair", &format!("Niveau {} · {}", lv.level, lv.title)).clicked() {
            self.screen = Screen::Garage;
        }
        if home::menu_row(ui, glyphs::HISTORY, "Mes derniers trajets", "").clicked() {
            self.trips_view = true;
            self.screen = Screen::History;
        }
        if home::menu_row(ui, glyphs::CAR, "Mon véhicule et paramètres", "").clicked() {
            self.screen = Screen::Settings;
        }
        ui.add_space(4.0);
        ui.label(body(
            "Seuls les trajets GPS arrivés à destination comptent ; les démos sont exclues. Économies estimées, non mesurées : \
             carburant et péages connus.",
            12.0,
        ));
    }

    /// Grande carte violette du mois : total, objectif, éclair.
    fn month_hero(&mut self, ui: &mut egui::Ui, saved: f64, trips: usize, month: &str, current: bool) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 184.0), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(rect, CornerRadius::same(24), HERO());
        let x = rect.left() + 20.0;
        let text = |y: f32, t: String, size: f32, family, col| {
            p.text(Pos2::new(x, rect.top() + y), Align2::LEFT_CENTER, t, FontId::new(size, family), col);
        };
        text(28.0, format!("Économisé en {month}"), 14.0, bold_family(), HERO_SUB());
        text(84.0, euros(saved), 48.0, xbold_family(), HERO_MONEY);
        let goal = self.store.goal;
        let bar = Rect::from_min_size(Pos2::new(x, rect.top() + 126.0), Vec2::new(rect.width() - 40.0, 8.0));
        p.rect_filled(bar, CornerRadius::same(4), Color32::from_white_alpha(45));
        let f = (saved / goal).clamp(0.0, 1.0) as f32;
        p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * f, 8.0)), CornerRadius::same(4), HERO_MONEY);
        let line = format!(
            "{} / {goal:.0} € · {trips} trajet{}{}",
            euros(saved).replace(" €", ""),
            if trips > 1 { "s" } else { "" },
            if current { " ce mois-ci" } else { "" }
        );
        text(155.0, line, 13.5, bold_family(), HERO_SUB());
        self.paint_mascot(&p, Pos2::new(rect.right() - 46.0, rect.top() + 56.0), 54.0);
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
            for (n, t) in list.into_iter().enumerate() {
                let sub = format!("{} · {:.0} km", home::ago(&t.at), t.km);
                if home::place_row(ui, n, &short(&t.label), &sub, Some(&t), true).clicked() {
                    self.use_destination(&t.destination.clone());
                }
            }
        } else {
            if self.store.destinations.is_empty() {
                ui.label(xbold("On part où ?", 16.0));
                ui.label(body("Tes destinations apparaîtront après une comparaison.", 13.5));
            }
            let list = self.store.destinations.clone();
            for (n, s) in list.into_iter().enumerate() {
                let trip = self.store.last_trip_to(s.lat, s.lon).cloned();
                if home::place_row(ui, n, &short(&s.label), &home::ago(&s.at), trip.as_ref(), true).clicked() {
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

/// Tuile du bilan : carré de couleur, valeur, légende, alignés à gauche.
fn month_tile(ui: &mut egui::Ui, w: f32, glyph: char, color: Color32, value: &str, label: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 106.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(18), SURFACE());
    p.rect_stroke(rect, CornerRadius::same(18), Stroke::new(1.0, LINE()), StrokeKind::Inside);
    let tile = Rect::from_min_size(rect.min + Vec2::splat(12.0), Vec2::splat(32.0));
    p.rect_filled(tile, CornerRadius::same(10), color);
    theme::icon(p, tile.center(), glyph, 18.0, Color32::WHITE);
    let x = tile.left();
    p.text(Pos2::new(x, rect.top() + 64.0), Align2::LEFT_CENTER, value, FontId::new(19.0, xbold_family()), TEXT());
    p.text(Pos2::new(x, rect.top() + 87.0), Align2::LEFT_CENTER, label, FontId::new(12.5, FontFamily::Proportional), TEXT2());
}

/// Barres des semaines du mois ; la cinquième n'apparaît que si elle compte.
fn week_bars(ui: &mut egui::Ui, weeks: &[f64; 5]) {
    let shown = if weeks[4] != 0.0 { &weeks[..] } else { &weeks[..4] };
    let max = shown.iter().copied().fold(1.0_f64, f64::max);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 84.0), Sense::hover());
    let bw = (rect.width() + 10.0) / shown.len() as f32;
    let base = rect.bottom() - 22.0;
    for (i, v) in shown.iter().enumerate() {
        let h = ((v / max) as f32 * 58.0).max(4.0);
        let x = rect.left() + bw * i as f32;
        let bar = Rect::from_min_max(Pos2::new(x, base - h), Pos2::new(x + bw - 10.0, base));
        let round = CornerRadius::same(if h > 12.0 { 7 } else { 2 });
        ui.painter().rect_filled(bar, round, if *v > 0.0 { ECO() } else { theme::mix(SURFACE(), ECO(), 0.25) });
        let at = Pos2::new(bar.center().x, rect.bottom() - 8.0);
        ui.painter().text(at, Align2::CENTER_CENTER, format!("S{}", i + 1), FontId::new(12.0, bold_family()), TEXT2());
    }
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
        if self.header(ui, "Ton trajet en détail", None, true) {
            self.screen = Screen::Choice;
            return;
        }
        ui.add_space(4.0);
        ui.label(bold(title, 14.5));
        // Gain total face au Rapide.
        let gain = match (&fast, cost.total_euros, cost.complete) {
            (Some(f), Some(c), true) if f.complete => f.total_euros.map(|t| t - c),
            _ => None,
        };
        let gain = match gain {
            Some(g) => format!("{}{}", if g >= 0.0 { "+" } else { "−" }, euros(g.abs())),
            None => "—".into(),
        };
        ui.label(RichText::new(gain).font(FontId::new(42.0, xbold_family())).color(ACCENT_INK()));
        ui.label(body("Gain total estimé vs Le plus rapide", 13.0));
        ui.add_space(6.0);
        let w = (ui.available_width() - 16.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            figure(ui, w, glyphs::ROAD, &format!("{:.0} km", route.km), "distance");
            figure(ui, w, glyphs::HISTORY, &duration(route.seconds), "durée estimée");
            figure(ui, w, glyphs::FUEL, &format!("{:.1} L", route.native_fuel.liters).replace('.', ","), "carburant estimé");
        });
        ui.add_space(6.0);
        let money = |v: Option<f64>, ok: bool| v.filter(|_| ok).map_or("à confirmer".to_string(), euros);
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            line_card(ui, glyphs::WALLET, &format!("Carburant · {}", money(cost.fuel_euros, true)), false);
            line_card(ui, glyphs::TOLL, &format!("Péages · {}", money(cost.toll_euros, cost.complete)), false);
            line_card(ui, glyphs::WALLET, &format!("Total · {}", money(cost.total_euros, cost.complete)), false);
        });
        ui.add_space(6.0);
        let w = (ui.available_width() - 8.0) / 2.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            figure(ui, w, glyphs::MOUNTAIN, &format!("{:.0} m", route.elevation.ascent), "dénivelé positif");
            figure(ui, w, glyphs::PIN, &format!("{:.1} km", route.roads.urban_km).replace('.', ","), "rues urbaines identifiées");
        });
        ui.add_space(4.0);
        let d = &route.diagnostic;
        ui.label(body(
            format!(
                "≈ {:.1} L/100 · estimation, non mesurée · feux cartographiés : {} · stops : {}",
                route.native_fuel.liters / route.km.max(0.1) * 100.0,
                d.signals,
                d.stops
            )
            .replace('.', ","),
            12.5,
        ));
        // Péages.
        section(ui, "Péages et portions rapides");
        block(ui, |ui| {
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
            for (name, from, to, toll) in fast_sections(&route).into_iter().take(12) {
                ui.label(body(
                    format!(
                        "{name} · du km {:.1} au km {:.1} · {}",
                        from / 1000.0,
                        to / 1000.0,
                        if toll { "portion payante" } else { "sans péage cartographié" }
                    )
                    .replace('.', ","),
                    12.5,
                ));
            }
        });
        // Profil d'altitude.
        let e = &route.elevation;
        if e.status == "ready" && e.samples.len() > 1 {
            section(ui, "Relief");
            block(ui, |ui| {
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
                ui.painter().add(egui::Shape::line(pts, Stroke::new(2.0, ECO())));
                ui.label(body(format!("0 km · {:.0} m min. → {:.0} km", e.min, route.km), 12.0));
            });
        }
        ui.add_space(2.0);
        if theme::primary_button(ui, "C'est parti", true).clicked() {
            self.start_nav();
            return;
        }
        ui.add_space(2.0);
        if line_card(ui, glyphs::LIST, &format!("Feuille de route · {} étapes", route.steps.len()), true).clicked() {
            self.steps_open = !self.steps_open;
        }
        if self.steps_open {
            block(ui, |ui| {
                for s in &route.steps {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(body(s.length.map(|km| fmt_m(km * 1000.0)).unwrap_or_default(), 12.5));
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(
                                    egui::Label::new(bold(if s.instruction.is_empty() { "Continue." } else { &s.instruction }, 13.5))
                                        .wrap(),
                                );
                            });
                        });
                    });
                }
            });
        }
        if line_card(ui, glyphs::EXPORT, "Exporter en GPX", true).clicked() {
            self.export_msg = Some(match self.export_gpx(self.selected) {
                Ok(p) => format!("GPX enregistré : {}", p.display()),
                Err(e) => format!("Export impossible : {e}"),
            });
        }
        if line_card(ui, glyphs::DOWNLOAD, "Exporter le plan et le diagnostic", true).clicked() {
            self.export_msg = Some(match self.export_plan() {
                Ok(p) => format!("Plan enregistré : {}", p.display()),
                Err(e) => format!("Export impossible : {e}"),
            });
        }
        if let Some(m) = &self.export_msg {
            ui.label(body(m, 12.0));
        }
    }
}

/// Autoroutes et voies rapides d'une route, morceaux voisins réunis : (nom, début, fin, payant).
fn fast_sections(route: &Route) -> Vec<(String, f64, f64, bool)> {
    let mut out: Vec<(String, f64, f64, bool)> = Vec::new();
    for s in route.roads.segments.iter().filter(|s| s.road_class == "motorway" || s.expressway) {
        let name = match (s.road_ref.as_str(), s.road_class.as_str()) {
            ("", "motorway") => "Autoroute",
            ("", _) => "Voie rapide",
            (r, _) => r,
        };
        match out.last_mut() {
            Some(l) if l.0 == name && l.3 == s.toll && s.from - l.2 < 300.0 => l.2 = s.to,
            _ => out.push((name.to_string(), s.from, s.to, s.toll)),
        }
    }
    out.retain(|(_, from, to, _)| to - from >= 100.0);
    out
}
