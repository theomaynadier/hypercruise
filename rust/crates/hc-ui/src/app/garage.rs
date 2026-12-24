//! « Mon éclair » : niveau, tenues et succès. Tout se gagne en terminant des trajets, quel que soit le mode.

use super::*;
use crate::glyphs;
use hc_core::rewards::{SKINS, achievements, level, xp_for};

/// Avancée lisible : « 73 / 100 », ou en euros pour les succès d'économies.
fn progress_text(done: f64, target: f64, money: bool) -> String {
    let done = done.min(target);
    if money { format!("{} / {target:.0} €", euros(done)) } else { format!("{done:.0} / {target:.0}") }
}

impl App {
    pub(super) fn garage_panel(&mut self, ui: &mut egui::Ui) {
        if self.header(ui, "Mon éclair", None, true) {
            self.screen = Screen::Menu;
            return;
        }
        ui.add_space(8.0);
        let lv = level(self.store.completed.len());
        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 246.0), Sense::click());
        let p = ui.painter().clone();
        p.rect_filled(r, CornerRadius::same(26), HERO());
        // L'éclair sautille doucement quand on le touche.
        let id = ui.id().with("hop");
        let now = ui.input(|i| i.time);
        if resp.clicked() && self.store.animations {
            ui.data_mut(|d| d.insert_temp(id, now));
        }
        let since = ui.data(|d| d.get_temp::<f64>(id)).map_or(9.0, |t| (now - t) as f32 / 0.5);
        let hop = if since < 1.0 {
            ui.ctx().request_repaint();
            (since * std::f32::consts::PI).sin() * 16.0
        } else {
            0.0
        };
        p.circle_filled(Pos2::new(r.center().x, r.top() + 78.0), 62.0, Color32::from_white_alpha(18));
        self.paint_mascot(&p, Pos2::new(r.center().x, r.top() + 78.0 - hop), 112.0);
        let c = Pos2::new(r.center().x, r.top() + 162.0);
        p.text(c, Align2::CENTER_CENTER, lv.title, FontId::new(24.0, xbold_family()), Color32::WHITE);
        let trips = self.store.completed.len();
        let sub = format!("Niveau {} · {trips} trajet{} ensemble", lv.level, if trips > 1 { "s" } else { "" });
        p.text(c + Vec2::new(0.0, 25.0), Align2::CENTER_CENTER, sub, FontId::new(13.5, bold_family()), HERO_SUB());
        let bar = Rect::from_min_max(Pos2::new(r.left() + 24.0, r.top() + 206.0), Pos2::new(r.right() - 24.0, r.top() + 214.0));
        p.rect_filled(bar, CornerRadius::same(4), Color32::from_white_alpha(40));
        let fill = Rect::from_min_size(bar.min, Vec2::new((bar.width() * lv.progress).max(8.0), 8.0));
        p.rect_filled(fill, CornerRadius::same(4), HERO_MONEY);
        let next = format!("{} XP · niveau {} à {} XP", lv.xp, lv.level + 1, xp_for(lv.level + 1));
        p.text(Pos2::new(r.center().x, r.top() + 229.0), Align2::CENTER_CENTER, next, FontId::new(12.0, bold_family()), HERO_SUB());

        let list = achievements(&self.store.facts());
        ui.add_space(14.0);
        ui.label(xbold("Habille ton petit éclair", 18.0));
        let gap = 10.0;
        let columns = 4;
        let w = (ui.available_width() - gap * (columns - 1) as f32) / columns as f32;
        for skins in SKINS.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for s in skins {
                    let open = self.store.skin_open(s);
                    let worn = self.store.skin().id == s.id;
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, w + 6.0), Sense::click());
                    let p = ui.painter().clone();
                    p.rect_filled(r, CornerRadius::same(18), if worn { ACCENT_SOFT() } else { SURFACE() });
                    let edge = if worn { Stroke::new(2.0, ACCENT()) } else { Stroke::new(1.0, LINE()) };
                    p.rect_stroke(r, CornerRadius::same(18), edge, StrokeKind::Inside);
                    self.mascot.draw(&p, r.center(), w * 0.74, s);
                    if !open {
                        p.rect_filled(r.shrink(1.0), CornerRadius::same(17), SURFACE().gamma_multiply(0.62));
                        let c = Pos2::new(r.right() - 16.0, r.bottom() - 16.0);
                        p.circle_filled(c, 11.0, TEXT2());
                        theme::icon(&p, c, glyphs::LOCK, 13.0, SURFACE());
                    }
                    let need = s.needs.and_then(|n| list.iter().find(|a| a.id == n)).filter(|_| !open);
                    let tip = need.map_or(s.name.to_string(), |a| format!("{} : {}", s.name, a.goal));
                    if resp.on_hover_text(&tip).clicked() {
                        self.skin_tip = Some(tip);
                        if open {
                            self.store.skin = s.id.to_string();
                            self.store.save();
                        }
                    }
                }
            });
        }
        let hint = self.skin_tip.clone().unwrap_or_else(|| "Touche une tenue pour la mettre, ou pour voir comment l'obtenir.".into());
        ui.label(body(hint, 13.0));

        ui.add_space(12.0);
        let got = list.iter().filter(|a| self.has_badge(a)).count();
        ui.label(xbold(format!("Succès · {got} sur {}", list.len()), 18.0));
        for a in &list {
            let done = self.has_badge(a);
            let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 74.0), Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, CornerRadius::same(18), if done { ECO_SOFT() } else { SURFACE() });
            p.rect_stroke(r, CornerRadius::same(18), Stroke::new(1.0, LINE()), StrokeKind::Inside);
            let c = Pos2::new(r.left() + 34.0, r.center().y);
            p.circle_filled(c, 20.0, if done { ECO() } else { SURFACE2() });
            let glyph = if done { glyphs::CHECK } else { glyphs::LOCK };
            theme::icon(p, c, glyph, 20.0, if done { Color32::WHITE } else { TEXT2() });
            let x = r.left() + 66.0;
            p.text(Pos2::new(x, r.top() + 20.0), Align2::LEFT_CENTER, a.name, FontId::new(15.5, xbold_family()), TEXT());
            p.text(Pos2::new(x, r.top() + 40.0), Align2::LEFT_CENTER, a.goal, FontId::new(12.5, FontFamily::Proportional), TEXT2());
            if !done {
                let label = progress_text(a.done, a.target, matches!(a.id, "tirelire" | "legende"));
                p.text(Pos2::new(r.right() - 14.0, r.top() + 20.0), Align2::RIGHT_CENTER, label, FontId::new(12.5, bold_family()), TEXT2());
                let bar = Rect::from_min_max(Pos2::new(x, r.bottom() - 17.0), Pos2::new(r.right() - 14.0, r.bottom() - 12.0));
                p.rect_filled(bar, CornerRadius::same(3), SURFACE2());
                let w = bar.width() * (a.done / a.target).clamp(0.0, 1.0) as f32;
                if w > 1.0 {
                    p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(w.max(5.0), 5.0)), CornerRadius::same(3), ACCENT());
                }
            } else {
                p.text(Pos2::new(x, r.top() + 57.0), Align2::LEFT_CENTER, "Obtenu", FontId::new(12.5, xbold_family()), ECO_INK());
            }
        }
        ui.add_space(6.0);
        ui.label(body(
            "Chaque trajet terminé rapporte la même chose, en Éco comme en Rapide. Ni les kilomètres ni la vitesse ne comptent.",
            13.0,
        ));
    }

    fn has_badge(&self, a: &hc_core::rewards::Achievement) -> bool {
        a.unlocked() || self.store.badges.iter().any(|b| b == a.id)
    }
}
