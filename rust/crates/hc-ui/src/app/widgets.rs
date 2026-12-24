//! Pièces communes des pages (réglages, bilan, détail), à l'image de l'app d'origine.

use super::*;
use crate::glyphs;

/// Carte blanche des pages.
pub(super) fn block(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let frame = egui::Frame::new().fill(SURFACE()).corner_radius(CornerRadius::same(18)).stroke(Stroke::new(1.0, LINE()));
    frame.inner_margin(egui::Margin::symmetric(14, 12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
    ui.add_space(6.0);
}

/// Titre gris au-dessus d'une carte.
pub(super) fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(title).font(FontId::new(14.0, bold_family())).color(TEXT2()));
}

/// Interrupteur seul.
fn switch(p: &egui::Painter, right: Pos2, on: bool) {
    let r = Rect::from_min_max(right - Vec2::new(48.0, 14.0), right + Vec2::new(0.0, 14.0));
    p.rect_filled(r, CornerRadius::same(14), if on { ACCENT() } else { theme::mix(SURFACE(), TEXT2(), 0.28) });
    let x = if on { r.right() - 14.0 } else { r.left() + 14.0 };
    p.circle_filled(Pos2::new(x, r.center().y), 11.0, Color32::WHITE);
}

/// Rangée à interrupteur : pictogramme, titre, explication. Rend vrai si la valeur vient de changer.
pub(super) fn toggle_row(ui: &mut egui::Ui, glyph: Option<char>, title: &str, sub: &str, on: &mut bool) -> bool {
    let w = ui.available_width();
    let left = if glyph.is_some() { 40.0 } else { 0.0 };
    let text_w = w - left - 60.0;
    let title_g = ui.painter().layout(title.into(), FontId::new(15.0, bold_family()), TEXT(), text_w);
    let sub_g = ui.painter().layout(sub.into(), FontId::new(12.5, FontFamily::Proportional), TEXT2(), text_w);
    let text_h = title_g.size().y + if sub.is_empty() { 0.0 } else { sub_g.size().y + 2.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, (text_h + 18.0).max(48.0)), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *on, title));
    let p = ui.painter();
    if let Some(g) = glyph {
        theme::icon(p, Pos2::new(rect.left() + 13.0, rect.center().y), g, 22.0, TEXT2());
    }
    let at = Pos2::new(rect.left() + left, rect.center().y - text_h / 2.0);
    let dy = title_g.size().y + 2.0;
    p.galley(at, title_g, TEXT());
    if !sub.is_empty() {
        p.galley(at + Vec2::new(0.0, dy), sub_g, TEXT2());
    }
    switch(p, Pos2::new(rect.right(), rect.center().y), *on);
    resp.clicked()
}

/// Choix exclusif en une barre (Auto, Jour, Nuit). Rend l'indice cliqué.
pub(super) fn segmented(ui: &mut egui::Ui, labels: &[&str], current: usize) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(14), SURFACE2());
    let w = (rect.width() - 8.0) / labels.len() as f32;
    let mut hit = None;
    for (i, label) in labels.iter().enumerate() {
        let r = Rect::from_min_size(rect.min + Vec2::new(4.0 + w * i as f32, 4.0), Vec2::new(w, 36.0));
        let resp = ui.interact(r, ui.id().with(("seg", i)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::RadioButton, true, i == current, *label));
        let on = i == current;
        if on {
            ui.painter().rect_filled(r, CornerRadius::same(11), theme::pick(Color32::WHITE, ACCENT_DEEP()));
        }
        let col = if on { TEXT() } else { TEXT2() };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::new(14.5, bold_family()), col);
        if resp.clicked() {
            hit = Some(i);
        }
    }
    hit
}

/// Tuile blanche : pictogramme, valeur, légende, centrés.
pub(super) fn figure(ui: &mut egui::Ui, w: f32, glyph: char, value: &str, label: &str) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 94.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(18), SURFACE());
    p.rect_stroke(rect, CornerRadius::same(18), Stroke::new(1.0, LINE()), StrokeKind::Inside);
    let x = rect.center().x;
    theme::icon(p, Pos2::new(x, rect.top() + 24.0), glyph, 23.0, TEXT2());
    p.text(Pos2::new(x, rect.top() + 53.0), Align2::CENTER_CENTER, value, FontId::new(18.0, xbold_family()), TEXT());
    p.text(Pos2::new(x, rect.top() + 75.0), Align2::CENTER_CENTER, label, FontId::new(11.5, FontFamily::Proportional), TEXT2());
}

/// Ligne encadrée : pictogramme violet et texte ; chevron si elle se touche.
pub(super) fn line_card(ui: &mut egui::Ui, glyph: char, text: &str, link: bool) -> egui::Response {
    let sense = if link { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 46.0), sense);
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(16), if link && resp.hovered() { SURFACE2() } else { SURFACE() });
    p.rect_stroke(rect, CornerRadius::same(16), Stroke::new(1.0, LINE()), StrokeKind::Inside);
    theme::icon(p, Pos2::new(rect.left() + 24.0, rect.center().y), glyph, 20.0, ACCENT_INK());
    p.text(Pos2::new(rect.left() + 44.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::new(14.0, bold_family()), TEXT());
    if link {
        theme::icon(p, Pos2::new(rect.right() - 20.0, rect.center().y), glyphs::CHEVRON, 14.0, ACCENT_INK());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    }
    resp
}

/// Texte violet qui se touche.
pub(super) fn link(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let r = ui.add(egui::Label::new(RichText::new(text).font(FontId::new(14.0, bold_family())).color(ACCENT_INK())).sense(Sense::click()));
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}
