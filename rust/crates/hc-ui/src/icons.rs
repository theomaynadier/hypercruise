//! Icônes de l'app d'origine (Phosphor, police `HcIcons.ttf`) ; plus et moins restent au trait.

use crate::{glyphs, theme};
use egui::{Color32, Painter, Pos2, Stroke, Vec2};

macro_rules! glyph {
    ($($name:ident = $g:ident),* $(,)?) => {$(
        pub fn $name(p: &Painter, c: Pos2, r: f32, col: Color32) {
            theme::icon(p, c, glyphs::$g, r * 2.6, col);
        }
    )*};
}
glyph!(close = CLOSE, back = BACK, swap = SWAP, locate = LOCATE, sliders = SETTINGS,);

pub fn plus(p: &Painter, c: Pos2, r: f32, col: Color32) {
    minus(p, c, r, col);
    p.line_segment([c - Vec2::new(0.0, r), c + Vec2::new(0.0, r)], Stroke::new(2.2, col));
}

pub fn minus(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.line_segment([c - Vec2::new(r, 0.0), c + Vec2::new(r, 0.0)], Stroke::new(2.2, col));
}
