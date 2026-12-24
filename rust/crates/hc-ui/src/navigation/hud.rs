//! Écran de guidage : bandeau de manœuvre, vitesse, carte du bas, panneau « Navigation », feuille de route,
//! péages et bilan d'arrivée. Pendant la conduite, rien d'autre que le guidage : la fête attend l'arrivée.

use super::*;
use crate::app::euros;
use crate::glyphs;
use crate::mascot::Mascot;
use hc_core::rewards;

/// Ce que l'écran demande à l'application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Quit,
    /// Arrêter le recalcul en cours : la route actuelle reste en place.
    CancelReroute,
    ToggleVoice,
    ToggleRadars,
    Toggle3d,
}

/// Panneau ouvert par-dessus la carte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    None,
    Menu,
    Modes,
    Steps,
    Tolls,
}

const ALERT: Color32 = Color32::from_rgb(0xE1, 0x1D, 0x48);

/// Dégradé horizontal dans un rectangle arrondi (bandeau de manœuvre).
fn gradient(p: &Painter, r: Rect, radius: f32, left: Color32, right: Color32) {
    p.rect_filled(r, radius, left);
    let r = r.shrink(0.5);
    let mut mesh = egui::Mesh::default();
    let color = |x: f32| theme::mix(left, right, ((x - r.left()) / r.width()).clamp(0.0, 1.0));
    mesh.colored_vertex(r.center(), color(r.center().x));
    let corners = [(r.right_top(), -1.0, 1.0), (r.right_bottom(), -1.0, -1.0), (r.left_bottom(), 1.0, -1.0), (r.left_top(), 1.0, 1.0)];
    for (i, (corner, sx, sy)) in corners.into_iter().enumerate() {
        let c = corner + Vec2::new(sx, sy) * radius;
        for k in 0..=8 {
            let a = (i as f32 - 1.0 + k as f32 / 8.0) * std::f32::consts::FRAC_PI_2;
            let v = c + Vec2::new(a.cos(), a.sin()) * radius;
            mesh.colored_vertex(v, color(v.x));
        }
    }
    let n = mesh.vertices.len() as u32 - 1;
    for i in 1..=n {
        mesh.add_triangle(0, i, i % n + 1);
    }
    p.add(mesh);
}

fn text(p: &Painter, at: Pos2, align: Align2, s: impl ToString, size: f32, family: egui::FontFamily, color: Color32) -> Rect {
    p.text(at, align, s, FontId::new(size, family), color)
}

/// Rangée : pictogramme, titre, sous-titre, chevron.
fn row(ui: &mut egui::Ui, glyph: char, title: &str, sub: &str) -> egui::Response {
    crate::app::menu_row(ui, glyph, title, sub)
}

impl NavSession {
    pub(super) fn draw_banner(&mut self, ui: &mut egui::Ui, l: &Layout, g: &Guidance) -> Option<Act> {
        let p = &ui.painter_at(l.rect);
        let top = l.top;
        // Pastilles glissées sous le bandeau : route actuelle, manœuvre suivante.
        let mut x = top.left() + 14.0;
        let road = if g.road_ref.is_empty() { road_label(&g.road_class) } else { g.road_ref.clone() };
        let pill = |x: f32, w: f32| Rect::from_min_size(Pos2::new(x, top.bottom() - 14.0), Vec2::new(w, 46.0));
        if !road.is_empty() {
            let gl = p.layout_no_wrap(road, FontId::new(14.5, bold_family()), Color32::WHITE);
            let r = pill(x, gl.size().x + 26.0);
            p.rect_filled(r, 15.0, BANNER());
            p.galley(Pos2::new(r.left() + 13.0, r.bottom() - 25.0), gl, Color32::WHITE);
            x = r.right() + 6.0;
        }
        if let (Some(t), Some(n)) = (&g.then, &g.next) {
            let gap = (t.distance - n.distance).max(0.0);
            if gap < 400.0 {
                let r = pill(x, 158.0);
                p.rect_filled(r, 15.0, BANNER());
                let y = r.bottom() - 16.0;
                text(p, Pos2::new(r.left() + 13.0, y), Align2::LEFT_CENTER, "Puis", 13.5, bold_family(), BANNER_SUB());
                draw_maneuver(p, Pos2::new(r.left() + 62.0, y), t.kind, Color32::WHITE, 0.42);
                text(p, Pos2::new(r.right() - 13.0, y), Align2::RIGHT_CENTER, fmt_distance(gap), 13.5, bold_family(), Color32::WHITE);
            }
        }
        p.add(theme::card_shadow().as_shape(top, 24.0));
        gradient(p, top, 24.0, BANNER(), BANNER2());
        let tile = Rect::from_min_size(top.min + Vec2::splat(13.0), Vec2::splat(70.0));
        p.rect_filled(tile, 18.0, BLUE);
        let x = tile.right() + 14.0;
        if let Some(m) = &g.next {
            draw_maneuver(p, tile.center(), m.kind, Color32::WHITE, 0.85);
            text(p, Pos2::new(x, top.top() + 36.0), Align2::LEFT_CENTER, fmt_distance(m.distance), 44.0, xbold_family(), Color32::WHITE);
            let mut s = p.layout(m.instruction.clone(), FontId::new(17.5, bold_family()), Color32::WHITE, top.right() - x - 12.0);
            if s.rows.len() > 1 {
                s = p.layout(m.instruction.clone(), FontId::new(14.0, bold_family()), Color32::WHITE, top.right() - x - 12.0);
            }
            p.galley(Pos2::new(x, top.top() + 72.0 - s.size().y / 2.0), s, Color32::WHITE);
            // Avancée vers la manœuvre ; repart de zéro quand la suivante prend la place.
            if m.distance > self.leg + 5.0 || self.leg_text != m.instruction {
                self.leg = m.distance;
                self.leg_text.clone_from(&m.instruction);
            }
        }
        p.hline(top.left() + 16.0..=top.right() - 16.0, top.top() + 95.0, Stroke::new(1.0, Color32::from_white_alpha(26)));
        let status = Pos2::new(top.left() + 16.0, top.top() + 110.0);
        text(p, status, Align2::LEFT_CENTER, self.status_label(), 12.5, bold_family(), BANNER_SUB());
        let bar = Rect::from_min_max(Pos2::new(top.left() + 16.0, top.bottom() - 11.0), Pos2::new(top.right() - 16.0, top.bottom() - 7.0));
        p.rect_filled(bar, 2.0, Color32::from_white_alpha(36));
        let done = g.next.as_ref().map_or(1.0, |m| 1.0 - m.distance / self.leg.max(1.0)).clamp(0.0, 1.0) as f32;
        p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * done, bar.height())), 2.0, BLUE);
        let c = Pos2::new(top.right() - 36.0, top.top() + 38.0);
        let voice = ui.interact(Rect::from_center_size(c, Vec2::splat(48.0)), ui.id().with("voice"), Sense::click());
        p.circle_filled(c, 22.0, Color32::from_white_alpha(if voice.hovered() { 56 } else { 30 }));
        theme::icon(p, c, if self.voice_on { glyphs::SOUND } else { glyphs::MUTED }, 21.0, Color32::WHITE);
        voice.on_hover_text(if self.voice_on { "Couper la voix" } else { "Remettre la voix" }).clicked().then_some(Act::ToggleVoice)
    }

    /// Message bref (recalcul…) et alerte de zone de contrôle, sous le bandeau.
    pub(super) fn draw_notes(&mut self, p: &Painter, l: &Layout) {
        let mut y = l.top.bottom() + 44.0;
        if self.rerouting.is_none() && self.note.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs() >= 6) {
            self.note = None;
        }
        if let Some((n, _)) = &self.note {
            let gl = p.layout(n.clone(), FontId::new(14.0, bold_family()), Color32::WHITE, l.top.width() - 32.0);
            let r = Rect::from_min_size(Pos2::new(l.top.left(), y), gl.size() + Vec2::new(28.0, 16.0));
            p.rect_filled(r, 16.0, ACCENT());
            p.galley(r.min + Vec2::new(14.0, 8.0), gl, Color32::WHITE);
            y = r.bottom() + 8.0;
        }
        if let Some(d) = self.danger {
            let sub = if d.approximate { "Localisation approximative" } else { "Contrôles possibles" };
            let r = Rect::from_min_size(Pos2::new(l.top.left(), y), Vec2::new(l.top.width().min(270.0), 54.0));
            let (bg, fg) = if d.active { (ALERT, Color32::WHITE) } else { (COMP(), Color32::from_rgb(0x14, 0x10, 0x29)) };
            p.add(theme::card_shadow().as_shape(r, 18.0));
            p.rect_filled(r, 18.0, bg);
            theme::icon(p, r.left_center() + Vec2::new(28.0, 0.0), glyphs::RADAR, 24.0, fg);
            let label = format!("Radar · {}", hc_core::danger::label(&d));
            text(p, r.min + Vec2::new(54.0, 18.0), Align2::LEFT_CENTER, label, 15.0, xbold_family(), fg);
            text(p, r.min + Vec2::new(54.0, 37.0), Align2::LEFT_CENTER, sub, 12.5, bold_family(), fg);
        }
    }

    /// Flèche blanche posée sur le tracé, à l'endroit de la prochaine manœuvre.
    pub(super) fn draw_turn(&self, p: &Painter, rect: Rect, map: &MapView, g: &Guidance) {
        let Some(m) = g.next.as_ref().filter(|m| m.kind != 4 && m.distance < 500.0) else { return };
        let at = g.progress + m.distance;
        let pts: Vec<Pos2> =
            (-9..=7).map(|i| map.project(rect, self.route.geom.point_at((at + f64::from(i) * 4.0).clamp(0.0, g.total)))).collect();
        let (Some(&tip), Some(&before)) = (pts.last(), pts.get(pts.len() - 4)) else { return };
        let dir = (tip - before).normalized();
        if !dir.is_finite() || dir == Vec2::ZERO || !rect.expand(60.0).contains(tip) {
            return;
        }
        let n = Vec2::new(-dir.y, dir.x);
        let edge = Color32::from_rgb(0x10, 0x23, 0x5C);
        for (w, head, color) in [(14.0, 20.0, edge), (9.0, 14.5, Color32::WHITE)] {
            p.add(Shape::line(pts.clone(), Stroke::new(w, color)));
            p.circle_filled(pts[0], w / 2.0, color);
            let front = tip + dir * (head * 1.05);
            let back = tip - dir * (head * 0.35);
            p.add(Shape::convex_polygon(vec![front, back + n * head, back - n * head], color, Stroke::NONE));
        }
    }

    pub(super) fn draw_puck(&self, p: &Painter, c: Pos2) {
        // Disque blanc aplati par l'inclinaison de la caméra, flèche bleue dans le sens de la marche.
        let flat = 1.0 - 0.42 * self.pitch.sin();
        let ellipse = |dy: f32, r: f32, color: Color32| {
            p.add(Shape::ellipse_filled(c + Vec2::new(0.0, dy), Vec2::new(r, r * flat), color));
        };
        ellipse(6.0, 25.0, Color32::from_black_alpha(50));
        ellipse(3.0, 25.0, Color32::from_rgb(0xCB, 0xD0, 0xDE));
        ellipse(0.0, 25.0, Color32::WHITE);
        let turn = if self.free { self.heading.to_radians() as f32 } else { 0.0 };
        let at = |x: f32, y: f32| {
            let (s, k) = turn.sin_cos();
            c + Vec2::new(x * k - y * s, (x * s + y * k) * flat)
        };
        p.add(Shape::convex_polygon(vec![at(0.0, -15.0), at(11.0, 12.0), at(0.0, 7.0)], BLUE, Stroke::NONE));
        p.add(Shape::convex_polygon(
            vec![at(0.0, -15.0), at(0.0, 7.0), at(-11.0, 12.0)],
            theme::mix(BLUE, Color32::WHITE, 0.15),
            Stroke::NONE,
        ));
    }

    /// Vitesse, conseil du mode et limitation.
    pub(super) fn draw_speed(&self, p: &Painter, l: &Layout, g: &Guidance) {
        let speed = if self.paused || g.arrived { 0.0 } else { self.cruise_kmh() };
        let sa = speed_advice(&self.route, g.progress, speed);
        let state = match sa.state {
            SpeedState::Orange => Color32::from_rgb(0xF5, 0x9E, 0x0B),
            SpeedState::Red => ALERT,
            _ => ECO(),
        };
        let advice = sa.advice.map(|a| if sa.over_limit { ("Limite", sa.limit.unwrap_or(a)) } else { (self.advice_label(), a) });
        let w = if advice.is_some() { 122.0 } else { 66.0 };
        let r = Rect::from_min_size(Pos2::new(l.card.left() + 6.0, l.card.top() - 88.0), Vec2::new(w, 62.0));
        p.add(theme::card_shadow().as_shape(r, 24.0));
        p.rect_filled(r, 24.0, SURFACE());
        if let Some((label, v)) = advice {
            let half = Rect::from_min_max(Pos2::new(r.left() + 62.0, r.top()), r.max);
            p.rect_filled(half, CornerRadius { nw: 0, sw: 0, ne: 24, se: 24 }, theme::mix(SURFACE(), state, 0.16));
            let ink = if sa.over_limit { ALERT } else { ECO_INK() };
            text(p, half.center() - Vec2::new(0.0, 15.0), Align2::CENTER_CENTER, label, 12.0, bold_family(), ink);
            text(p, half.center() + Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, format!("{v:.0}"), 25.0, xbold_family(), ink);
        }
        p.rect_stroke(r, 24.0, Stroke::new(2.0, state), egui::StrokeKind::Inside);
        let c = Pos2::new(r.left() + 33.0, r.center().y);
        text(p, c - Vec2::new(0.0, 6.0), Align2::CENTER_CENTER, format!("{speed:.0}"), 28.0, xbold_family(), TEXT());
        text(p, c + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "km/h", 11.5, bold_family(), TEXT2());
        if let Some(v) = g.limit {
            let c = Pos2::new(r.right() + 29.0, r.center().y);
            p.circle(c, 19.0, Color32::WHITE, Stroke::new(4.5, ALERT));
            text(p, c, Align2::CENTER_CENTER, v, 16.0, xbold_family(), Color32::from_rgb(0x14, 0x10, 0x29));
        }
    }

    fn advice_label(&self) -> &'static str {
        match self.intent {
            Intent::Eco => "Éco",
            Intent::Compromise => "Conseil",
            Intent::Fast => "Rapide",
        }
    }

    /// Carte du bas : arrivée, mode, temps restant, gain en cours, menu.
    pub(super) fn draw_bottom(&mut self, ui: &mut egui::Ui, l: &Layout, g: &Guidance) {
        let p = &ui.painter_at(l.rect);
        let card = l.card;
        p.add(theme::card_shadow().as_shape(card, 26.0));
        p.rect_filled(card, 26.0, theme::mix(SURFACE(), self.color, 0.06));
        p.rect_stroke(card, 26.0, Stroke::new(1.6, theme::mix(self.color, SURFACE(), 0.4)), egui::StrokeKind::Inside);
        let eta = chrono::Local::now() + chrono::Duration::seconds(g.remaining_s as i64);
        let x = card.left() + 22.0;
        text(p, Pos2::new(x, card.top() + 28.0), Align2::LEFT_CENTER, eta.format("%H:%M"), 28.0, xbold_family(), TEXT());
        let (ink, soft, glyph) = match self.intent {
            Intent::Eco => (ECO_INK(), ECO_SOFT(), glyphs::LEAF),
            Intent::Compromise => (COMP_INK(), COMP_SOFT(), glyphs::BALANCE),
            Intent::Fast => (FAST_INK(), FAST_SOFT(), glyphs::SPEED),
        };
        let gl = p.layout_no_wrap(self.title.clone(), FontId::new(13.0, xbold_family()), ink);
        let chip = Rect::from_min_size(Pos2::new(x, card.top() + 47.0), Vec2::new(gl.size().x + 32.0, 22.0));
        p.rect_filled(chip, 11.0, soft);
        theme::icon(p, chip.left_center() + Vec2::new(14.0, 0.0), glyph, 14.0, ink);
        p.galley(Pos2::new(chip.left() + 24.0, chip.center().y - gl.size().y / 2.0), gl, ink);
        let left = format!("{} · {}", duration(g.remaining_s), fmt_distance(g.remaining_m));
        text(p, Pos2::new(chip.right() + 8.0, chip.center().y), Align2::LEFT_CENTER, left, 13.0, bold_family(), TEXT2());
        // Le gain estimé se remplit au fil du trajet ; sans estimation, on le dit.
        let more = Pos2::new(card.right() - 38.0, card.center().y);
        let part = (g.progress / g.total.max(1.0)).clamp(0.0, 1.0);
        let gain = match self.saving {
            Some(s) if s > 0.005 => Some(format!("+{}", euros(s * part))),
            Some(_) => None,
            None => Some("à confirmer".into()),
        };
        if let Some(gain) = gain {
            let size = if self.saving.is_some() { 18.0 } else { 12.5 };
            let gl = p.layout_no_wrap(gain, FontId::new(size, xbold_family()), ECO_INK());
            let w = gl.size().x.max(76.0) + 20.0;
            let r = Rect::from_min_max(Pos2::new(more.x - 32.0 - w, card.top() + 13.0), Pos2::new(more.x - 32.0, card.bottom() - 13.0));
            p.rect_filled(r, 17.0, ECO_SOFT());
            p.galley(Pos2::new(r.center().x - gl.size().x / 2.0, r.top() + 15.0 - gl.size().y / 2.0 + 2.0), gl, ECO_INK());
            text(p, Pos2::new(r.center().x, r.bottom() - 13.0), Align2::CENTER_CENTER, "gain estimé", 11.5, bold_family(), ECO_INK());
        }
        let resp = ui.interact(Rect::from_center_size(more, Vec2::splat(52.0)), ui.id().with("nav-more"), Sense::click());
        p.circle_filled(more, 25.0, if resp.hovered() { ACCENT_SOFT() } else { SURFACE2() });
        theme::icon(p, more, glyphs::MORE, 20.0, TEXT());
        if resp.on_hover_text("Options du guidage").clicked() {
            self.panel = Panel::Menu;
        }
    }

    /// Boutons ronds à droite : 2D/3D, recentrer, voir tout le trajet.
    pub(super) fn draw_buttons(&mut self, ui: &mut egui::Ui, map: &mut MapView, l: &Layout) -> Option<Act> {
        let p = &ui.painter_at(l.rect);
        let mut act = None;
        let view = if self.view_3d { glyphs::MAP2D } else { glyphs::MAP3D };
        let off = self.free || !self.auto_zoom;
        for (i, (glyph, tip)) in
            [(glyphs::EXPAND, "Voir tout le trajet"), (glyphs::LOCATE, "Me recentrer"), (view, "Vue 2D ou 3D")].into_iter().enumerate()
        {
            let c = Pos2::new(l.rect.right() - 38.0, l.card.top() - 52.0 - i as f32 * 56.0);
            let resp = ui.interact(Rect::from_center_size(c, Vec2::splat(50.0)), ui.id().with(("nav-round", i)), Sense::click());
            p.circle_filled(c + Vec2::new(0.0, 3.0), 24.0, Color32::from_black_alpha(30));
            p.circle_filled(c, 24.0, if resp.hovered() { ACCENT_SOFT() } else { SURFACE() });
            theme::icon(p, c, glyph, 21.0, if i == 1 && off { BLUE } else { TEXT() });
            if resp.on_hover_text(tip).clicked() {
                match i {
                    0 => {
                        self.free = true;
                        map.rotation = 0.0;
                        map.tilt = 0.0;
                        map.fit(&self.points, l.rect.size(), Vec2::new(60.0, l.rect.height() * 0.24));
                        self.zoom = map.zoom;
                    }
                    1 => {
                        self.free = false;
                        self.auto_zoom = true;
                    }
                    _ => act = Some(Act::Toggle3d),
                }
            }
        }
        act
    }

    /// Panneau « Navigation » et ses pages. Renvoie l'action demandée et le point à montrer sur la carte.
    pub(super) fn draw_panel(
        &mut self,
        ctx: &egui::Context,
        l: &Layout,
        backend: &Arc<Mutex<Backend>>,
        profile: &Profile,
    ) -> (Option<Act>, Option<LatLon>) {
        if self.panel == Panel::None {
            return (None, None);
        }
        let (mut act, mut show) = (None, None);
        egui::Area::new(egui::Id::new("nav-veil")).order(egui::Order::Middle).fixed_pos(l.rect.min).show(ctx, |ui| {
            let (_, resp) = ui.allocate_exact_size(l.rect.size(), Sense::click());
            theme::edge_painter(ui).rect_filled(ctx.viewport_rect(), 0.0, Color32::from_black_alpha(110));
            if resp.clicked() {
                self.panel = Panel::None;
            }
        });
        let tall = matches!(self.panel, Panel::Steps | Panel::Tolls);
        let h = if tall { l.rect.height() * 0.88 } else { (l.rect.height() * 0.8).min(590.0) };
        let w = l.card.width() + 2.0 * (l.card.left() - l.rect.left());
        let area = Rect::from_min_size(Pos2::new(l.rect.left(), l.rect.bottom() - h), Vec2::new(w, h));
        egui::Area::new(egui::Id::new("nav-sheet")).order(egui::Order::Foreground).fixed_pos(area.min).constrain(false).show(ctx, |ui| {
            let (r, _) = ui.allocate_exact_size(area.size(), Sense::click_and_drag());
            theme::edge_painter(ui).rect_filled(theme::to_bottom(ui, r), CornerRadius { nw: 28, ne: 28, sw: 0, se: 0 }, SURFACE());
            let bar = Rect::from_center_size(Pos2::new(r.center().x, r.top() + 12.0), Vec2::new(42.0, 5.0));
            ui.painter().rect_filled(bar, 3.0, LINE());
            let mut ui = ui.new_child(
                egui::UiBuilder::new().max_rect(Rect::from_min_max(r.min + Vec2::new(18.0, 28.0), r.max - Vec2::new(18.0, 8.0))),
            );
            let ui = &mut ui;
            let title = match self.panel {
                Panel::Steps => "Feuille de route",
                Panel::Tolls => "Péages du trajet",
                Panel::Modes => "Changer de mode",
                _ => "Navigation",
            };
            ui.horizontal(|ui| {
                if self.panel != Panel::Menu
                    && theme::round_button(ui, 44.0, |p, c| theme::icon(p, c, glyphs::BACK, 20.0, TEXT())).clicked()
                {
                    self.panel = Panel::Menu;
                }
                ui.label(xbold(title, 24.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if theme::round_button(ui, 44.0, |p, c| theme::icon(p, c, glyphs::CLOSE, 20.0, TEXT())).clicked() {
                        self.panel = Panel::None;
                    }
                });
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().id_salt(title).auto_shrink(false).show(ui, |ui| match self.panel {
                Panel::Steps => show = self.steps_page(ui),
                Panel::Tolls => self.tolls_page(ui),
                Panel::Modes => self.modes_page(ui, backend, profile),
                _ => act = self.menu_page(ui, backend, profile),
            });
        });
        if show.is_some() {
            self.panel = Panel::None;
        }
        (act, show)
    }

    fn menu_page(&mut self, ui: &mut egui::Ui, backend: &Arc<Mutex<Backend>>, profile: &Profile) -> Option<Act> {
        let mut act = None;
        let w = (ui.available_width() - 16.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let busy = self.rerouting.is_some();
            let reroute = if busy { (glyphs::STOP, "Annuler", true) } else { (glyphs::ROUTE, "Recalculer", false) };
            let voice = if self.voice_on { glyphs::SOUND } else { glyphs::MUTED };
            for (i, (glyph, label, on)) in
                [(voice, "Voix", self.voice_on), reroute, (glyphs::RADAR, "Radars", self.danger_on)].into_iter().enumerate()
            {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 78.0), Sense::click());
                let ink = if on { theme::ACCENT_INK() } else { TEXT() };
                ui.painter().rect_filled(r, 18.0, if on { ACCENT_SOFT() } else { SURFACE() });
                let edge = if on { theme::mix(ACCENT(), SURFACE(), 0.5) } else { LINE() };
                ui.painter().rect_stroke(r, 18.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
                theme::icon(ui.painter(), r.center() - Vec2::new(0.0, 11.0), glyph, 25.0, ink);
                text(ui.painter(), r.center() + Vec2::new(0.0, 18.0), Align2::CENTER_CENTER, label, 13.5, bold_family(), ink);
                if resp.clicked() {
                    match i {
                        0 => act = Some(Act::ToggleVoice),
                        2 => act = Some(Act::ToggleRadars),
                        _ => {
                            if busy {
                                self.cancelling = true;
                                act = Some(Act::CancelReroute);
                            } else {
                                self.start_reroute(ui.ctx(), backend, profile);
                            }
                            self.panel = Panel::None;
                        }
                    }
                }
            }
        });
        ui.add_space(6.0);
        if row(ui, glyphs::ROUTE, "Itinéraires", "Changer de mode en route").clicked() {
            self.panel = Panel::Modes;
        }
        let cost = live_cost(&self.route, self.price, self.g.progress);
        let toll = match cost.toll_euros {
            Some(t) if t > 0.005 => format!("{} encore à payer", euros(t)),
            Some(_) if !self.route.toll && !self.route.roads.toll => "Route sans péage".to_string(),
            Some(_) => "Plus rien à payer".to_string(),
            None => "Tarif à confirmer".to_string(),
        };
        if row(ui, glyphs::TOLL, "Péages du trajet", &toll).clicked() {
            self.panel = Panel::Tolls;
        }
        let fuel = format!("{:.1} L · {} de carburant restant estimé", cost.liters, euros(cost.fuel_euros)).replace('.', ",");
        if row(ui, glyphs::LIST, "Feuille de route", &fuel).clicked() {
            self.panel = Panel::Steps;
        }
        if !self.gps {
            ui.add_space(8.0);
            ui.label(bold("Démo", 14.0));
            ui.horizontal_wrapped(|ui| {
                if theme::chip(ui, if self.paused { "Reprendre" } else { "Pause" }, self.paused).clicked() {
                    self.paused = !self.paused;
                }
                for m in [1.0, 4.0, 10.0, 30.0] {
                    if theme::chip(ui, &format!("×{m}"), self.speed_mult == m).clicked() {
                        self.speed_mult = m;
                    }
                }
                if theme::chip(ui, "Sortir de la route", false).clicked() {
                    self.deviate = 140.0;
                    self.panel = Panel::None;
                }
            });
        }
        ui.add_space(12.0);
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::click());
        ui.painter().rect_filled(r, 18.0, if resp.hovered() { FAST_SOFT() } else { SURFACE() });
        ui.painter().rect_stroke(r, 18.0, Stroke::new(1.2, theme::mix(ALERT, SURFACE(), 0.5)), egui::StrokeKind::Inside);
        let t = text(
            ui.painter(),
            r.center() + Vec2::new(12.0, 0.0),
            Align2::CENTER_CENTER,
            "Terminer le trajet",
            16.0,
            xbold_family(),
            FAST_INK(),
        );
        theme::icon(ui.painter(), Pos2::new(t.left() - 16.0, r.center().y), glyphs::CLOSE, 17.0, FAST_INK());
        if resp.clicked() {
            act = Some(Act::Quit);
        }
        act
    }

    /// Même destination, autre façon d'y aller : recalcul depuis la position.
    fn modes_page(&mut self, ui: &mut egui::Ui, backend: &Arc<Mutex<Backend>>, profile: &Profile) {
        for (intent, name, glyph, sub) in [
            (Intent::Eco, "Éco", glyphs::LEAF, "Le moins cher, carburant et péages"),
            (Intent::Compromise, "Compromis", glyphs::BALANCE, "L'autoroute gratuite, les gros péages en moins"),
            (Intent::Fast, "Rapide", glyphs::SPEED, "Le moins long, péages compris"),
        ] {
            let sub = if intent == self.intent { "Mode actuel" } else { sub };
            if row(ui, glyph, name, sub).clicked() && intent != self.intent && self.rerouting.is_none() {
                self.pending_mode = Some((intent, name));
                self.start_reroute(ui.ctx(), backend, profile);
                self.panel = Panel::None;
            }
        }
        ui.add_space(8.0);
        ui.label(body(
            "La route est recalculée depuis ta position. Si aucune route n'est trouvée, la route actuelle reste en place.",
            13.0,
        ));
    }

    fn steps_page(&self, ui: &mut egui::Ui) -> Option<LatLon> {
        let mut pick = None;
        let g = &self.g;
        let rows: Vec<_> = step_rows(&self.route).into_iter().filter(|r| r.at + 12.0 >= g.progress).collect();
        let eta = chrono::Local::now() + chrono::Duration::seconds(g.remaining_s as i64);
        let w = ui.available_width() / 3.0;
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 66.0), Sense::hover());
        ui.painter().rect_filled(r, 20.0, SURFACE2());
        let stats =
            [("Arrivée", eta.format("%H:%M").to_string()), ("Reste", fmt_distance(g.remaining_m)), ("Étapes", rows.len().to_string())];
        for (i, (k, v)) in stats.into_iter().enumerate() {
            let x = r.left() + 16.0 + w * i as f32;
            text(ui.painter(), Pos2::new(x, r.top() + 19.0), Align2::LEFT_CENTER, k, 12.5, bold_family(), TEXT2());
            text(ui.painter(), Pos2::new(x, r.top() + 43.0), Align2::LEFT_CENTER, v, 20.0, xbold_family(), TEXT());
        }
        ui.add_space(6.0);
        for (i, s) in rows.iter().enumerate() {
            let next = i == 0;
            let dist = fmt_distance((s.at - g.progress).max(0.0));
            let gl = ui.painter().layout(s.instruction.clone(), FontId::new(15.0, bold_family()), TEXT(), ui.available_width() - 146.0);
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), gl.size().y.max(18.0) + 38.0), Sense::click());
            if next || resp.hovered() {
                ui.painter().rect_filled(r, 14.0, if next { ECO_SOFT() } else { SURFACE2() });
            }
            let tile = Rect::from_center_size(Pos2::new(r.left() + 32.0, r.center().y), Vec2::splat(40.0));
            ui.painter().rect_filled(tile, 12.0, if next { ECO() } else { SURFACE2() });
            draw_maneuver(ui.painter(), tile.center(), s.kind, if next { Color32::WHITE } else { TEXT() }, 0.52);
            ui.painter().galley(Pos2::new(r.left() + 64.0, r.center().y - gl.size().y / 2.0), gl, TEXT());
            text(ui.painter(), Pos2::new(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, dist, 14.0, bold_family(), TEXT2());
            if resp.clicked() {
                pick = Some(s.point);
            }
        }
        pick
    }

    fn tolls_page(&self, ui: &mut egui::Ui) {
        let quote = self.route.toll_quote.as_ref();
        match quote.filter(|q| q.complete).and_then(|q| q.charges.as_ref()) {
            Some(list) if !list.is_empty() => {
                for c in list {
                    let state = if c.to <= self.g.progress {
                        "passé".to_string()
                    } else {
                        format!("dans {}", fmt_distance(c.to - self.g.progress))
                    };
                    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::hover());
                    let label = if c.label.is_empty() { "Barrière de péage" } else { &c.label };
                    text(ui.painter(), r.left_center() - Vec2::new(0.0, 9.0), Align2::LEFT_CENTER, label, 15.0, bold_family(), TEXT());
                    text(ui.painter(), r.left_center() + Vec2::new(0.0, 11.0), Align2::LEFT_CENTER, state, 12.5, bold_family(), TEXT2());
                    text(ui.painter(), r.right_center(), Align2::RIGHT_CENTER, euros(c.cents / 100.0), 17.0, xbold_family(), TOLL());
                    ui.painter().hline(r.x_range(), r.bottom() + 1.0, Stroke::new(1.0, LINE()));
                }
            }
            _ if !self.route.toll && !self.route.roads.toll || quote.is_some_and(|q| q.complete) => {
                ui.label(bold("Aucun péage à payer sur cette route.", 15.0));
            }
            _ => {
                ui.label(bold("Péages à confirmer : un tarif manque sur cette route.", 15.0));
            }
        }
        ui.add_space(12.0);
        ui.label(bold("Autoroutes et voies rapides", 15.0));
        for r in road_rows(&self.route).iter().filter(|r| r.to >= self.g.progress && matches!(r.class.as_str(), "motorway" | "trunk")) {
            let name = if r.name.is_empty() { road_label(&r.class) } else { r.name.clone() };
            let state = if r.toll { "payante" } else { "gratuite" };
            ui.label(body(format!("{name} · {} · {state}", fmt_distance(r.to - r.from)), 14.0));
        }
    }

    /// Bilan d'arrivée : l'éclair, le gain estimé, les pièces, l'expérience. Vrai quand on touche « Terminer ».
    pub(super) fn draw_arrival(&mut self, ctx: &egui::Context, rect: Rect, mascot: &mut Mascot, store: &Store) -> bool {
        // Seulement à l'arrêt : jamais d'animation devant quelqu'un qui conduit.
        if !self.g.arrived || (self.gps && self.cur_kmh > 5.0) {
            return false;
        }
        let started = *self.arrived_at.get_or_insert_with(Instant::now);
        let t = if store.animations && !self.skip_show { started.elapsed().as_secs_f32() } else { 9.0 };
        if t < 4.0 {
            ctx.request_repaint();
        }
        // Avancée d'une étape de la séquence, adoucie en fin de course.
        let step = |from: f32, to: f32| 1.0 - (1.0 - ((t - from) / (to - from)).clamp(0.0, 1.0)).powi(3);
        let mut quit = false;
        egui::Area::new(egui::Id::new("arrival")).order(egui::Order::Tooltip).fixed_pos(rect.min).constrain(false).show(ctx, |ui| {
            let (all, veil) = ui.allocate_exact_size(rect.size(), Sense::click());
            ui.painter().rect_filled(all, 0.0, Color32::from_black_alpha((step(0.0, 0.5) * 130.0) as u8));
            if veil.clicked() {
                self.skip_show = true;
            }
            let unlocked = self.reward.as_ref().map(|r| r.unlocked.clone()).unwrap_or_default();
            let h: f32 = 500.0 + if unlocked.is_empty() { 0.0 } else { 58.0 };
            let size = Vec2::new((all.width() - 32.0).min(400.0), h.min(all.height() - 24.0));
            let card = Rect::from_center_size(all.center() + Vec2::new(0.0, (1.0 - step(0.0, 0.5)) * 60.0), size);
            let p = ui.painter().clone();
            p.add(theme::card_shadow().as_shape(card, 28.0));
            p.rect_filled(card, 28.0, SURFACE());
            let hero = Rect::from_min_size(card.min, Vec2::new(card.width(), 236.0));
            p.rect_filled(hero, CornerRadius { nw: 28, ne: 28, sw: 0, se: 0 }, HERO());
            // Petit saut de joie quand le total est compté.
            let hop = ((t - 2.7) / 0.5).clamp(0.0, 1.0);
            let jump = (hop * std::f32::consts::PI).sin() * 16.0;
            let center = Pos2::new(card.center().x, card.top() + 74.0 - jump);
            mascot.draw(&p, center, 104.0 * step(0.4, 1.0).max(0.01), store.skin());
            let dest = self.to.get("label").and_then(Value::as_str).unwrap_or("").split(',').next().unwrap_or("").trim().to_string();
            let title = if dest.is_empty() { "Trajet terminé !".to_string() } else { format!("Te voilà à {dest} !") };
            let gl = p.layout(title, FontId::new(17.0, xbold_family()), Color32::WHITE, card.width() - 32.0);
            p.galley(Pos2::new(card.center().x - gl.size().x / 2.0, card.top() + 134.0), gl, Color32::WHITE);
            let k = step(1.1, 2.6);
            let (big, small) = match self.saving {
                Some(s) if s > 0.005 => (format!("+{}", euros(s * f64::from(k))), "économie estimée face au Rapide"),
                Some(_) if self.intent == Intent::Fast => ("Temps gagné".to_string(), "le Rapide sert de référence"),
                Some(_) => ("Mission accomplie".to_string(), "pas d'économie cette fois"),
                None => ("Arrivé !".to_string(), "gain à confirmer, un tarif manque"),
            };
            let pop = 1.0 + 0.12 * (k * std::f32::consts::PI).sin();
            let c = Pos2::new(card.center().x, card.top() + 183.0);
            text(&p, c, Align2::CENTER_CENTER, big, (36.0 * pop).round(), xbold_family(), HERO_MONEY);
            text(&p, c + Vec2::new(0.0, 33.0), Align2::CENTER_CENTER, small, 12.5, bold_family(), HERO_SUB());
            // Pièces qui filent vers la cagnotte du mois.
            let y = hero.bottom() + 28.0;
            if self.saving.is_some_and(|s| s > 0.005) && (1.8..2.8).contains(&t) {
                for i in 0..7 {
                    let u = ((t - 1.8 - i as f32 * 0.07) / 0.5).clamp(0.0, 1.0);
                    if u > 0.0 && u < 1.0 {
                        let from = c + Vec2::new((i as f32 - 3.0) * 26.0, 0.0);
                        let at =
                            from.lerp(Pos2::new(card.right() - 50.0, y), u * u) - Vec2::new(0.0, (u * std::f32::consts::PI).sin() * 34.0);
                        p.circle(at, 7.0, Color32::from_rgb(0xFF, 0xC9, 0x3C), Stroke::new(1.5, Color32::from_rgb(0xC9, 0x8A, 0x00)));
                    }
                }
            }
            let (x, right) = (card.left() + 22.0, card.right() - 22.0);
            let line = |y: f32, k: &str, v: String, color: Color32| {
                text(&p, Pos2::new(x, y), Align2::LEFT_CENTER, k, 14.0, bold_family(), TEXT2());
                text(&p, Pos2::new(right, y), Align2::RIGHT_CENTER, v, 16.0, xbold_family(), color);
            };
            let month = format!("{} / {:.0} €", euros(store.month_saving()), store.goal);
            line(y, "Cagnotte du mois", month, ECO_INK());
            let counted = self.reward.is_some();
            let trips = self.reward.as_ref().map_or(store.completed.len(), |r| r.trips);
            let lv = rewards::level(trips);
            line(y + 32.0, "Ton éclair grandit", if counted { format!("+{} XP", rewards::XP_PER_TRIP) } else { "démo".into() }, ACCENT());
            let bar = Rect::from_min_max(Pos2::new(x, y + 50.0), Pos2::new(right, y + 58.0));
            p.rect_filled(bar, 4.0, SURFACE2());
            let filled = bar.width() * lv.progress * step(2.7, 3.4);
            p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(filled.max(8.0), 8.0)), 4.0, ACCENT());
            text(
                &p,
                Pos2::new(x, y + 73.0),
                Align2::LEFT_CENTER,
                format!("Niveau {} · {}", lv.level, lv.title),
                12.5,
                bold_family(),
                TEXT2(),
            );
            let mut y = y + 96.0;
            if !unlocked.is_empty() {
                let r = Rect::from_min_max(Pos2::new(x, y), Pos2::new(right, y + 46.0));
                p.rect_filled(r, 16.0, COMP_SOFT());
                theme::icon(&p, r.left_center() + Vec2::new(24.0, 0.0), glyphs::FLAG, 20.0, COMP_INK());
                text(
                    &p,
                    r.left_center() + Vec2::new(46.0, 0.0),
                    Align2::LEFT_CENTER,
                    unlocked.join(" · "),
                    14.5,
                    xbold_family(),
                    COMP_INK(),
                );
                y += 58.0;
            }
            let said = match &self.reward {
                _ if !store.jokes => String::new(),
                Some(r) => format!("« {} »", r.line),
                None => "Une démo pour rire : rien n'est compté.".to_string(),
            };
            let gl = p.layout(said, FontId::new(14.5, bold_family()), TEXT().gamma_multiply(step(3.0, 3.5)), right - x);
            p.galley(Pos2::new(x, y), gl, TEXT());
            let r = Rect::from_min_max(Pos2::new(x, card.bottom() - 72.0), Pos2::new(right, card.bottom() - 14.0));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
            quit = theme::primary_button(&mut child, "Terminer", true).clicked();
        });
        quit
    }

    fn status_label(&self) -> &'static str {
        if !self.gps {
            "Démo · position simulée"
        } else if self.gps_lost {
            "GPS perdu · en attente du signal"
        } else if self.last_fix.is_none() {
            match platform::location().map(|l| l.state()) {
                Some(GpsState::Unavailable) => "GPS indisponible",
                _ => "Recherche du GPS…",
            }
        } else if self.matched.is_none() {
            "Hors du trajet"
        } else {
            "GPS actif"
        }
    }
}

/// Rectangles de l'écran de guidage, calculés une fois par image.
pub(super) struct Layout {
    pub rect: Rect,
    pub top: Rect,
    pub card: Rect,
}
