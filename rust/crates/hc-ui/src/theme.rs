#![allow(dead_code)]
//! Charte graphique (jetons de `hc-params.js`, variante « Hypercruise 2027 ») : couleurs, polices
//! Plus Jakarta Sans, formes, boutons et pastilles communs.

use egui::{
    Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Margin, Response, RichText, Sense, Shadow, Stroke,
    StrokeKind, Ui, Vec2,
};
use std::sync::Arc;

static DARK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn is_dark() -> bool {
    DARK.load(std::sync::atomic::Ordering::Relaxed)
}

/// Bascule la palette (jour / nuit) ; les couleurs ci-dessous suivent aussitôt.
pub fn set_dark(dark: bool) {
    DARK.store(dark, std::sync::atomic::Ordering::Relaxed);
}

pub fn pick(day: Color32, night: Color32) -> Color32 {
    if is_dark() { night } else { day }
}

#[allow(non_snake_case)]
pub fn SURFACE() -> Color32 {
    pick(Color32::WHITE, Color32::from_rgb(0x1A, 0x15, 0x30))
}
#[allow(non_snake_case)]
pub fn SURFACE2() -> Color32 {
    pick(Color32::from_rgb(0xF4, 0xF3, 0xF8), Color32::from_rgb(0x23, 0x1C, 0x3E))
}
#[allow(non_snake_case)]
pub fn TEXT() -> Color32 {
    pick(Color32::from_rgb(0x14, 0x10, 0x29), Color32::from_rgb(0xF1, 0xEE, 0xFF))
}
#[allow(non_snake_case)]
pub fn TEXT2() -> Color32 {
    pick(Color32::from_rgb(0x5F, 0x5B, 0x74), Color32::from_rgb(0xA3, 0x9C, 0xC2))
}
#[allow(non_snake_case)]
pub fn LINE() -> Color32 {
    pick(Color32::from_rgb(0xE9, 0xE8, 0xEC), Color32::from_rgb(0x2D, 0x28, 0x42))
}
#[allow(non_snake_case)]
pub fn ACCENT_SOFT() -> Color32 {
    pick(Color32::from_rgb(0xEE, 0xE8, 0xFB), Color32::from_rgb(0x2D, 0x22, 0x52))
}
#[allow(non_snake_case)]
pub fn ECO_SOFT() -> Color32 {
    pick(Color32::from_rgb(0xE3, 0xF5, 0xE9), Color32::from_rgb(0x12, 0x30, 0x1F))
}
#[allow(non_snake_case)]
pub fn COMP_SOFT() -> Color32 {
    pick(Color32::from_rgb(0xFB, 0xF2, 0xD3), Color32::from_rgb(0x3A, 0x2F, 0x0E))
}
#[allow(non_snake_case)]
pub fn FAST_SOFT() -> Color32 {
    pick(Color32::from_rgb(0xFB, 0xE4, 0xE4), Color32::from_rgb(0x3A, 0x17, 0x17))
}
pub const DANGER: Color32 = Color32::from_rgb(0xE1, 0x1D, 0x48);

#[allow(non_snake_case)]
pub fn ACCENT() -> Color32 {
    pick(Color32::from_rgb(0x6D, 0x28, 0xD9), Color32::from_rgb(0x8B, 0x5C, 0xF6))
}
/// Violet pour du texte : éclairci la nuit, sinon illisible sur fond sombre.
#[allow(non_snake_case)]
pub fn ACCENT_INK() -> Color32 {
    pick(Color32::from_rgb(0x5B, 0x21, 0xB6), Color32::from_rgb(0xC4, 0xB5, 0xFD))
}
#[allow(non_snake_case)]
pub fn ACCENT_DEEP() -> Color32 {
    pick(Color32::from_rgb(0x5B, 0x21, 0xB6), Color32::from_rgb(0x6D, 0x28, 0xD9))
}
#[allow(non_snake_case)]
pub fn ECO() -> Color32 {
    pick(Color32::from_rgb(0x16, 0xA3, 0x4A), Color32::from_rgb(0x22, 0xC5, 0x5E))
}
#[allow(non_snake_case)]
pub fn ECO_INK() -> Color32 {
    pick(Color32::from_rgb(0x15, 0x80, 0x3D), Color32::from_rgb(0x4A, 0xDE, 0x80))
}
#[allow(non_snake_case)]
pub fn COMP() -> Color32 {
    pick(Color32::from_rgb(0xEA, 0xB3, 0x08), Color32::from_rgb(0xFA, 0xCC, 0x15))
}
#[allow(non_snake_case)]
pub fn COMP_INK() -> Color32 {
    pick(Color32::from_rgb(0xA1, 0x62, 0x07), Color32::from_rgb(0xFD, 0xE0, 0x47))
}
#[allow(non_snake_case)]
pub fn FAST() -> Color32 {
    pick(Color32::from_rgb(0xDC, 0x26, 0x26), Color32::from_rgb(0xF8, 0x71, 0x71))
}
#[allow(non_snake_case)]
pub fn TOLL() -> Color32 {
    pick(Color32::from_rgb(0xA1, 0x62, 0x07), Color32::from_rgb(0xFD, 0xE0, 0x47))
}
#[allow(non_snake_case)]
pub fn BANNER() -> Color32 {
    pick(Color32::from_rgb(0x1A, 0x10, 0x40), Color32::from_rgb(0x12, 0x0B, 0x2E))
}
#[allow(non_snake_case)]
pub fn BANNER2() -> Color32 {
    pick(Color32::from_rgb(0x2D, 0x1B, 0x69), Color32::from_rgb(0x2A, 0x1A, 0x63))
}
#[allow(non_snake_case)]
pub fn BANNER_SUB() -> Color32 {
    pick(Color32::from_rgb(0xCF, 0xC6, 0xF5), Color32::from_rgb(0xC4, 0xB8, 0xF0))
}
#[allow(non_snake_case)]
pub fn HERO() -> Color32 {
    pick(Color32::from_rgb(0x4C, 0x1D, 0x95), Color32::from_rgb(0x2A, 0x1A, 0x63))
}
#[allow(non_snake_case)]
pub fn FAST_INK() -> Color32 {
    pick(Color32::from_rgb(0xB9, 0x1C, 0x1C), Color32::from_rgb(0xFC, 0xA5, 0xA5))
}
#[allow(non_snake_case)]
pub fn HERO_SUB() -> Color32 {
    pick(Color32::from_rgb(0xDD, 0xD6, 0xFE), Color32::from_rgb(0xC4, 0xB8, 0xF0))
}
#[allow(non_snake_case)]
pub fn HOME_PLACE() -> Color32 {
    pick(Color32::from_rgb(0xF2, 0x6B, 0x4E), Color32::from_rgb(0xFF, 0x7A, 0x5C))
}
#[allow(non_snake_case)]
pub fn WORK_PLACE() -> Color32 {
    pick(Color32::from_rgb(0x0E, 0xA5, 0xE9), Color32::from_rgb(0x38, 0xBD, 0xF8))
}
/// Fond des pages entières.
#[allow(non_snake_case)]
pub fn PAGE() -> Color32 {
    pick(Color32::from_rgb(0xF6, 0xF5, 0xFA), Color32::from_rgb(0x0D, 0x0A, 0x1D))
}
/// Montants sur fond violet.
pub const HERO_MONEY: Color32 = Color32::from_rgb(0x4A, 0xDE, 0x80);

pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}
pub fn xbold_family() -> FontFamily {
    FontFamily::Name("xbold".into())
}

fn icon_family() -> FontFamily {
    FontFamily::Name("icons".into())
}

/// Pictogramme Phosphor (`glyphs`) centré sur `at`, de côté `size`.
pub fn icon(p: &egui::Painter, at: egui::Pos2, glyph: char, size: f32, color: Color32) {
    p.text(at, Align2::CENTER_CENTER, glyph, FontId::new(size, icon_family()), color);
}

/// Mélange `a` vers `b` (`t` de 0 à 1), pour les fonds teintés.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

pub fn bold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text.into()).font(FontId::new(size, bold_family())).color(TEXT())
}
pub fn xbold(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text.into()).font(FontId::new(size, xbold_family())).color(TEXT())
}
pub fn body(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text.into()).size(size).color(TEXT2())
}

pub fn card_shadow() -> Shadow {
    Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_rgba_unmultiplied(26, 16, 64, 46) }
}

/// Carte flottante blanche (rayon 20, ombre douce).
pub fn card() -> Frame {
    Frame::new().fill(SURFACE()).corner_radius(CornerRadius::same(20)).shadow(card_shadow()).inner_margin(Margin::same(16))
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    for (name, bytes) in [
        ("jakarta", &include_bytes!("../assets/JakartaMedium.ttf")[..]),
        ("jakarta-bold", &include_bytes!("../assets/JakartaBold.ttf")[..]),
        ("jakarta-xbold", &include_bytes!("../assets/JakartaExtraBold.ttf")[..]),
        ("icons", &include_bytes!("../assets/HcIcons.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let fallback: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let with = |first: &str| {
        let mut v = vec![first.to_string()];
        v.extend(fallback.iter().cloned());
        v
    };
    fonts.families.insert(FontFamily::Proportional, with("jakarta"));
    fonts.families.insert(bold_family(), with("jakarta-bold"));
    fonts.families.insert(xbold_family(), with("jakarta-xbold"));
    fonts.families.insert(icon_family(), vec!["icons".into()]);
    ctx.set_fonts(fonts);
    apply_visuals(ctx);
}

/// Réglages egui qui dépendent du jour / de la nuit ; à rappeler après `set_dark`.
pub fn apply_visuals(ctx: &egui::Context) {
    let mut v = if is_dark() { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = SURFACE2();
    v.window_fill = SURFACE();
    v.extreme_bg_color = SURFACE2();
    v.override_text_color = Some(TEXT());
    v.selection.bg_fill = ACCENT_SOFT();
    v.selection.stroke = Stroke::new(1.0, ACCENT());
    v.hyperlink_color = ACCENT();
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE());
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(12);
    }
    v.widgets.inactive.bg_fill = SURFACE2();
    v.widgets.inactive.weak_bg_fill = SURFACE2();
    v.widgets.hovered.bg_fill = ACCENT_SOFT();
    v.widgets.hovered.weak_bg_fill = ACCENT_SOFT();
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT());
    v.window_corner_radius = CornerRadius::same(16);
    v.menu_corner_radius = CornerRadius::same(12);
    v.popup_shadow = card_shadow();
    v.window_shadow = card_shadow();
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = Vec2::new(8.0, 8.0);
        s.spacing.button_padding = Vec2::new(14.0, 9.0);
        s.spacing.interact_size.y = 44.0;
        s.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
    });
}

/// Bouton principal : accent violet avec relief décalé net dessous (signature de la marque).
pub fn primary_button(ui: &mut Ui, label: &str, enabled: bool) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 58.0), if enabled { Sense::click() } else { Sense::hover() });
    let pressed = resp.is_pointer_button_down_on() && enabled;
    let lift = if pressed { 1.0 } else { 4.0 };
    let top = egui::Rect::from_min_size(rect.min + Vec2::new(0.0, 4.0 - lift), Vec2::new(w, 52.0));
    let (face, deep) = if enabled {
        (if resp.hovered() { Color32::from_rgb(0x7C, 0x3A, 0xE8) } else { ACCENT() }, ACCENT_DEEP())
    } else {
        (Color32::from_rgb(0xB9, 0xB4, 0xCC), Color32::from_rgb(0x9C, 0x97, 0xB2))
    };
    let p = ui.painter();
    p.rect_filled(top.translate(Vec2::new(0.0, lift)), CornerRadius::same(16), deep);
    p.rect_filled(top, CornerRadius::same(16), face);
    p.text(top.center() - Vec2::new(12.0, 0.0), Align2::CENTER_CENTER, label, FontId::new(17.0, bold_family()), Color32::WHITE);
    let c = top.right_center() - Vec2::new(26.0, 0.0);
    let s = Stroke::new(2.4, Color32::WHITE);
    p.line_segment([c - Vec2::new(8.0, 0.0), c + Vec2::new(8.0, 0.0)], s);
    p.line_segment([c + Vec2::new(8.0, 0.0), c + Vec2::new(2.0, -6.0)], s);
    p.line_segment([c + Vec2::new(8.0, 0.0), c + Vec2::new(2.0, 6.0)], s);
    resp
}

/// Bouton secondaire : fond gris-violet, texte encre.
pub fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::new(15.0, bold_family()), TEXT());
    let size = Vec2::new(galley.size().x + 32.0, 44.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if resp.hovered() { ACCENT_SOFT() } else { SURFACE2() };
    ui.painter().rect_filled(rect, CornerRadius::same(14), fill);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, TEXT());
    resp
}

/// Pastille à bascule (option) : choisie = teinte violette et bordure accent.
pub fn chip(ui: &mut Ui, label: &str, on: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::new(14.0, bold_family()), if on { ACCENT_INK() } else { TEXT2() });
    let size = Vec2::new(galley.size().x + 28.0, 44.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let fill = if on {
        ACCENT_SOFT()
    } else if resp.hovered() {
        pick(Color32::from_rgb(0xEC, 0xEA, 0xF3), Color32::from_rgb(0x27, 0x22, 0x40))
    } else {
        SURFACE2()
    };
    ui.painter().rect_filled(rect, CornerRadius::same(18), fill);
    if on {
        ui.painter().rect_stroke(rect, CornerRadius::same(18), Stroke::new(1.5, ACCENT()), StrokeKind::Inside);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley.clone(), if on { ACCENT_INK() } else { TEXT2() });
    resp
}

/// Étiquette de rôle (ÉCO, COMPROMIS, RAPIDE…) : pastille arrondie de couleur.
pub fn role_chip(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::new(12.5, bold_family()), fg);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(galley.size().x + 20.0, 24.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
}

/// Bouton rond de carte : blanc, bordure fine, ombre.
pub fn round_button(ui: &mut Ui, size: f32, draw: impl FnOnce(&egui::Painter, egui::Pos2)) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let p = ui.painter();
    p.circle_filled(rect.center() + Vec2::new(0.0, 2.0), size / 2.0, Color32::from_black_alpha(28));
    p.circle(
        rect.center(),
        size / 2.0,
        if resp.hovered() { pick(Color32::from_rgb(0xF7, 0xF5, 0xFC), Color32::from_rgb(0x27, 0x22, 0x40)) } else { SURFACE() },
        Stroke::new(1.0, LINE()),
    );
    draw(p, rect.center());
    resp
}

/// Peintre du même calque, mais jusqu'aux bords de l'écran : egui coupe sinon tout sous les barres du système.
pub fn edge_painter(ui: &Ui) -> egui::Painter {
    egui::Painter::new(ui.ctx().clone(), ui.layer_id(), ui.ctx().viewport_rect())
}

/// `rect` prolongé jusqu'au bas de l'écran (fond des panneaux collés en bas).
pub fn to_bottom(ui: &Ui, rect: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_max(rect.min, egui::Pos2::new(rect.right(), ui.ctx().viewport_rect().bottom().max(rect.bottom())))
}
