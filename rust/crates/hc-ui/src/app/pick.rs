//! Choix du départ et de l'arrivée : champs, suggestions sous le champ actif, raccourcis, repère sur la carte.

use super::*;
use crate::store::Saved;
use egui::text::{CCursor, CCursorRange, LayoutJob};

impl Which {
    fn id(self) -> egui::Id {
        egui::Id::new(("endpoint", self == Which::To))
    }
    pub(super) fn other(self) -> Which {
        if self == Which::From { Which::To } else { Which::From }
    }
    fn name(self) -> &'static str {
        if self == Which::From { "le départ" } else { "l'arrivée" }
    }
}

/// Pastille d'une ligne de choix.
#[derive(Clone, Copy)]
enum Glyph {
    Kind(Kind),
    Locate,
    MapPin,
    Letter(&'static str),
    Recent,
}

/// Ce que l'utilisateur a choisi dans la liste (appliqué après le dessin, hors des emprunts).
enum Act {
    Pick(Suggestion),
    Place(Place),
    Locate,
    Pin,
    Retry,
}

const ROW_H: f32 = 52.0;

/// Une ligne à deux niveaux (titre, détail), tronquée par « … » plutôt que coupée au milieu d'un mot.
fn choice_row(ui: &mut egui::Ui, glyph: Glyph, title: &str, sub: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW_H), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(12), SURFACE2());
    }
    let c = rect.left_center() + Vec2::new(22.0, 0.0);
    let p = ui.painter();
    p.circle_filled(c, 16.0, ACCENT_SOFT());
    match glyph {
        Glyph::Kind(Kind::Address) => {
            p.circle_filled(c, 4.0, ACCENT());
        }
        Glyph::Kind(Kind::Town) => {
            p.circle_stroke(c, 5.5, Stroke::new(2.5, ACCENT()));
        }
        Glyph::Kind(Kind::Poi) => {
            p.add(egui::Shape::convex_polygon(
                vec![c + Vec2::new(0.0, -6.0), c + Vec2::new(6.0, 0.0), c + Vec2::new(0.0, 6.0), c + Vec2::new(-6.0, 0.0)],
                ACCENT(),
                Stroke::NONE,
            ));
        }
        Glyph::Locate => icons::locate(p, c, 7.0, ACCENT()),
        Glyph::MapPin => {
            p.circle_filled(c + Vec2::new(0.0, -2.0), 6.0, DANGER);
            p.circle_filled(c + Vec2::new(0.0, -2.0), 2.2, Color32::WHITE);
            p.line_segment([c + Vec2::new(0.0, 3.0), c + Vec2::new(0.0, 8.0)], Stroke::new(2.0, DANGER));
        }
        Glyph::Letter(l) => {
            p.text(c, Align2::CENTER_CENTER, l, FontId::new(14.0, xbold_family()), ACCENT());
        }
        Glyph::Recent => {
            p.circle_stroke(c, 7.0, Stroke::new(1.8, ACCENT()));
            p.line_segment([c, c + Vec2::new(0.0, -4.5)], Stroke::new(1.8, ACCENT()));
            p.line_segment([c, c + Vec2::new(3.5, 1.5)], Stroke::new(1.8, ACCENT()));
        }
    }
    let x = rect.left() + 50.0;
    let w = (rect.right() - x - 8.0).max(40.0);
    let put = |text: &str, size: f32, family: FontFamily, color: Color32, y: f32| {
        let mut job = LayoutJob::simple_singleline(text.to_string(), FontId::new(size, family), color);
        job.wrap.max_width = w;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let g = ui.painter().layout_job(job);
        ui.painter().galley(Pos2::new(x, y - g.size().y / 2.0), g, color);
    };
    if sub.is_empty() {
        put(title, 15.5, bold_family(), TEXT(), rect.center().y);
    } else {
        put(title, 15.5, bold_family(), TEXT(), rect.center().y - 9.0);
        put(sub, 13.0, FontFamily::Proportional, TEXT2(), rect.center().y + 11.0);
    }
    resp
}

fn small_note(ui: &mut egui::Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(body(text, 13.5));
    ui.add_space(4.0);
}

impl App {
    pub(super) fn endpoint(&mut self, which: Which) -> &mut Endpoint {
        if which == Which::From { &mut self.from } else { &mut self.to }
    }

    /// Un champ de lieu : pastille, texte, bouton d'effacement. Rend son rectangle (pour le trait de liaison).
    fn endpoint_row(&mut self, ui: &mut egui::Ui, which: Which, width: f32) -> Rect {
        let (hint, filled) = if which == Which::From { ("Départ", false) } else { ("Arrivée", true) };
        let id = which.id();
        let active = self.active == Some(which);
        let want_focus = self.focus_req == Some(which);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 46.0), Sense::hover());
        if active {
            ui.painter().rect_filled(rect, CornerRadius::same(14), SURFACE());
            ui.painter().rect_stroke(rect, CornerRadius::same(14), Stroke::new(2.0, ACCENT()), StrokeKind::Inside);
        }
        let dot = rect.left_center() + Vec2::new(20.0, 0.0);
        if filled {
            ui.painter().circle_filled(dot, 6.5, ACCENT());
        } else {
            ui.painter().circle_stroke(dot, 6.0, Stroke::new(3.0, ACCENT()));
        }
        let edit_rect = Rect::from_min_max(rect.left_top() + Vec2::new(38.0, 0.0), Pos2::new(rect.right() - 44.0, rect.bottom()));
        let clear_rect = Rect::from_center_size(rect.right_center() - Vec2::new(22.0, 0.0), Vec2::splat(40.0));
        let e = self.endpoint(which);
        let r = ui.put(
            edit_rect,
            egui::TextEdit::singleline(&mut e.text)
                .id(id)
                .hint_text(RichText::new(hint).color(TEXT2()))
                .font(FontId::new(16.0, bold_family()))
                .frame(egui::Frame::NONE)
                .vertical_align(egui::Align::Center)
                .desired_width(edit_rect.width()),
        );
        let mut cleared = false;
        if !e.text.is_empty() {
            let c = ui.interact(clear_rect, id.with("clear"), Sense::click());
            if c.hovered() {
                ui.painter().circle_filled(clear_rect.center(), 14.0, SURFACE2());
            }
            icons::close(ui.painter(), clear_rect.center(), 5.0, TEXT2());
            cleared = c.on_hover_text("Effacer").clicked();
        }
        if r.changed() {
            e.place = None;
            e.edited = Some(Instant::now());
            e.searched = false;
            e.err = None;
        }
        if cleared {
            *e = Endpoint::default();
        }
        if r.gained_focus()
            && !e.text.is_empty()
            && let Some(mut st) = egui::TextEdit::load_state(ui.ctx(), id)
        {
            // Un tap sur un champ rempli sélectionne tout : on remplace d'un coup.
            st.cursor.set_char_range(Some(CCursorRange::two(CCursor::new(0), CCursor::new(e.text.chars().count()))));
            st.store(ui.ctx(), id);
        }
        let focused = r.has_focus();
        if want_focus || cleared {
            r.request_focus();
        }
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if want_focus {
            self.focus_req = None;
        }
        if focused || want_focus || cleared {
            self.active = Some(which);
        }
        if enter {
            self.submit(ui.ctx(), which);
        }
        rect
    }

    /// Entrée dans un champ : choisit le premier résultat, sinon relance la recherche tout de suite.
    fn submit(&mut self, ctx: &egui::Context, which: Which) {
        let e = self.endpoint(which);
        if e.place.is_some() {
            return;
        }
        if let Some(s) = e.suggestions.first().cloned() {
            e.pick(s);
            self.after_pick(ctx, which);
        } else {
            e.last_query.clear();
            e.edited = Some(Instant::now() - Duration::from_secs(1));
            self.focus_req = Some(which);
        }
    }

    /// Un lieu vient d'être choisi : on passe à l'autre champ s'il est vide, sinon on ferme la liste.
    pub(super) fn after_pick(&mut self, ctx: &egui::Context, which: Which) {
        ctx.memory_mut(|m| m.surrender_focus(which.id()));
        if which == Which::To
            && let Some(key) = self.assign.take()
            && let Some(pl) = self.to.place.clone()
        {
            let saved = Saved { label: pl.label, lat: pl.lat, lon: pl.lon, at: String::new() };
            if key == "home" {
                self.store.home = Some(saved);
            } else {
                self.store.work = Some(saved);
            }
            self.store.save();
            self.to = Endpoint::default();
            self.active = None;
            self.screen = Screen::Home;
            return;
        }
        let other = which.other();
        if self.endpoint(other).place.is_none() {
            self.focus_req = Some(other);
            self.active = Some(other);
        } else {
            self.active = None;
        }
    }

    /// Fixe un point de la carte comme départ ou arrivée, puis cherche son adresse en arrière-plan.
    pub(super) fn set_point(&mut self, ctx: &egui::Context, which: Which, ll: LatLon) {
        let place = Place { label: "Point choisi sur la carte".into(), lat: ll[0], lon: ll[1] };
        *self.endpoint(which) = Endpoint::with_place(place);
        let (tx, rx) = channel();
        let c = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(places::reverse(ll[0], ll[1]));
            c.request_repaint();
        });
        self.reverse_rx = Some((which, ll, rx));
        self.screen = Screen::Plan;
    }

    pub(super) fn start_locating(&mut self, which: Which) {
        if let Some(loc) = platform::location() {
            self.locate_msg = None;
            self.locating = Some(Instant::now());
            self.locating_for = which;
            loc.start();
        }
    }

    /// Premier affichage de l'écran de planification : position GPS en départ, focus sur le champ à remplir.
    fn enter_plan(&mut self) {
        self.plan_entered = true;
        if self.auto.is_some() {
            return;
        }
        if self.assign.is_some() {
            self.focus_req = Some(Which::To);
            self.active = Some(Which::To);
            return;
        }
        if self.from.place.is_none() && self.from.text.is_empty() && platform::location().is_some() && self.locating.is_none() {
            self.start_locating(Which::From);
        }
        let first_empty = if self.to.place.is_none() {
            Some(Which::To)
        } else if self.from.place.is_none() && self.locating.is_none() {
            Some(Which::From)
        } else {
            None
        };
        if let Some(w) = first_empty {
            self.focus_req = Some(w);
            self.active = Some(w);
        }
    }

    /// La liste sous le champ actif : résultats, états (recherche, vide, erreur), puis raccourcis.
    fn choices_ui(&mut self, ui: &mut egui::Ui, which: Which) {
        let mut act: Option<Act> = None;
        let gps = platform::location().is_some();
        let locating = self.locating.is_some();
        let locate_msg = self.locate_msg.clone();
        let (text, typing, loading, err, searched, results) = {
            let e = self.endpoint(which);
            let text = e.text.trim().to_string();
            (text.clone(), e.place.is_none() && !text.is_empty(), e.rx.is_some(), e.err.clone(), e.searched, e.suggestions.clone())
        };
        let n = text.chars().count();
        if typing {
            if n < 3 {
                small_note(ui, "Continue à taper : au moins 3 caractères.");
            }
            for s in &results {
                let g = Glyph::Kind(s.kind);
                if choice_row(ui, g, &s.title, &s.sub).clicked() {
                    act = Some(Act::Pick(s.clone()));
                }
            }
            if loading {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.add(egui::Spinner::new().size(18.0));
                    ui.label(body(if results.is_empty() { "Recherche…" } else { "Mise à jour…" }, 13.5));
                });
            } else if let Some(m) = &err {
                ui.add_space(4.0);
                ui.label(RichText::new("Recherche impossible. Vérifie ta connexion.").color(DANGER).size(13.5));
                let _ = m;
                if theme::secondary_button(ui, "Réessayer").clicked() {
                    act = Some(Act::Retry);
                }
            } else if searched && results.is_empty() && n >= 3 {
                small_note(ui, &format!("Aucun résultat pour « {text} ». Essaie avec la ville ou le code postal."));
            }
            ui.add_space(4.0);
        } else {
            // Champ vide ou déjà rempli : raccourcis, lieux enregistrés, récents.
            if gps && locating {
                ui.horizontal(|ui| {
                    ui.add_space(8.0);
                    ui.add(egui::Spinner::new().size(18.0));
                    ui.label(body("Recherche de ta position…", 13.5));
                });
            }
        }
        if gps && !locating && choice_row(ui, Glyph::Locate, "Ma position", "Utiliser le GPS").clicked() {
            act = Some(Act::Locate);
        }
        if let Some(m) = &locate_msg {
            ui.label(RichText::new(m).color(DANGER).size(12.5));
        }
        if choice_row(ui, Glyph::MapPin, "Choisir sur la carte", "Déplace la carte et place le repère").clicked() {
            act = Some(Act::Pin);
        }
        if !typing {
            for (letter, label, saved) in [("M", "Maison", self.store.home.clone()), ("T", "Travail", self.store.work.clone())] {
                if let Some(s) = saved
                    && choice_row(ui, Glyph::Letter(letter), label, &short_label(&s.label)).clicked()
                {
                    act = Some(Act::Place(Place { label: s.label, lat: s.lat, lon: s.lon }));
                }
            }
            let recents: Vec<Saved> = self.store.destinations.iter().take(5).cloned().collect();
            if !recents.is_empty() {
                ui.add_space(6.0);
                ui.label(bold("Récents", 14.0));
            }
            for s in recents {
                if choice_row(ui, Glyph::Recent, &short_label(&s.label), "").clicked() {
                    act = Some(Act::Place(Place { label: s.label, lat: s.lat, lon: s.lon }));
                }
            }
        }
        let ctx = ui.ctx().clone();
        match act {
            Some(Act::Pick(s)) => {
                self.endpoint(which).pick(s);
                self.after_pick(&ctx, which);
            }
            Some(Act::Place(p)) => {
                *self.endpoint(which) = Endpoint::with_place(p);
                self.after_pick(&ctx, which);
            }
            Some(Act::Locate) => {
                self.start_locating(which);
            }
            Some(Act::Pin) => {
                self.pin_for = Some(which);
                self.active = None;
                ctx.memory_mut(|m| m.surrender_focus(which.id()));
            }
            Some(Act::Retry) => {
                let e = self.endpoint(which);
                e.last_query.clear();
                e.edited = Some(Instant::now() - Duration::from_secs(1));
            }
            None => {}
        }
    }

    pub(super) fn plan_panel(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if !self.plan_entered {
            self.enter_plan();
        }
        if self.header(
            ui,
            "Ton trajet",
            Some(match self.assign {
                Some("home") => "Enregistre l'adresse de ta maison".to_string(),
                Some(_) => "Enregistre l'adresse de ton travail".to_string(),
                None => format!("{} · {}", self.profile.name, euros(self.profile.price).replace(" €", " €/L")),
            }),
            true,
        ) {
            self.screen = Screen::Home;
            self.active = None;
            self.assign = None;
            return;
        }
        ui.add_space(10.0);
        // Les deux champs, avec le bouton d'inversion à droite.
        let block =
            egui::Frame::new().fill(SURFACE2()).corner_radius(CornerRadius::same(18)).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                let rows_w = (ui.available_width() - 44.0 - ui.spacing().item_spacing.x).max(120.0);
                ui.horizontal(|ui| {
                    let (a, b) = ui
                        .vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            let a = self.endpoint_row(ui, Which::From, rows_w);
                            let b = self.endpoint_row(ui, Which::To, rows_w);
                            (a, b)
                        })
                        .inner;
                    ui.painter().line_segment(
                        [Pos2::new(a.left() + 20.0, a.center().y + 10.0), Pos2::new(b.left() + 20.0, b.center().y - 10.0)],
                        Stroke::new(2.0, LINE()),
                    );
                    ui.vertical(|ui| {
                        ui.add_space(24.0);
                        let (rect, sw) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
                        ui.painter().circle(
                            rect.center(),
                            18.0,
                            if sw.hovered() { ACCENT_SOFT() } else { SURFACE() },
                            Stroke::new(1.0, LINE()),
                        );
                        icons::swap(ui.painter(), rect.center(), 7.0, TEXT());
                        if sw.on_hover_text("Inverser départ et arrivée").clicked() {
                            std::mem::swap(&mut self.from, &mut self.to);
                            if self.active.is_some() {
                                self.active = None;
                            }
                        }
                    });
                });
            });
        let block_rect = block.response.rect;
        ui.add_space(6.0);
        let list_top = ui.cursor().top();
        let browsing = self.active.is_some() && self.job.is_none();
        if browsing && let Some(which) = self.active {
            self.choices_ui(ui, which);
            // Un clic hors des champs et de la liste ferme la liste (sans la fermer avant le clic sur une ligne).
            let list_rect =
                Rect::from_min_max(Pos2::new(block_rect.left(), list_top), Pos2::new(block_rect.right(), ui.min_rect().bottom()));
            let outside = ctx.input(|i| {
                i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| !block_rect.contains(p) && !list_rect.contains(p))
            });
            if outside || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.active = None;
                ctx.memory_mut(|m| {
                    m.surrender_focus(Which::From.id());
                    m.surrender_focus(Which::To.id());
                });
            }
            return;
        }
        if let Some(d) = &self.to.place
            && let Some(t) = self.store.last_trip_to(d.lat, d.lon)
            && t.saving_available
            && t.saving > 0.005
        {
            ui.add_space(2.0);
            egui::Frame::new().fill(ECO_SOFT()).corner_radius(CornerRadius::same(12)).inner_margin(egui::Margin::symmetric(10, 6)).show(
                ui,
                |ui| {
                    ui.label(
                        RichText::new(format!("La dernière fois, tu as gagné {}. Je compare les trois routes.", euros(t.saving)))
                            .size(13.0)
                            .color(ECO_INK())
                            .family(bold_family()),
                    );
                },
            );
        }
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
            let p = &mut self.profile;
            for (label, flag) in [
                ("Sans péage", &mut p.no_tolls),
                ("Sans autoroute", &mut p.no_highways),
                ("Gros axes", &mut p.force_main_axes),
                ("Extremiling", &mut p.extreme),
            ] {
                if theme::chip(ui, label, *flag).clicked() {
                    *flag = !*flag;
                }
            }
        });
        ui.add_space(8.0);
        if let Some(j) = &self.job {
            self.progress_block(ui, j.progress.clone(), j.started.elapsed().as_secs());
            ui.add_space(6.0);
            if theme::secondary_button(ui, "Annuler").clicked() {
                j.cancel.store(true, Ordering::Relaxed);
                self.abort.abort();
            }
        } else {
            if self.maps_job.is_some() || !self.map_need.is_empty() {
                self.maps_card(ui);
                return;
            }
            let ready = self.from.place.is_some() && self.to.place.is_some();
            if theme::primary_button(ui, "Comparer", ready).clicked() {
                if ready {
                    self.start(ctx);
                } else {
                    let w = if self.to.place.is_none() { Which::To } else { Which::From };
                    self.focus_req = Some(w);
                    self.active = Some(w);
                }
            }
            if let Some(e) = &self.error {
                ui.add_space(4.0);
                ui.label(RichText::new(e).color(DANGER).size(13.5));
            }
            ui.add_space(2.0);
            let hint = if self.from.place.is_none() {
                "Choisis d'abord ton point de départ."
            } else if self.to.place.is_none() {
                "Choisis maintenant ton arrivée."
            } else {
                "Éco, Compromis et Rapide : durée, carburant et péages comparés."
            };
            ui.label(body(hint, 12.5));
        }
    }

    /// Les cartes de routage du trajet manquent : proposer le téléchargement de ces tuiles seulement.
    fn maps_card(&mut self, ui: &mut egui::Ui) {
        let dir = segments_dir();
        egui::Frame::new().fill(ACCENT_SOFT()).corner_radius(CornerRadius::same(16)).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(job) = &self.maps_job {
                ui.label(bold("Téléchargement des cartes…", 16.0));
                ui.label(body(job.progress.lock().unwrap().clone(), 13.0));
                ui.add_space(6.0);
                if theme::secondary_button(ui, "Annuler").clicked() {
                    job.cancel.store(true, Ordering::Relaxed);
                    self.map_then_plan = false;
                }
                return;
            }
            let mb = crate::maps::estimate_bytes(&dir, &self.map_need) / 1_000_000;
            let n = self.map_need.len();
            ui.label(bold("Il manque des cartes pour ce trajet", 16.0));
            ui.label(body(
                format!(
                    "{n} carte{} à télécharger, environ {mb} Mo. Le Wi-Fi est conseillé. Elles restent ensuite sur l'appareil : plus besoin de réseau pour calculer.",
                    if n > 1 { "s" } else { "" }
                ),
                13.0,
            ));
            ui.add_space(8.0);
            if theme::primary_button(ui, "Télécharger et comparer", true).clicked() {
                self.maps_msg = None;
                self.map_then_plan = true;
                self.maps_job = Some(crate::maps::Job::spawn(dir.clone(), None, self.map_need.clone(), ui.ctx().clone()));
            }
            ui.add_space(4.0);
            if theme::secondary_button(ui, "Plus tard").clicked() {
                self.map_need.clear();
            }
        });
        if let Some(Err(e)) = &self.maps_msg {
            ui.add_space(6.0);
            ui.label(RichText::new(e).color(DANGER).size(13.0));
        }
    }

    /// Mode « placer le repère » : la carte reste libre, le repère est fixe au centre, une carte confirme.
    pub(super) fn pin_ui(&mut self, ctx: &egui::Context, rect: Rect, wide: bool) {
        let Some(which) = self.pin_for else { return };
        let c = rect.center();
        egui::Area::new(egui::Id::new("pin-marker")).fixed_pos(c).pivot(Align2::CENTER_CENTER).interactable(false).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(60.0), Sense::hover());
            let col = if which == Which::From { ACCENT() } else { DANGER };
            let tip = r.center();
            ui.painter().circle_filled(tip + Vec2::new(0.0, 2.0), 5.0, Color32::from_black_alpha(50));
            ui.painter().line_segment([tip, tip + Vec2::new(0.0, -20.0)], Stroke::new(3.0, col));
            ui.painter().circle_filled(tip + Vec2::new(0.0, -26.0), 11.0, col);
            ui.painter().circle_filled(tip + Vec2::new(0.0, -26.0), 4.0, Color32::WHITE);
        });
        let (pos, pivot, width) = if wide {
            (rect.left_top() + Vec2::new(16.0, 16.0), Align2::LEFT_TOP, PANEL_W)
        } else {
            (rect.left_bottom() + Vec2::new(10.0, -10.0), Align2::LEFT_BOTTOM, rect.width() - 20.0)
        };
        egui::Area::new(egui::Id::new("pin-card")).fixed_pos(pos).pivot(pivot).order(egui::Order::Middle).show(ctx, |ui| {
            theme::card().show(ui, |ui| {
                ui.set_width(width - 32.0);
                ui.label(xbold(format!("Place {}", which.name()), 20.0));
                ui.label(body("Déplace la carte : le repère reste au centre.", 13.5));
                ui.add_space(8.0);
                if theme::primary_button(ui, "Confirmer ce point", true).clicked() {
                    let ll = self.map.screen_to_latlon(rect, c);
                    self.pin_for = None;
                    self.set_point(ctx, which, ll);
                    self.after_pick(ctx, which);
                }
                ui.add_space(4.0);
                if theme::secondary_button(ui, "Annuler").clicked() {
                    self.pin_for = None;
                    self.screen = Screen::Plan;
                    self.focus_req = Some(which);
                    self.active = Some(which);
                }
            });
        });
    }
}

/// Libellé court pour les listes : coupe au-delà de la première virgule seulement quand c'est long.
fn short_label(s: &str) -> String {
    s.to_string()
}
