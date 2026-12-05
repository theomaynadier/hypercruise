#![allow(dead_code)]
//! Icônes au trait (2,2 px, bouts ronds), dessinées au pinceau.

use egui::{Color32, Painter, Pos2, Stroke, Vec2};

fn s(c: Color32) -> Stroke {
    Stroke::new(2.2, c)
}

pub fn close(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.line_segment([c + Vec2::new(-r, -r), c + Vec2::new(r, r)], s(col));
    p.line_segment([c + Vec2::new(-r, r), c + Vec2::new(r, -r)], s(col));
}

pub fn back(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.line_segment([c + Vec2::new(r * 0.5, -r), c + Vec2::new(-r * 0.5, 0.0)], s(col));
    p.line_segment([c + Vec2::new(-r * 0.5, 0.0), c + Vec2::new(r * 0.5, r)], s(col));
}

pub fn swap(p: &Painter, c: Pos2, r: f32, col: Color32) {
    for (dx, up) in [(-r * 0.55, true), (r * 0.55, false)] {
        let (a, b) = if up { (c + Vec2::new(dx, r), c + Vec2::new(dx, -r)) } else { (c + Vec2::new(dx, -r), c + Vec2::new(dx, r)) };
        p.line_segment([a, b], s(col));
        let d = if up { 1.0 } else { -1.0 };
        p.line_segment([b, b + Vec2::new(-r * 0.4, r * 0.5 * d)], s(col));
        p.line_segment([b, b + Vec2::new(r * 0.4, r * 0.5 * d)], s(col));
    }
}

pub fn locate(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.circle_stroke(c, r * 0.55, s(col));
    p.circle_filled(c, r * 0.2, col);
    for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        p.line_segment([c + d * r * 0.8, c + d * r * 1.15], s(col));
    }
}

pub fn plus(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.line_segment([c - Vec2::X * r, c + Vec2::X * r], s(col));
    p.line_segment([c - Vec2::Y * r, c + Vec2::Y * r], s(col));
}

pub fn minus(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.line_segment([c - Vec2::X * r, c + Vec2::X * r], s(col));
}

pub fn sliders(p: &Painter, c: Pos2, r: f32, col: Color32) {
    for (y, x) in [(-r * 0.6, -r * 0.3), (r * 0.6, r * 0.4)] {
        p.line_segment([c + Vec2::new(-r, y), c + Vec2::new(r, y)], s(col));
        p.circle(c + Vec2::new(x, y), r * 0.34, Color32::WHITE, s(col));
    }
}

pub fn list(p: &Painter, c: Pos2, r: f32, col: Color32) {
    for y in [-r * 0.7, 0.0, r * 0.7] {
        p.circle_filled(c + Vec2::new(-r, y), 1.6, col);
        p.line_segment([c + Vec2::new(-r * 0.4, y), c + Vec2::new(r, y)], s(col));
    }
}

pub fn expand(p: &Painter, c: Pos2, r: f32, col: Color32) {
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let k = Vec2::new(sx, sy);
        let corner = c + k * r;
        p.line_segment([corner, corner - Vec2::new(sx * r * 0.6, 0.0)], s(col));
        p.line_segment([corner, corner - Vec2::new(0.0, sy * r * 0.6)], s(col));
    }
}

pub fn speaker(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let pts = vec![
        c + Vec2::new(-r, -r * 0.4),
        c + Vec2::new(-r * 0.3, -r * 0.4),
        c + Vec2::new(r * 0.3, -r),
        c + Vec2::new(r * 0.3, r),
        c + Vec2::new(-r * 0.3, r * 0.4),
        c + Vec2::new(-r, r * 0.4),
    ];
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    p.line_segment([c + Vec2::new(r * 0.7, -r * 0.5), c + Vec2::new(r * 0.9, r * 0.5)], s(col));
}

pub fn leaf(p: &Painter, c: Pos2, r: f32, col: Color32) {
    // Feuille : demi-disque arrondi plus nervure blanche.
    let pts: Vec<Pos2> = (0..=20)
        .map(|i| {
            let t = i as f32 / 20.0 * std::f32::consts::TAU;
            c + Vec2::new(t.cos() * r * 0.75, t.sin() * r)
        })
        .collect();
    p.add(egui::Shape::convex_polygon(pts, col, Stroke::NONE));
    p.line_segment([c + Vec2::new(-r * 0.5, r * 0.7), c + Vec2::new(r * 0.45, -r * 0.6)], Stroke::new(1.8, Color32::WHITE));
}

pub fn search(p: &Painter, c: Pos2, r: f32, col: Color32) {
    p.circle_stroke(c - Vec2::splat(r * 0.15), r * 0.65, s(col));
    p.line_segment([c + Vec2::splat(r * 0.35), c + Vec2::splat(r * 0.95)], s(col));
}

/// Radar : boîtier arrondi, objectif et deux ondes (`danger-map.js`), dans un carré de côté `2 r`.
pub fn radar(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let u = r / 12.0;
    let at = |x: f32, y: f32| c + Vec2::new((x - 12.0) * u, (y - 12.0) * u);
    let body = egui::Rect::from_min_max(at(3.0, 8.0), at(14.0, 16.0));
    p.rect_stroke(body, egui::CornerRadius::same((2.5 * u).round().max(1.0) as u8), s(col), egui::StrokeKind::Middle);
    p.circle_stroke(at(8.5, 12.0), 1.6 * u, Stroke::new(1.8, col));
    for (rad, spread) in [(2.6f32, 0.9f32), (5.0, 0.95)] {
        let pts: Vec<Pos2> = (0..=8)
            .map(|i| {
                let a = (i as f32 / 8.0 - 0.5) * 2.0 * spread;
                at(14.5 + a.cos() * rad, 12.0 + a.sin() * rad)
            })
            .collect();
        p.add(egui::Shape::line(pts, Stroke::new(1.8, col)));
    }
}
