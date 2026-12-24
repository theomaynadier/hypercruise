//! Mise en page des écrans, comme l'app d'origine : panneau glissant à crans posé sur la carte (accueil, menu,
//! choix), carte flottante en haut (« Ton trajet »), pages entières pour le reste. Sur grand écran, une colonne
//! à gauche remplace le panneau.

use super::*;
use crate::glyphs;

/// Hauteur de la zone de la poignée.
const GRIP: f32 = 26.0;

/// Panneau glissant : cran courant et déplacement du doigt en cours.
#[derive(Default)]
pub(super) struct Sheet {
    pub(super) screen: Option<Screen>,
    pub(super) snap: usize,
    drag: f32,
}

enum Layout {
    /// Hauteurs des crans, du plus bas au plus haut, et cran d'ouverture.
    Sheet(Vec<f32>, usize),
    TopCard,
    Page,
}

/// Bouton rond gris des en-têtes de panneau.
pub(super) fn soft_round(ui: &mut egui::Ui, glyph: char) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
    ui.painter().circle_filled(rect.center(), 22.0, if resp.hovered() { ACCENT_SOFT() } else { SURFACE2() });
    theme::icon(ui.painter(), rect.center(), glyph, 20.0, TEXT());
    resp
}

impl App {
    fn layout(&self, h: f32) -> Layout {
        match self.screen {
            Screen::Home => Layout::Sheet(vec![152.0, (h * 0.585).clamp(330.0, 520.0), h * 0.82], 1),
            Screen::Choice => Layout::Sheet(vec![self.choice_height(), h * 0.9], 0),
            Screen::Menu => Layout::Sheet(vec![(h * 0.74).min(640.0)], 0),
            Screen::Plan if self.active.is_some() => Layout::Page,
            Screen::Plan => Layout::TopCard,
            _ => Layout::Page,
        }
    }

    fn screen_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match self.screen {
            Screen::Home => self.home_panel(ui),
            Screen::Plan => self.plan_panel(ui, ctx),
            Screen::Choice => self.choice_panel(ui),
            Screen::Menu => self.menu_panel(ui),
            Screen::Settings => self.settings_panel(ui),
            Screen::Bilan => self.bilan_panel(ui),
            Screen::History => self.history_panel(ui),
            Screen::Detail => self.detail_panel(ui),
            Screen::Garage => self.garage_panel(ui),
        }
    }

    /// Le panneau de l'écran courant ; rend la hauteur de carte qu'il cache en bas.
    pub(super) fn panel(&mut self, ctx: &egui::Context, rect: Rect, wide: bool) -> f32 {
        if wide {
            self.column(ctx, rect);
            return 0.0;
        }
        match self.layout(rect.height()) {
            Layout::Sheet(snaps, first) => self.sheet_ui(ctx, rect, &snaps, first),
            Layout::TopCard => {
                self.top_card(ctx, rect);
                0.0
            }
            Layout::Page => {
                self.page(ctx, rect);
                0.0
            }
        }
    }

    fn sheet_ui(&mut self, ctx: &egui::Context, rect: Rect, snaps: &[f32], first: usize) -> f32 {
        if self.sheet.screen != Some(self.screen) {
            // `HC_SNAP=2` ouvre le panneau à un cran donné (captures d'écran).
            let snap = std::env::var("HC_SNAP").ok().and_then(|v| v.parse().ok()).unwrap_or(first);
            self.sheet = Sheet { screen: Some(self.screen), snap, drag: 0.0 };
        }
        self.sheet.snap = self.sheet.snap.min(snaps.len() - 1);
        let (low, high) = (snaps[0], *snaps.last().unwrap_or(&snaps[0]));
        let target = snaps[self.sheet.snap];
        let id = egui::Id::new(("sheet", self.screen as u8));
        let rest = ctx.animate_value_with_time(id.with("h"), target, 0.22);
        let height = (rest + self.sheet.drag).clamp(low.min(high) * 0.9, high).min(rect.height());
        if self.screen == Screen::Menu {
            // Voile derrière le menu : un appui dessus le ferme.
            egui::Area::new(id.with("veil")).order(egui::Order::Middle).fixed_pos(rect.min).show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(rect.size(), Sense::click());
                ui.painter().rect_filled(r, 0.0, Color32::from_black_alpha(110));
                if resp.clicked() {
                    self.screen = Screen::Home;
                }
            });
        }
        let top_left = Pos2::new(rect.left(), rect.bottom() - height);
        egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(top_left).constrain(false).show(ctx, |ui| {
            // La zone entière capte les gestes : la carte ne bouge pas dessous.
            let (area, _) = ui.allocate_exact_size(Vec2::new(rect.width(), height), Sense::click_and_drag());
            let round = CornerRadius { nw: 28, ne: 28, sw: 0, se: 0 };
            ui.painter().add(theme::card_shadow().as_shape(area, round));
            // Jusqu'en bas de l'écran, sous la barre de navigation d'Android.
            let full = ctx.viewport_rect();
            let to_edge = Rect::from_min_max(area.min, Pos2::new(area.right(), full.bottom().max(area.bottom())));
            ui.painter().with_clip_rect(full).rect_filled(to_edge, round, SURFACE());
            let bar = Rect::from_center_size(Pos2::new(area.center().x, area.top() + 13.0), Vec2::new(42.0, 5.0));
            ui.painter().rect_filled(bar, CornerRadius::same(3), LINE());
            let grip = Rect::from_min_size(area.min, Vec2::new(area.width(), 64.0));
            let grip = ui.interact(grip, id.with("grip"), Sense::click_and_drag());
            if grip.dragged() {
                self.sheet.drag -= grip.drag_delta().y;
            }
            if grip.drag_stopped() {
                let fling = -ui.input(|i| i.pointer.velocity().y) * 0.12;
                let wanted = rest + self.sheet.drag + fling;
                let best = (0..snaps.len()).min_by(|&a, &b| (snaps[a] - wanted).abs().total_cmp(&(snaps[b] - wanted).abs()));
                ui.ctx().clear_animations();
                ui.ctx().animate_value_with_time(id.with("h"), height, 0.0);
                self.sheet.snap = best.unwrap_or(0);
                self.sheet.drag = 0.0;
            } else if grip.clicked() && snaps.len() > 1 {
                self.sheet.snap = if self.sheet.snap + 1 == snaps.len() { first.min(snaps.len() - 2) } else { self.sheet.snap + 1 };
            }
            let footer = if self.screen == Screen::Choice { 78.0 } else { 0.0 };
            let inner = Rect::from_min_max(area.min + Vec2::new(18.0, GRIP), area.max - Vec2::new(18.0, footer));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            child.set_clip_rect(inner.expand2(Vec2::new(8.0, 0.0)));
            let ctx = child.ctx().clone();
            egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).scroll_bar_visibility(HIDDEN).show(&mut child, |ui| {
                ui.set_width(inner.width());
                self.screen_ui(ui, &ctx);
                ui.add_space(14.0);
            });
            if footer > 0.0 {
                let r = Rect::from_min_max(Pos2::new(inner.left(), inner.bottom() + 4.0), Pos2::new(inner.right(), area.bottom()));
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
                self.choice_footer(&mut child);
            }
        });
        height
    }

    /// Carte flottante en haut de l'écran (« Ton trajet »).
    fn top_card(&mut self, ctx: &egui::Context, rect: Rect) {
        let w = rect.width() - 28.0;
        let max = rect.height() - 100.0;
        egui::Area::new(egui::Id::new("top-card")).order(egui::Order::Foreground).fixed_pos(rect.min + Vec2::new(14.0, 82.0)).show(
            ctx,
            |ui| {
                theme::card().corner_radius(CornerRadius::same(28)).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_width(w - 24.0);
                    // Sinon la hauteur de l'image précédente borne le contenu qui grandit.
                    ui.set_max_height(max);
                    let ctx = ui.ctx().clone();
                    egui::ScrollArea::vertical().max_height(max).scroll_bar_visibility(HIDDEN).show(ui, |ui| self.screen_ui(ui, &ctx));
                });
            },
        );
    }

    /// Page entière (recherche, bilan, réglages…).
    fn page(&mut self, ctx: &egui::Context, rect: Rect) {
        let id = egui::Id::new(("page", self.screen as u8));
        egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(rect.min).constrain(false).show(ctx, |ui| {
            let (area, _) = ui.allocate_exact_size(rect.size(), Sense::click_and_drag());
            let full = ctx.viewport_rect();
            let color = if self.screen == Screen::Plan { SURFACE() } else { PAGE() };
            ui.painter().with_clip_rect(full).rect_filled(full.union(area), 0.0, color);
            let inner = area.shrink2(Vec2::new(18.0, 12.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
            let ctx = child.ctx().clone();
            egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).scroll_bar_visibility(HIDDEN).show(&mut child, |ui| {
                ui.set_width(inner.width());
                self.screen_ui(ui, &ctx);
                ui.add_space(24.0);
            });
        });
    }

    /// Grand écran : une colonne à gauche, à la hauteur de son contenu.
    fn column(&mut self, ctx: &egui::Context, rect: Rect) {
        let max_h = rect.height() - 32.0;
        let id = ("panel", self.screen as u8, self.job.is_some());
        egui::Window::new("panel")
            .id(egui::Id::new(id))
            .title_bar(false)
            .auto_sized()
            .movable(false)
            .fixed_pos(rect.left_top() + Vec2::splat(16.0))
            .max_width(PANEL_W)
            .max_height(max_h)
            .order(egui::Order::Middle)
            .frame(theme::card())
            .show(ctx, |ui| {
                ui.set_width(PANEL_W - 32.0);
                let ctx = ui.ctx().clone();
                let footer = if self.screen == Screen::Choice { 74.0 } else { 0.0 };
                egui::ScrollArea::vertical().id_salt(id).max_height(max_h - 40.0 - footer).auto_shrink([false, true]).show(ui, |ui| {
                    ui.set_width(PANEL_W - 32.0);
                    self.screen_ui(ui, &ctx);
                });
                if footer > 0.0 {
                    self.choice_footer(ui);
                }
            });
    }

    /// Mascotte (menu) en haut à gauche, commandes de carte à droite, au-dessus du panneau.
    pub(super) fn map_controls(&mut self, ctx: &egui::Context, rect: Rect, hidden: f32, wide: bool, show_routes: bool) {
        if !wide && matches!(self.screen, Screen::Home | Screen::Plan | Screen::Choice | Screen::Menu) && self.active.is_none() {
            egui::Area::new(egui::Id::new("mascot-menu")).fixed_pos(rect.min + Vec2::splat(16.0)).show(ctx, |ui| {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::click());
                let c = Pos2::new(r.left() + 26.0, r.top() + 26.0);
                ui.painter().circle_filled(c + Vec2::new(0.0, 4.0), 26.0, Color32::from_black_alpha(26));
                ui.painter().circle_filled(c, 26.0, ACCENT());
                self.paint_mascot(ui.painter(), c, 38.0);
                let b = Pos2::new(r.left() + 44.0, r.top() + 42.0);
                ui.painter().circle_filled(b, 10.0, SURFACE());
                theme::icon(ui.painter(), b, glyphs::MORE, 13.0, TEXT());
                if resp.on_hover_text("Menu").clicked() {
                    self.screen = Screen::Menu;
                }
            });
        }
        if !wide && rect.height() - hidden < 230.0 {
            return; // panneau déplié : la carte n'est presque plus visible
        }
        let mut buttons: Vec<(char, &str)> = Vec::new();
        if platform::location().is_some() || self.store.home.is_some() {
            buttons.push((glyphs::LOCATE, "Me centrer"));
        }
        if show_routes {
            buttons.push((glyphs::EXPAND, "Voir tout le trajet"));
        }
        if buttons.is_empty() && !wide {
            return;
        }
        let at = Pos2::new(rect.right() - 14.0, rect.bottom() - hidden - if hidden > 0.0 { 22.0 } else { 28.0 });
        egui::Area::new(egui::Id::new("map-buttons")).fixed_pos(at).pivot(Align2::RIGHT_BOTTOM).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            if wide {
                if theme::round_button(ui, 46.0, |p, c| icons::plus(p, c, 8.0, TEXT())).clicked() {
                    self.map.zoom_by(1.0);
                }
                if theme::round_button(ui, 46.0, |p, c| icons::minus(p, c, 8.0, TEXT())).clicked() {
                    self.map.zoom_by(-1.0);
                }
            }
            for (glyph, tip) in buttons {
                let r = theme::round_button(ui, 50.0, |p, c| theme::icon(p, c, glyph, 22.0, TEXT())).on_hover_text(tip);
                if r.clicked() && glyph == glyphs::EXPAND {
                    self.fit_pending = true;
                } else if r.clicked() {
                    self.center_on_me();
                }
            }
        });
    }

    /// Centre la carte : dernière position connue, sinon on demande un point GPS, sinon la maison.
    fn center_on_me(&mut self) {
        if platform::location().is_some() {
            self.center_next = true;
            self.start_locating(Which::From);
        } else if let Some(h) = &self.store.home {
            self.map.set_view([h.lat, h.lon], 14.0);
        }
    }

    pub(super) fn paint_mascot(&mut self, p: &egui::Painter, at: Pos2, size: f32) {
        self.mascot.draw(p, at, size, self.store.skin());
    }

    /// Repères Maison et Travail sur la carte (goutte colorée et étiquette).
    pub(super) fn place_pins(&self, p: &egui::Painter, rect: Rect) {
        for (saved, name, glyph, color) in
            [(&self.store.home, "Maison", glyphs::HOME, HOME_PLACE()), (&self.store.work, "Travail", glyphs::WORK, WORK_PLACE())]
        {
            let Some(s) = saved else { continue };
            let tip = self.map.project(rect, [s.lat, s.lon]);
            if !rect.expand(40.0).contains(tip) {
                continue;
            }
            let c = tip - Vec2::new(0.0, 24.0);
            for (grow, col) in [(3.0, Color32::WHITE), (0.0, color)] {
                let r = 15.0 + grow;
                p.add(egui::Shape::convex_polygon(
                    vec![c + Vec2::new(-r * 0.8, r * 0.6), c + Vec2::new(r * 0.8, r * 0.6), tip + Vec2::new(0.0, grow * 0.6)],
                    col,
                    Stroke::NONE,
                ));
                p.circle_filled(c, r, col);
            }
            theme::icon(p, c, glyph, 17.0, Color32::WHITE);
            let g = p.layout_no_wrap(name.to_string(), FontId::new(12.5, bold_family()), TEXT());
            let label = Rect::from_center_size(tip + Vec2::new(0.0, 15.0), g.size() + Vec2::new(16.0, 8.0));
            p.rect_filled(label, CornerRadius::same(12), SURFACE());
            p.galley(label.center() - g.size() / 2.0, g, TEXT());
        }
    }
}

const HIDDEN: egui::scroll_area::ScrollBarVisibility = egui::scroll_area::ScrollBarVisibility::AlwaysHidden;
