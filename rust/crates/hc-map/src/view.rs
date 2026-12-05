//! Vue de carte : caméra Web Mercator (tuiles de 512 px), gestes, peinture des tuiles et des tracés.
//!
//! La peinture des tuiles est mise en cache : tant que la vue et les tuiles chargées ne changent pas,
//! les mêmes formes sont réutilisées (pas de retessellation à chaque image).

use crate::style::{self, BACKGROUND, KEY_COUNT, LABEL_COLOR};
use crate::tiles::{TileId, TileStore};
use egui::epaint::Vertex;
use egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};
use std::collections::HashSet;

const TILE: f64 = 512.0;
const MAX_TILE_ZOOM: u8 = 14;

pub type LatLon = [f64; 2];

pub fn world_size(zoom: f64) -> f64 {
    TILE * 2f64.powf(zoom)
}

fn mercator(ll: LatLon) -> (f64, f64) {
    let lat = ll[0].clamp(-85.0511, 85.0511).to_radians();
    let x = (ll[1] + 180.0) / 360.0;
    let y = (1.0 - ((lat.tan() + 1.0 / lat.cos()).ln()) / std::f64::consts::PI) / 2.0;
    (x, y)
}

fn unmercator(x: f64, y: f64) -> LatLon {
    let lon = x * 360.0 - 180.0;
    let n = std::f64::consts::PI * (1.0 - 2.0 * y);
    [n.sinh().atan().to_degrees(), lon]
}

/// Tracé à superposer (coordonnées `[lat, lon]`).
pub struct Overlay<'a> {
    pub points: &'a [LatLon],
    pub color: Color32,
    pub width: f32,
    pub selected: bool,
}

#[derive(PartialEq, Clone, Copy)]
struct ViewKey {
    center: (u64, u64),
    zoom: u64,
    rotation: u64,
    rect: [u32; 4],
    generation: u64,
    ppp: u32,
    dark: bool,
    tilt: u32,
}

pub struct MapView {
    store: TileStore,
    /// Centre en coordonnées Mercator normalisées (0..1).
    center: (f64, f64),
    pub zoom: f64,
    /// Rotation de l'affichage (radians, sens horaire) : `-cap` en guidage cap en haut.
    pub rotation: f64,
    /// Thème nuit : couleurs de la carte assombries au dessin.
    pub dark: bool,
    /// Inclinaison de la caméra (radians, 0 = vue à plat) : perspective autour du centre de la vue.
    pub tilt: f32,
    /// Vrai en guidage : la vue suit le véhicule, les gestes sont ignorés.
    pub locked: bool,
    cache: Option<(ViewKey, Vec<Shape>)>,
}

/// Rotation de `p` autour de `c`.
fn rot(c: Pos2, p: Pos2, sn: f32, cs: f32) -> Pos2 {
    let (dx, dy) = (p.x - c.x, p.y - c.y);
    Pos2::new(c.x + dx * cs - dy * sn, c.y + dx * sn + dy * cs)
}

impl MapView {
    pub fn new(ctx: egui::Context) -> Self {
        let c = mercator([46.6, 2.5]);
        Self { store: TileStore::new(ctx), center: c, zoom: 5.0, rotation: 0.0, dark: false, tilt: 0.0, locked: false, cache: None }
    }

    pub fn set_view(&mut self, center: LatLon, zoom: f64) {
        self.center = mercator(center);
        self.zoom = zoom.clamp(2.0, 19.0);
    }

    /// Cadre la vue sur une boîte (lat/lon) dans `size` pixels, avec une marge en pixels.
    pub fn fit(&mut self, pts: &[LatLon], size: Vec2, pad: Vec2) {
        if pts.is_empty() {
            return;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in pts {
            let (x, y) = mercator(*p);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
        }
        self.center = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (w, h) = ((x1 - x0).max(1e-7), (y1 - y0).max(1e-7));
        let (aw, ah) = (f64::from((size.x - pad.x).max(80.0)), f64::from((size.y - pad.y).max(80.0)));
        self.zoom = (aw / (TILE * w)).log2().min((ah / (TILE * h)).log2()).clamp(2.0, 17.0);
        self.rotation = 0.0;
    }

    /// Décale la vue de `d` pixels d'écran (pour garder le tracé hors d'un panneau).
    pub fn shift_px(&mut self, d: Vec2) {
        let s = world_size(self.zoom);
        self.center.0 += f64::from(d.x) / s;
        self.center.1 += f64::from(d.y) / s;
    }

    fn rot_cs(&self) -> (f32, f32) {
        (self.rotation.sin() as f32, self.rotation.cos() as f32)
    }

    /// Position écran d'un point `[lat, lon]`.
    pub fn project(&self, rect: Rect, ll: LatLon) -> Pos2 {
        let (x, y) = mercator(ll);
        let s = world_size(self.zoom);
        let flat = Pos2::new(rect.center().x + ((x - self.center.0) * s) as f32, rect.center().y + ((y - self.center.1) * s) as f32);
        let (sn, cs) = self.rot_cs();
        self.persp(rect, rot(rect.center(), flat, sn, cs))
    }

    /// Perspective : un point du plan (déjà tourné) → écran. Le haut de l'écran montre plus loin, en plus petit.
    fn persp(&self, rect: Rect, p: Pos2) -> Pos2 {
        if self.tilt <= 0.001 {
            return p;
        }
        let c = rect.center();
        let (dx, dy) = (p.x - c.x, p.y - c.y);
        let den = (1.0 - dy * self.tilt.sin() / (rect.height() * 1.1)).max(0.15);
        Pos2::new(c.x + dx / den, c.y + dy * self.tilt.cos() / den)
    }

    /// Inverse de `persp` : un point de l'écran → le plan.
    fn unpersp(&self, rect: Rect, p: Pos2) -> Pos2 {
        if self.tilt <= 0.001 {
            return p;
        }
        let c = rect.center();
        let (dx, dy) = (p.x - c.x, p.y - c.y);
        let d = rect.height() * 1.1;
        let flat_y = dy / (self.tilt.cos() + dy * self.tilt.sin() / d);
        let den = (1.0 - flat_y * self.tilt.sin() / d).max(0.15);
        Pos2::new(c.x + dx * den, c.y + flat_y)
    }

    /// Échelle locale de la perspective à la hauteur d'écran `p` (1 = à plat).
    fn scale_at(&self, rect: Rect, p: Pos2) -> f32 {
        if self.tilt <= 0.001 {
            return 1.0;
        }
        (1.0 + (p.y - rect.center().y) * self.tilt.tan() / (rect.height() * 1.1)).clamp(0.15, 2.0)
    }

    pub fn screen_to_latlon(&self, rect: Rect, p: Pos2) -> LatLon {
        let s = world_size(self.zoom);
        let (sn, cs) = self.rot_cs();
        let p = rot(rect.center(), self.unpersp(rect, p), -sn, cs);
        unmercator(self.center.0 + f64::from(p.x - rect.center().x) / s, self.center.1 + f64::from(p.y - rect.center().y) / s)
    }

    /// Centre la vue sur `pos`, décalée de `shift_px` pixels vers l'arrière de l'écran (le véhicule reste
    /// dans le bas de l'écran), `heading` en degrés.
    pub fn follow(&mut self, pos: LatLon, heading: f64, shift_px: f64) {
        let c = mercator(pos);
        let h = heading.to_radians();
        let s = world_size(self.zoom);
        self.center = (c.0 + h.sin() * shift_px / s, (c.1 - h.cos() * shift_px / s).clamp(0.0, 1.0));
        self.rotation = -h;
    }

    pub fn zoom_by(&mut self, delta: f64) {
        self.zoom = (self.zoom + delta).clamp(2.0, 19.0);
    }

    pub fn center_latlon(&self) -> LatLon {
        unmercator(self.center.0, self.center.1)
    }

    /// Gestes (glisser, molette, double-clic) puis peinture. Renvoie la réponse pour les menus contextuels.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        size: Vec2,
        overlays: &[Overlay],
        markers: &[(LatLon, Color32, &str)],
    ) -> (egui::Response, Rect) {
        let (response, painter) = ui.allocate_painter(size, egui::Sense::click_and_drag());
        let rect = response.rect;
        let s = world_size(self.zoom);
        if !self.locked {
            if response.dragged() {
                let d = response.drag_delta();
                let (sn, cs) = (self.rotation.sin(), self.rotation.cos());
                let (dx, dy) = (f64::from(d.x) * cs + f64::from(d.y) * sn, -f64::from(d.x) * sn + f64::from(d.y) * cs);
                self.center.0 -= dx / s;
                self.center.1 -= dy / s;
            }
            if response.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                let pinch = ui.input(|i| i.zoom_delta());
                if scroll != 0.0 || pinch != 1.0 {
                    self.zoom_around(rect, response.hover_pos(), f64::from(scroll) / 240.0 + f64::from(pinch).log2());
                }
            }
            if response.double_clicked() {
                self.zoom_around(rect, response.interact_pointer_pos(), 1.0);
            }
        }
        self.center.1 = self.center.1.clamp(0.0, 1.0);
        self.paint(ui.ctx(), &painter, rect, overlays, markers);
        (response, rect)
    }

    /// Zoom en gardant fixe le point sous `at`.
    fn zoom_around(&mut self, rect: Rect, at: Option<Pos2>, delta: f64) {
        let before = at.map(|p| (self.screen_to_latlon(rect, p), p));
        self.zoom = (self.zoom + delta).clamp(2.0, 19.0);
        if let Some((b, p)) = before {
            let now = self.project(rect, b);
            let s2 = world_size(self.zoom);
            let (sn, cs) = (self.rotation.sin(), self.rotation.cos());
            let (ex, ey) = (f64::from(now.x - p.x), f64::from(now.y - p.y));
            self.center.0 += (ex * cs + ey * sn) / s2;
            self.center.1 += (-ex * sn + ey * cs) / s2;
        }
    }

    fn build_map(&self, painter: &Painter, rect: Rect) -> Vec<Shape> {
        let tz = (self.zoom.floor() as i64).clamp(0, i64::from(MAX_TILE_ZOOM)) as u8;
        let tp = (TILE * 2f64.powf(self.zoom - f64::from(tz))) as f32;
        let n = 1i64 << tz;
        let s = world_size(self.zoom);
        let (hw, hh) = if self.rotation == 0.0 && self.tilt <= 0.001 {
            (f64::from(rect.width()) / 2.0, f64::from(rect.height()) / 2.0)
        } else {
            // Incliné, le haut de l'écran montre bien plus loin : on charge un disque plus large.
            let r = f64::from(rect.width().hypot(rect.height())) / 2.0 * (1.0 + 1.3 * f64::from(self.tilt.sin()));
            (r, r)
        };
        let (x0, y0) = (self.center.0 - hw / s, self.center.1 - hh / s);
        let (x1, y1) = (self.center.0 + hw / s, self.center.1 + hh / s);
        let (tx0, tx1) = ((x0 * n as f64).floor() as i64, (x1 * n as f64).floor() as i64);
        let ty0 = ((y0 * n as f64).floor() as i64).max(0);
        let ty1 = ((y1 * n as f64).floor() as i64).min(n - 1);
        let mut keep: HashSet<TileId> = HashSet::new();
        let mut tiles = Vec::new();
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                let id = (tz, tx.rem_euclid(n) as u32, ty as u32);
                keep.insert(id);
                let origin = Pos2::new(
                    rect.center().x + ((tx as f64 / n as f64 - self.center.0) * s) as f32,
                    rect.center().y + ((ty as f64 / n as f64 - self.center.1) * s) as f32,
                );
                if let Some(t) = self.store.get(id) {
                    tiles.push((origin, t));
                }
            }
        }
        self.store.trim(&keep);
        let zoom = self.zoom as f32;
        let wscale = (1.45f32).powf(zoom - 14.0).clamp(0.12, 6.0);
        let (sn, cs) = self.rot_cs();
        let c = rect.center();
        let tint = |c: Color32| if self.dark { style::night(c) } else { c };
        let label_color = if self.dark { style::NIGHT_LABEL } else { LABEL_COLOR };
        let halo = if self.dark { Color32::from_black_alpha(210) } else { Color32::from_white_alpha(230) };
        let mut meshes: Vec<Mesh> = (0..KEY_COUNT).map(|_| Mesh::default()).collect();
        for (origin, t) in &tiles {
            for b in &t.polys {
                if zoom < b.min_zoom {
                    continue;
                }
                let m = &mut meshes[b.key as usize];
                let base = m.vertices.len() as u32;
                m.vertices.extend(b.verts.iter().map(|v| Vertex {
                    pos: self.persp(rect, rot(c, Pos2::new(origin.x + v[0] * tp, origin.y + v[1] * tp), sn, cs)),
                    uv: egui::epaint::WHITE_UV,
                    color: tint(b.color),
                }));
                m.indices.extend(b.idx.iter().map(|i| i + base));
            }
            for b in &t.lines {
                if zoom < b.min_zoom {
                    continue;
                }
                let half = ((b.width * wscale).max(0.6) + b.extra) * 0.5;
                let m = &mut meshes[b.key as usize];
                let base = m.vertices.len() as u32;
                m.vertices.extend(b.verts.iter().map(|(p, nrm)| {
                    let pos = rot(c, Pos2::new(origin.x + p[0] * tp, origin.y + p[1] * tp), sn, cs);
                    let (nx, ny) = (nrm[0] * half, nrm[1] * half);
                    Vertex {
                        pos: self.persp(rect, Pos2::new(pos.x + nx * cs - ny * sn, pos.y + nx * sn + ny * cs)),
                        uv: egui::epaint::WHITE_UV,
                        color: tint(b.color),
                    }
                }));
                m.indices.extend(b.idx.iter().map(|i| i + base));
            }
        }
        let mut shapes: Vec<Shape> = meshes.into_iter().filter(|m| !m.is_empty()).map(Shape::mesh).collect();
        // Étiquettes de lieux, par importance, sans chevauchement.
        let mut labels: Vec<(u32, Pos2, &style::Label)> = Vec::new();
        for (origin, t) in &tiles {
            for l in &t.labels {
                if zoom >= l.min_zoom {
                    labels.push((
                        l.rank,
                        self.persp(rect, rot(c, Pos2::new(origin.x + l.pos[0] * tp, origin.y + l.pos[1] * tp), sn, cs)),
                        l,
                    ));
                }
            }
        }
        labels.sort_by_key(|l| l.0);
        let mut placed: Vec<Rect> = Vec::new();
        for (_, pos, l) in labels {
            let size = (l.size * self.scale_at(rect, pos)).clamp(7.0, l.size * 1.3);
            let galley = painter.layout_no_wrap(l.text.clone(), egui::FontId::proportional(size), label_color);
            let r = Rect::from_center_size(pos, galley.size()).expand(3.0);
            if !rect.intersects(r) || placed.iter().any(|p| p.intersects(r)) {
                continue;
            }
            let at = r.min + Vec2::splat(3.0);
            for d in [Vec2::new(1.0, 0.0), Vec2::new(-1.0, 0.0), Vec2::new(0.0, 1.0), Vec2::new(0.0, -1.0)] {
                shapes.push(Shape::galley_with_override_text_color(at + d, galley.clone(), halo));
            }
            shapes.push(Shape::galley_with_override_text_color(at, galley, label_color));
            placed.push(r);
        }
        shapes
    }

    fn paint(&mut self, ctx: &egui::Context, painter: &Painter, rect: Rect, overlays: &[Overlay], markers: &[(LatLon, Color32, &str)]) {
        let painter = painter.with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, if self.dark { style::night(BACKGROUND) } else { BACKGROUND });
        let key = ViewKey {
            center: (self.center.0.to_bits(), self.center.1.to_bits()),
            zoom: self.zoom.to_bits(),
            rotation: self.rotation.to_bits(),
            rect: [rect.min.x.to_bits(), rect.min.y.to_bits(), rect.width().to_bits(), rect.height().to_bits()],
            generation: self.store.generation(),
            ppp: ctx.pixels_per_point().to_bits(),
            dark: self.dark,
            tilt: self.tilt.to_bits(),
        };
        if self.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let shapes = self.build_map(&painter, rect);
            self.cache = Some((key, shapes));
        }
        if let Some((_, shapes)) = &self.cache {
            painter.extend(shapes.iter().cloned());
        }
        // Tracés d'itinéraire : les non sélectionnés dessous ; points rapprochés fusionnés.
        let mut order: Vec<&Overlay> = overlays.iter().collect();
        order.sort_by_key(|o| o.selected);
        for o in order {
            let mut pts: Vec<Pos2> = Vec::with_capacity(o.points.len() / 4 + 2);
            for p in o.points {
                let q = self.project(rect, *p);
                if pts.last().is_none_or(|l| (l.x - q.x).abs() + (l.y - q.y).abs() >= 1.5) {
                    pts.push(q);
                }
            }
            if pts.len() < 2 {
                continue;
            }
            let w = if o.selected { o.width } else { o.width * 0.72 };
            let halo = Color32::from_white_alpha(if o.selected { 235 } else { 160 });
            let col = if o.selected { o.color } else { o.color.gamma_multiply(0.8) };
            if self.tilt <= 0.001 {
                painter.add(Shape::line(pts.clone(), Stroke::new(w + 4.0, halo)));
                painter.add(Shape::line(pts, Stroke::new(w, col)));
            } else {
                // En perspective la largeur varie le long du tracé : par tronçons de 8 points, chacun à l'échelle locale.
                for chunk in pts.windows(2).collect::<Vec<_>>().chunks(8) {
                    let mut seg: Vec<Pos2> = chunk.iter().map(|w| w[0]).collect();
                    seg.push(chunk[chunk.len() - 1][1]);
                    let k = self.scale_at(rect, seg[seg.len() / 2]);
                    painter.add(Shape::line(seg.clone(), Stroke::new((w + 4.0) * k, halo)));
                    painter.add(Shape::line(seg, Stroke::new(w * k, col)));
                }
            }
        }
        for (ll, color, text) in markers {
            let p = self.project(rect, *ll);
            let k = self.scale_at(rect, p).clamp(0.55, 1.3);
            painter.circle(p, 9.0 * k, *color, Stroke::new(3.0 * k, Color32::WHITE));
            if !text.is_empty() {
                painter.text(
                    p + Vec2::new(13.0, -13.0),
                    egui::Align2::LEFT_BOTTOM,
                    *text,
                    egui::FontId::proportional(13.0),
                    Color32::from_rgb(20, 16, 41),
                );
            }
        }
        painter.text(
            rect.right_bottom() - Vec2::new(6.0, 4.0),
            egui::Align2::RIGHT_BOTTOM,
            "© OpenStreetMap · OpenFreeMap",
            egui::FontId::proportional(10.0),
            Color32::from_gray(110),
        );
    }
}
