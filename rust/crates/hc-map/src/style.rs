//! Style de la carte : transforme une tuile MVT (schéma OpenMapTiles) en lots dessinables, déjà
//! tessellés, en coordonnées normalisées de tuile (0..1). Palette « routes classées » du projet de base.
//!
//! Les lignes sont stockées en bandes (centre + normale de jonction) : la largeur en pixels est
//! appliquée à chaque image, sans retesseler.

use crate::mvt::{Feature, Kind, Layer};
use egui::Color32;
use lyon_tessellation::geom::point;
use lyon_tessellation::path::Path;
use lyon_tessellation::{BuffersBuilder, FillOptions, FillRule, FillTessellator, FillVertex, VertexBuffers};
use std::collections::HashMap;

/// Ordres de dessin (du dessous au dessus).
pub const KEY_LANDCOVER: u8 = 0;
pub const KEY_LANDUSE: u8 = 1;
pub const KEY_PARK: u8 = 2;
pub const KEY_WATER: u8 = 3;
pub const KEY_BUILDING: u8 = 4;
pub const KEY_WATERWAY: u8 = 5;
pub const KEY_RAIL: u8 = 6;
/// Contours des routes : 8 + ordre (1..9) ; remplissages : 18 + ordre.
pub const KEY_CASING: u8 = 8;
pub const KEY_ROAD: u8 = 18;
pub const KEY_COUNT: usize = 28;

#[derive(Clone, Debug)]
pub struct PolyBatch {
    pub key: u8,
    pub min_zoom: f32,
    pub color: Color32,
    pub verts: Vec<[f32; 2]>,
    pub idx: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct LineBatch {
    pub key: u8,
    pub min_zoom: f32,
    pub color: Color32,
    /// Largeur en pixels à l'échelle de référence (zoom 14), sans le surplus de contour.
    pub width: f32,
    /// Pixels ajoutés à la largeur (contours).
    pub extra: f32,
    /// (position de tuile, normale de jonction déjà signée) ; deux sommets par point.
    pub verts: Vec<([f32; 2], [f32; 2])>,
    pub idx: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct Label {
    pub pos: [f32; 2],
    pub text: String,
    pub size: f32,
    pub min_zoom: f32,
    /// Plus petit = plus important.
    pub rank: u32,
}

#[derive(Clone, Debug, Default)]
pub struct TileData {
    pub polys: Vec<PolyBatch>,
    pub lines: Vec<LineBatch>,
    pub labels: Vec<Label>,
}

pub const BACKGROUND: Color32 = Color32::from_rgb(0xE8, 0xEB, 0xEF);
pub const LABEL_COLOR: Color32 = Color32::from_rgb(0x4A, 0x4F, 0x57);
pub const NIGHT_LABEL: Color32 = Color32::from_rgb(0xC0, 0xCD, 0xDD);

/// Couleur de la carte en thème nuit : les teintes vives (routes classées) restent lisibles,
/// les fonds pâles (terre, eau, parcs, bâti, routes mineures) sont assombris vers un bleu-nuit.
pub fn night(c: Color32) -> Color32 {
    if c.a() == 0 {
        return c;
    }
    let (r, g, b) = (c.r() as f32, c.g() as f32, c.b() as f32);
    let spread = r.max(g).max(b) - r.min(g).min(b);
    let out = if spread > 80.0 && r.min(g).min(b) < 160.0 {
        [r * 0.85, g * 0.85, b * 0.85]
    } else {
        [r * 0.2 + 8.0, g * 0.2 + 12.0, b * 0.2 + 20.0]
    };
    Color32::from_rgba_unmultiplied(out[0] as u8, out[1] as u8, out[2] as u8, c.a())
}

const WATER: Color32 = Color32::from_rgb(0xA9, 0xD6, 0xF2);
const PARK: Color32 = Color32::from_rgb(0xC9, 0xF0, 0xD1);
const BUILDING: Color32 = Color32::from_rgb(0xDD, 0xE1, 0xE6);

fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

#[derive(Default)]
struct Builder {
    polys: HashMap<(u8, [u8; 4], u32), PolyBatch>,
    lines: HashMap<(u8, [u8; 4], u32, u32, u32), LineBatch>,
}

impl Builder {
    fn poly(&mut self, key: u8, color: Color32, min_zoom: f32, verts: Vec<[f32; 2]>, idx: Vec<u32>) {
        let b = self.polys.entry((key, color.to_array(), min_zoom.to_bits())).or_insert_with(|| PolyBatch {
            key,
            min_zoom,
            color,
            verts: vec![],
            idx: vec![],
        });
        let base = b.verts.len() as u32;
        b.verts.extend(verts);
        b.idx.extend(idx.into_iter().map(|i| i + base));
    }

    fn line(&mut self, key: u8, color: Color32, min_zoom: f32, width: f32, extra: f32, pts: &[[f32; 2]]) {
        let strip = strip(pts);
        if strip.is_empty() {
            return;
        }
        let b = self
            .lines
            .entry((key, color.to_array(), min_zoom.to_bits(), width.to_bits(), extra.to_bits()))
            .or_insert_with(|| LineBatch { key, min_zoom, color, width, extra, verts: vec![], idx: vec![] });
        let base = b.verts.len() as u32;
        let n = strip.len() as u32 / 2;
        b.verts.extend(strip);
        for i in 0..n - 1 {
            let a = base + i * 2;
            b.idx.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
}

/// Bande de quadrilatères le long de `pts` : par point, deux sommets (+normale, −normale) avec jonction à onglet limitée.
fn strip(pts: &[[f32; 2]]) -> Vec<([f32; 2], [f32; 2])> {
    let mut p: Vec<[f32; 2]> = Vec::with_capacity(pts.len());
    for q in pts {
        if p.last().is_none_or(|l| (l[0] - q[0]).abs() + (l[1] - q[1]).abs() > 1e-7) {
            p.push(*q);
        }
    }
    if p.len() < 2 {
        return Vec::new();
    }
    let seg_normal = |a: [f32; 2], b: [f32; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = (dx * dx + dy * dy).sqrt().max(1e-12);
        [-dy / l, dx / l]
    };
    let mut out = Vec::with_capacity(p.len() * 2);
    for i in 0..p.len() {
        let n1 = if i > 0 { seg_normal(p[i - 1], p[i]) } else { seg_normal(p[0], p[1]) };
        let n2 = if i + 1 < p.len() { seg_normal(p[i], p[i + 1]) } else { n1 };
        let (mx, my) = (n1[0] + n2[0], n1[1] + n2[1]);
        let ml = (mx * mx + my * my).sqrt();
        let n = if ml < 1e-6 {
            n1
        } else {
            let m = [mx / ml, my / ml];
            let d = (m[0] * n2[0] + m[1] * n2[1]).max(0.5);
            [m[0] / d, m[1] / d]
        };
        out.push((p[i], n));
        out.push((p[i], [-n[0], -n[1]]));
    }
    out
}

fn tessellate(f: &Feature, extent: f32) -> Option<(Vec<[f32; 2]>, Vec<u32>)> {
    let mut b = Path::builder();
    let mut any = false;
    for ring in &f.parts {
        if ring.len() < 4 {
            continue;
        }
        let mut it = ring.iter().map(|p| point(p[0] / extent, p[1] / extent));
        b.begin(it.next()?);
        for p in it {
            b.line_to(p);
        }
        b.close();
        any = true;
    }
    if !any {
        return None;
    }
    let path = b.build();
    let mut buffers: VertexBuffers<[f32; 2], u32> = VertexBuffers::new();
    FillTessellator::new()
        .tessellate_path(
            &path,
            &FillOptions::tolerance(0.0004).with_fill_rule(FillRule::EvenOdd),
            &mut BuffersBuilder::new(&mut buffers, |v: FillVertex| v.position().to_array()),
        )
        .ok()?;
    Some((buffers.vertices, buffers.indices))
}

fn norm(f: &Feature, extent: f32) -> Vec<Vec<[f32; 2]>> {
    f.parts.iter().map(|l| l.iter().map(|p| [p[0] / extent, p[1] / extent]).collect()).collect()
}

/// (largeur de référence, zoom minimal, remplissage, contour, ordre)
fn road(class: &str) -> Option<(f32, f32, Color32, Color32, u8)> {
    Some(match class {
        "motorway" => (7.0, 4.0, rgb(0xA98BFF), rgb(0x9677F2), 9),
        "trunk" => (6.0, 6.0, rgb(0x19C3C3), rgb(0x12B0B0), 8),
        "primary" => (6.0, 8.0, rgb(0x62BEFF), rgb(0x4AAAF0), 7),
        "secondary" => (5.0, 9.5, rgb(0x2EE6A0), rgb(0x22D190), 6),
        "tertiary" => (4.5, 11.5, rgb(0xFFD45C), rgb(0xF0C24A), 5),
        "minor" | "street" => (3.4, 12.5, rgb(0xF7F8FA), rgb(0xC9CFD7), 4),
        "service" => (2.2, 14.0, rgb(0xF1F3F5), rgb(0xD9DDE3), 3),
        "track" | "path" | "pedestrian" => (1.3, 14.5, rgb(0xD9DDE3), Color32::TRANSPARENT, 2),
        _ => return None,
    })
}

fn landcover(class: &str) -> Option<Color32> {
    Some(match class {
        "wood" | "forest" => rgb(0xD5F0D2),
        "grass" | "meadow" | "scrub" => rgb(0xDDF3DA),
        "farmland" => rgb(0xEAEEEA),
        "sand" => rgb(0xF2EEE2),
        "ice" | "glacier" => rgb(0xF4F8FB),
        "wetland" => rgb(0xD3EBE3),
        _ => return None,
    })
}

fn landuse(class: &str) -> Option<Color32> {
    Some(match class {
        "residential" | "suburb" | "neighbourhood" => rgb(0xE4E7EB),
        "commercial" | "retail" => rgb(0xE9E4E8),
        "industrial" => rgb(0xE2E3EA),
        "cemetery" | "park" | "garden" | "playground" | "pitch" | "stadium" => PARK,
        "hospital" | "school" | "university" | "college" => rgb(0xEDEAE3),
        _ => return None,
    })
}

/// `layers` : couches décodées de la tuile (z, x, y).
pub fn build(layers: &[Layer], _z: u8) -> TileData {
    let mut b = Builder::default();
    let mut labels = Vec::new();
    for layer in layers {
        let ext = if layer.extent > 0.0 { layer.extent } else { 4096.0 };
        for f in &layer.features {
            match layer.name.as_str() {
                "landcover" | "landuse" | "park" | "water" | "building" if f.kind == Kind::Polygon => {
                    let class = f.str("class").unwrap_or("");
                    let (key, color, min_zoom) = match layer.name.as_str() {
                        "landcover" => match landcover(class) {
                            Some(c) => (KEY_LANDCOVER, c, 0.0),
                            None => continue,
                        },
                        "landuse" => match landuse(class) {
                            Some(c) => (KEY_LANDUSE, c, 7.0),
                            None => continue,
                        },
                        "park" => (KEY_PARK, PARK, 6.0),
                        "water" => (KEY_WATER, WATER, 0.0),
                        _ => (KEY_BUILDING, BUILDING, 14.0),
                    };
                    if let Some((verts, idx)) = tessellate(f, ext) {
                        b.poly(key, color, min_zoom, verts, idx);
                    }
                }
                "waterway" if f.kind == Kind::Line => {
                    let (w, mz) = match f.str("class").unwrap_or("") {
                        "river" => (2.5, 6.0),
                        "canal" => (2.0, 10.0),
                        "stream" => (1.0, 13.0),
                        _ => continue,
                    };
                    for pts in norm(f, ext) {
                        b.line(KEY_WATERWAY, WATER, mz, w, 0.0, &pts);
                    }
                }
                "transportation" if f.kind == Kind::Line => {
                    let class = f.str("class").unwrap_or("");
                    if class == "rail" {
                        for pts in norm(f, ext) {
                            b.line(KEY_RAIL, rgb(0xC3C8CF), 10.0, 1.0, 0.0, &pts);
                        }
                        continue;
                    }
                    let Some((width, min_zoom, color, casing, order)) = road(class) else { continue };
                    let tunnel = f.str("brunnel") == Some("tunnel");
                    let fill = if tunnel { color.gamma_multiply(0.6) } else { color };
                    for pts in norm(f, ext) {
                        if casing != Color32::TRANSPARENT {
                            b.line(KEY_CASING + order, casing, min_zoom, width, 2.4, &pts);
                        }
                        b.line(KEY_ROAD + order, fill, min_zoom, width, 0.0, &pts);
                    }
                }
                "place" if f.kind == Kind::Point => {
                    let (Some(name), Some(p)) = (f.str("name:latin").or_else(|| f.str("name")), f.parts.first().and_then(|p| p.first()))
                    else {
                        continue;
                    };
                    let (size, min_zoom, base) = match f.str("class").unwrap_or("") {
                        "country" => (16.0, 2.0, 0),
                        "state" | "province" => (13.0, 5.0, 20),
                        "city" => (15.0, 4.0, 40),
                        "town" => (13.5, 8.0, 60),
                        "village" => (12.0, 10.0, 80),
                        "suburb" | "quarter" | "neighbourhood" => (11.0, 12.5, 100),
                        "hamlet" | "isolated_dwelling" => (10.5, 13.0, 120),
                        _ => continue,
                    };
                    labels.push(Label {
                        pos: [p[0] / ext, p[1] / ext],
                        text: name.to_string(),
                        size,
                        min_zoom,
                        rank: base + f.num("rank").unwrap_or(50.0) as u32,
                    });
                }
                _ => {}
            }
        }
    }
    TileData { polys: b.polys.into_values().collect(), lines: b.lines.into_values().collect(), labels }
}
