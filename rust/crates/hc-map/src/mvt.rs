//! Décodeur minimal de tuiles vectorielles Mapbox (MVT, protobuf) : couches, entités, tags, géométries.

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Point,
    Line,
    Polygon,
}

#[derive(Clone, Debug)]
pub enum Tag {
    Str(String),
    Num(f64),
    Bool(bool),
}

#[derive(Clone, Debug)]
pub struct Feature {
    pub kind: Kind,
    /// Anneaux / lignes / points en unités de tuile (0..extent).
    pub parts: Vec<Vec<[f32; 2]>>,
    pub tags: HashMap<String, Tag>,
}

impl Feature {
    pub fn str(&self, k: &str) -> Option<&str> {
        match self.tags.get(k) {
            Some(Tag::Str(s)) => Some(s),
            _ => None,
        }
    }
    pub fn num(&self, k: &str) -> Option<f64> {
        match self.tags.get(k) {
            Some(Tag::Num(n)) => Some(*n),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub name: String,
    pub extent: f32,
    pub features: Vec<Feature>,
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn done(&self) -> bool {
        self.i >= self.b.len()
    }
    fn varint(&mut self) -> Option<u64> {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let byte = *self.b.get(self.i)?;
            self.i += 1;
            v |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Some(v);
            }
            shift += 7;
            if shift > 63 {
                return None;
            }
        }
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.varint()? as usize;
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    /// (numéro de champ, type de fil)
    fn key(&mut self) -> Option<(u64, u64)> {
        let k = self.varint()?;
        Some((k >> 3, k & 7))
    }
    fn skip(&mut self, wire: u64) -> Option<()> {
        match wire {
            0 => {
                self.varint()?;
            }
            1 => self.i += 8,
            2 => {
                self.bytes()?;
            }
            5 => self.i += 4,
            _ => return None,
        }
        Some(())
    }
}

fn zigzag(v: u64) -> i64 {
    ((v >> 1) as i64) ^ -((v & 1) as i64)
}

fn decode_geometry(cmds: &[u32], kind: Kind) -> Vec<Vec<[f32; 2]>> {
    let mut parts: Vec<Vec<[f32; 2]>> = Vec::new();
    let (mut x, mut y) = (0i64, 0i64);
    let mut i = 0;
    while i < cmds.len() {
        let (id, count) = (cmds[i] & 7, (cmds[i] >> 3) as usize);
        i += 1;
        match id {
            1 | 2 => {
                for _ in 0..count {
                    if i + 1 >= cmds.len() {
                        return parts;
                    }
                    x += zigzag(u64::from(cmds[i]));
                    y += zigzag(u64::from(cmds[i + 1]));
                    i += 2;
                    let p = [x as f32, y as f32];
                    if id == 1 {
                        parts.push(vec![p]);
                    } else if let Some(last) = parts.last_mut() {
                        last.push(p);
                    }
                }
            }
            7 => {
                if kind == Kind::Polygon
                    && let Some(last) = parts.last_mut()
                    && let Some(first) = last.first().copied()
                {
                    last.push(first);
                }
            }
            _ => return parts,
        }
    }
    parts
}

fn decode_value(b: &[u8]) -> Option<Tag> {
    let mut r = Reader { b, i: 0 };
    let mut out = None;
    while !r.done() {
        let (f, w) = r.key()?;
        match (f, w) {
            (1, 2) => out = Some(Tag::Str(String::from_utf8_lossy(r.bytes()?).into_owned())),
            (2, 5) => {
                let v = f32::from_le_bytes(r.b.get(r.i..r.i + 4)?.try_into().ok()?);
                r.i += 4;
                out = Some(Tag::Num(f64::from(v)));
            }
            (3, 1) => {
                let v = f64::from_le_bytes(r.b.get(r.i..r.i + 8)?.try_into().ok()?);
                r.i += 8;
                out = Some(Tag::Num(v));
            }
            (4, 0) | (5, 0) => out = Some(Tag::Num(r.varint()? as f64)),
            (6, 0) => out = Some(Tag::Num(zigzag(r.varint()?) as f64)),
            (7, 0) => out = Some(Tag::Bool(r.varint()? != 0)),
            (_, w) => r.skip(w)?,
        }
    }
    out
}

fn decode_layer(b: &[u8]) -> Option<Layer> {
    let mut r = Reader { b, i: 0 };
    let (mut name, mut extent) = (String::new(), 4096.0);
    let (mut keys, mut values): (Vec<String>, Vec<Tag>) = (Vec::new(), Vec::new());
    let mut raw: Vec<&[u8]> = Vec::new();
    while !r.done() {
        let (f, w) = r.key()?;
        match (f, w) {
            (1, 2) => name = String::from_utf8_lossy(r.bytes()?).into_owned(),
            (2, 2) => raw.push(r.bytes()?),
            (3, 2) => keys.push(String::from_utf8_lossy(r.bytes()?).into_owned()),
            (4, 2) => values.push(decode_value(r.bytes()?).unwrap_or(Tag::Bool(false))),
            (5, 0) => extent = r.varint()? as f32,
            (_, w) => r.skip(w)?,
        }
    }
    let mut features = Vec::new();
    for fb in raw {
        let mut r = Reader { b: fb, i: 0 };
        let (mut kind, mut tags_raw, mut geom) = (0u64, Vec::new(), Vec::new());
        while !r.done() {
            let (f, w) = r.key()?;
            match (f, w) {
                (2, 2) => {
                    let mut p = Reader { b: r.bytes()?, i: 0 };
                    while !p.done() {
                        tags_raw.push(p.varint()? as usize);
                    }
                }
                (3, 0) => kind = r.varint()?,
                (4, 2) => {
                    let mut p = Reader { b: r.bytes()?, i: 0 };
                    while !p.done() {
                        geom.push(p.varint()? as u32);
                    }
                }
                (_, w) => r.skip(w)?,
            }
        }
        let kind = match kind {
            1 => Kind::Point,
            2 => Kind::Line,
            3 => Kind::Polygon,
            _ => continue,
        };
        let mut tags = HashMap::new();
        for kv in tags_raw.chunks(2) {
            if let [k, v] = kv
                && let (Some(k), Some(v)) = (keys.get(*k), values.get(*v))
            {
                tags.insert(k.clone(), v.clone());
            }
        }
        features.push(Feature { kind, parts: decode_geometry(&geom, kind), tags });
    }
    Some(Layer { name, extent, features })
}

/// Décode une tuile (déjà décompressée).
pub fn decode(bytes: &[u8]) -> Vec<Layer> {
    let mut r = Reader { b: bytes, i: 0 };
    let mut out = Vec::new();
    while !r.done() {
        let Some((f, w)) = r.key() else { break };
        if f == 3 && w == 2 {
            let Some(b) = r.bytes() else { break };
            if let Some(l) = decode_layer(b) {
                out.push(l);
            }
        } else if r.skip(w).is_none() {
            break;
        }
    }
    out
}
