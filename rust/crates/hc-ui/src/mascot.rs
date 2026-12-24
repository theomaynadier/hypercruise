//! Le petit éclair : même silhouette et même visage partout, couleurs et accessoire selon la tenue choisie.

use crate::theme;
use egui::{Color32, ColorImage, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureOptions, Vec2};
use hc_core::rewards::{Accessory, Skin};
use std::collections::HashMap;

const SIZE: usize = 160;
static PIXELS: &[u8] = include_bytes!("../assets/mascot160.rgba");

#[derive(Default)]
pub struct Mascot {
    textures: HashMap<&'static str, TextureHandle>,
}

/// Recolore l'image d'origine : face bleue et tranche verte prennent les couleurs de la tenue, les traits du
/// visage (noir, blanc) restent tels quels.
fn recolor(skin: &Skin) -> ColorImage {
    let mut out = PIXELS.to_vec();
    for px in out.as_chunks_mut::<4>().0 {
        let [r, g, b] = [f32::from(px[0]), f32::from(px[1]), f32::from(px[2])];
        let (base, target) = if b > g + 30.0 && b > r + 30.0 {
            (255.0, skin.face)
        } else if g > r + 30.0 {
            (224.0, skin.side)
        } else {
            continue;
        };
        // Force de la teinte d'origine : garde l'antialiasing entre la couleur, le noir et le blanc.
        let light = r.min(g).min(b) * 0.8;
        let k = (r.max(g).max(b) / base).min(1.0);
        for (c, t) in px.iter_mut().zip(target) {
            *c = (f32::from(t) * k + light * (1.0 - f32::from(t) / 255.0)).min(255.0) as u8;
        }
    }
    ColorImage::from_rgba_unmultiplied([SIZE, SIZE], &out)
}

impl Mascot {
    pub fn draw(&mut self, p: &Painter, at: Pos2, size: f32, skin: &'static Skin) {
        let tex = self.textures.entry(skin.id).or_insert_with(|| {
            let img = if skin.id == "classique" { ColorImage::from_rgba_unmultiplied([SIZE, SIZE], PIXELS) } else { recolor(skin) };
            p.ctx().load_texture(skin.id, img, TextureOptions::LINEAR)
        });
        let rect = Rect::from_center_size(at, Vec2::splat(size));
        p.image(tex.id(), rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        let k = size / SIZE as f32;
        // Coordonnées dans l'image de 160 px.
        let at = |x: f32, y: f32| rect.min + Vec2::new(x, y) * k;
        let dark = Color32::from_rgb(0x14, 0x10, 0x29);
        match skin.accessory {
            Accessory::None => {}
            Accessory::Horns => {
                let c = Color32::from_rgb(0x4C, 0x1D, 0x95);
                p.add(Shape::convex_polygon(vec![at(66.0, 38.0), at(60.0, 8.0), at(84.0, 34.0)], c, Stroke::NONE));
                p.add(Shape::convex_polygon(vec![at(96.0, 32.0), at(118.0, 4.0), at(116.0, 30.0)], c, Stroke::NONE));
            }
            Accessory::Crown => {
                let c = Color32::from_rgb(0xFF, 0xC9, 0x3C);
                for (a, b, d) in [(64.0, 62.0, 84.0), (76.0, 91.0, 106.0), (98.0, 120.0, 118.0)] {
                    p.add(Shape::convex_polygon(vec![at(a, 34.0), at(b, 4.0), at(d, 31.0)], c, Stroke::NONE));
                }
                p.add(Shape::convex_polygon(vec![at(64.0, 40.0), at(64.0, 28.0), at(118.0, 24.0), at(118.0, 36.0)], c, Stroke::NONE));
                p.circle_filled(at(91.0, 32.0), 4.0 * k, Color32::from_rgb(0xE5, 0x4B, 0x4B));
            }
            Accessory::Glasses => {
                p.line_segment([at(50.0, 70.0), at(94.0, 66.0)], Stroke::new(4.0 * k, dark));
                for (x, y) in [(61.0, 75.0), (83.0, 73.0)] {
                    p.circle_filled(at(x, y), 10.0 * k, dark);
                    p.line_segment([at(x - 5.0, y + 1.0), at(x + 1.0, y - 5.0)], Stroke::new(2.5 * k, Color32::from_white_alpha(170)));
                }
            }
        }
    }

    /// L'éclair dans son rond violet.
    pub fn badge(&mut self, p: &Painter, at: Pos2, radius: f32, skin: &'static Skin) {
        p.circle_filled(at, radius, theme::ACCENT());
        self.draw(p, at, radius * 1.46, skin);
    }
}
