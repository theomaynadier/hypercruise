//! Fichiers RD5 : index de tuile (`PhysicalFile.java`), sous-index par degré (`OsmFile.java`) et
//! décodage d'un micro-cache (partie lecture de `DirectWeaver.java`).
//!
//! Un RD5 couvre 5°×5° ; chaque degré est découpé en `divisor`² micro-caches (32 dans le format
//! actuel). Le décodage produit une [`DecodedCell`] neutre, dans l'ordre exact du flux ; le tissage
//! dans le graphe (nœuds creux, liens externes) est fait ensuite par `NodesCache`.

use crate::codec::{NoisyDiffCoder, TagValueCoder, TagValueValidator};
use crate::util::bit_coder::BitReader;
use crate::util::byte_reader::ByteDataReader;
use crate::util::crc32;
use std::fs::File;
use std::io;
use std::os::unix::fs::FileExt;
use std::path::Path;
use std::sync::{Arc, OnceLock};

/// Un micro-cache réel fait quelques dizaines de Ko ; au-delà, l'index du fichier est corrompu.
const MAX_CELL_BYTES: i32 = 64 << 20;

fn err(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// Un fichier RD5 ouvert.
pub struct PhysicalFile {
    file: File,
    pub file_name: String,
    pub file_index: [i64; 25],
    pub file_header_crcs: Option<[i32; 25]>,
    pub creation_time: i64,
    pub divisor: i32,
    pub elevation_type: i8,
}

impl PhysicalFile {
    /// `lookup_version` : version attendue de `lookups.dat` (`None` = pas de contrôle).
    pub fn open(path: &Path, lookup_version: Option<i16>) -> io::Result<Self> {
        let file = File::open(path)?;
        let mut head = [0u8; 200];
        file.read_exact_at(&mut head, 0)?;
        let file_index_crc = crc32::crc(&head);
        let mut dis = ByteDataReader::new(&head);
        let mut file_index = [0i64; 25];
        for (i, slot) in file_index.iter_mut().enumerate() {
            let lv = dis.read_long();
            let read_version = (lv >> 48) as i16;
            if let (0, Some(v)) = (i, lookup_version)
                && read_version != v
            {
                return Err(err(format!("lookup version mismatch (old rd5?) lookups.dat={v} {}={read_version}", path.display())));
            }
            *slot = lv & 0xffff_ffff_ffff;
        }
        let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut pf = Self { file, file_name, file_index, file_header_crcs: None, creation_time: 0, divisor: 80, elevation_type: 3 };

        let len = pf.file.metadata()?.len() as i64;
        let pos = pf.file_index[24];
        let mut extra_len = 8 + 26 * 4;
        if len == pos {
            return Ok(pf);
        }
        if len - pos > extra_len {
            extra_len += 1;
        }
        if len < pos + extra_len {
            return Err(err(format!("file of size {len} too short, should be {}", pos + extra_len)));
        }
        let mut extra = vec![0u8; extra_len as usize];
        pf.file.read_exact_at(&mut extra, pos as u64)?;
        let mut dis = ByteDataReader::new(&extra);
        pf.creation_time = dis.read_long();
        let crc_data = dis.read_int();
        pf.divisor = if crc_data == file_index_crc {
            80
        } else if crc_data ^ 2 == file_index_crc {
            32
        } else {
            return Err(err("top index checksum error"));
        };
        let mut crcs = [0i32; 25];
        for c in crcs.iter_mut() {
            *c = dis.read_int();
        }
        pf.file_header_crcs = Some(crcs);
        if dis.has_more_data() {
            pf.elevation_type = dis.read_byte();
        }
        Ok(pf)
    }

    /// Version de `lookups.dat` utilisée pour produire le fichier.
    pub fn lookup_version(path: &Path) -> io::Result<i16> {
        let mut head = [0u8; 8];
        File::open(path)?.read_exact_at(&mut head, 0)?;
        Ok((ByteDataReader::new(&head).read_long() >> 48) as i16)
    }
}

/// Un degré carré d'un RD5 (`OsmFile.java`), sans l'état du cache.
pub struct OsmFile {
    pf: Arc<PhysicalFile>,
    pub lon_degree: i32,
    pub lat_degree: i32,
    file_offset: i64,
    pos_idx: Option<Vec<i32>>,
    pub divisor: i32,
    pub cellsize: i32,
    indexsize: i32,
}

impl OsmFile {
    pub fn new(pf: Arc<PhysicalFile>, lon_degree: i32, lat_degree: i32) -> io::Result<Self> {
        let tile_index = ((lon_degree % 5) * 5 + lat_degree % 5) as usize;
        let divisor = pf.divisor;
        let ncaches = (divisor * divisor) as usize;
        let indexsize = (ncaches * 4) as i32;
        let file_offset = if tile_index > 0 { pf.file_index[tile_index - 1] } else { 200 };
        let mut f = Self { lon_degree, lat_degree, file_offset, pos_idx: None, divisor, cellsize: 1_000_000 / divisor, indexsize, pf };
        if file_offset == f.pf.file_index[tile_index] {
            return Ok(f);
        }
        let mut buf = vec![0u8; indexsize as usize];
        f.pf.file.read_exact_at(&mut buf, file_offset as u64)?;
        if let Some(crcs) = &f.pf.file_header_crcs
            && crcs[tile_index] != crc32::crc(&buf)
        {
            return Err(err("sub index checksum error"));
        }
        let mut dis = ByteDataReader::new(&buf);
        f.pos_idx = Some((0..ncaches).map(|_| dis.read_int()).collect());
        Ok(f)
    }

    pub fn has_data(&self) -> bool {
        self.pos_idx.is_some()
    }

    pub fn file_name(&self) -> &str {
        &self.pf.file_name
    }

    pub fn elevation_type(&self) -> i8 {
        self.pf.elevation_type
    }

    fn pos(&self, idx: i32) -> i32 {
        if idx == -1 { self.indexsize } else { self.pos_idx.as_ref().map_or(0, |p| p[idx as usize]) }
    }

    pub fn sub_idx(&self, lon_idx: i32, lat_idx: i32) -> i32 {
        (lat_idx - self.divisor * self.lat_degree) * self.divisor + (lon_idx - self.divisor * self.lon_degree)
    }

    /// Octets bruts du micro-cache (avec les 4 octets de CRC finaux), vide si la case est vide.
    pub fn raw_cell(&self, lon_idx: i32, lat_idx: i32) -> io::Result<Vec<u8>> {
        let sub = self.sub_idx(lon_idx, lat_idx);
        let start = self.pos(sub - 1);
        let end = self.pos(sub);
        let size = end - start;
        if size <= 0 {
            return Ok(Vec::new());
        }
        let mut buf = vec![0u8; size as usize];
        self.pf.file.read_exact_at(&mut buf, (self.file_offset + start as i64) as u64)?;
        Ok(buf)
    }

    /// Décode un micro-cache, contrôle de CRC compris (même règle que `OsmFile.createMicroCache`).
    pub fn decode_cell(
        &self,
        lon_idx: i32,
        lat_idx: i32,
        way_validator: Option<&mut dyn TagValueValidator>,
    ) -> io::Result<Option<DecodedCell>> {
        let mut raw = Vec::new();
        let mut cell = DecodedCell::default();
        Ok(self.decode_cell_into(lon_idx, lat_idx, way_validator, true, &mut raw, &mut cell)?.then_some(cell))
    }

    /// Comme `decode_cell`, dans des tampons réutilisés ; faux si la case est vide.
    pub fn decode_cell_into(
        &self,
        lon_idx: i32,
        lat_idx: i32,
        way_validator: Option<&mut dyn TagValueValidator>,
        want_transfer: bool,
        raw: &mut Vec<u8>,
        cell: &mut DecodedCell,
    ) -> io::Result<bool> {
        let sub = self.sub_idx(lon_idx, lat_idx);
        let start = self.pos(sub - 1);
        let end = self.pos(sub);
        let size = end - start;
        if size <= 0 {
            return Ok(false);
        }
        if size > MAX_CELL_BYTES {
            return Err(err("corrupt cell: size"));
        }
        raw.clear();
        raw.resize(size as usize, 0);
        self.pf.file.read_exact_at(raw, (self.file_offset + start as i64) as u64)?;
        // Somme de contrôle d'abord : un fichier abîmé ne doit jamais atteindre le décodeur.
        check_crc(raw)?;
        let mut bc = BitReader::new(raw);
        decode_cell_into(&mut bc, lon_idx, lat_idx, self.divisor, way_validator, want_transfer, cell).map_err(err)?;
        if bc.reading_bit_position() as i64 > bc.bit_len() {
            return Err(err("truncated cell"));
        }
        Ok(true)
    }

    /// Contrôle seul de la somme du micro-cache (`PhysicalFile.checkFileIntegrity`).
    pub fn check_cell(&self, lon_idx: i32, lat_idx: i32) -> io::Result<()> {
        let ab = self.raw_cell(lon_idx, lat_idx)?;
        if ab.is_empty() { Ok(()) } else { check_crc(&ab) }
    }
}

fn check_crc(ab: &[u8]) -> io::Result<()> {
    if ab.len() < 4 {
        return Err(err("truncated cell"));
    }
    let n = ab.len() - 4;
    let crc_data = crc32::crc(&ab[..n]);
    let crc_footer = ByteDataReader::at(ab, n).read_int();
    if crc_data == crc_footer {
        Err(err("old, unsupported data-format"))
    } else if crc_data ^ 2 != crc_footer {
        Err(err("checkum error"))
    } else {
        Ok(())
    }
}

/// Restriction de tourner attachée à un nœud (`TurnRestriction.java`, partie données).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnRestriction {
    pub is_positive: bool,
    pub exceptions: i16,
    pub from_lon: i32,
    pub from_lat: i32,
    pub to_lon: i32,
    pub to_lat: i32,
}

#[derive(Clone, Debug)]
pub enum LinkTarget {
    /// Index d'un nœud du même micro-cache.
    Internal(usize),
    /// Nœud d'un autre micro-cache, par ses coordonnées.
    External { ilon: i32, ilat: i32 },
}

/// Lien décodé ; `geometry` et `transfer` sont des plages dans les tampons de la case.
#[derive(Clone, Debug)]
pub struct DecodedLink {
    pub target: LinkTarget,
    pub is_reverse: bool,
    /// `None` : voie filtrée par le validateur (pas de lien créé, mais la géométrie a été lue).
    pub way_tags: Option<Arc<[u8]>>,
    pub access_type: i32,
    /// Géométrie intermédiaire codée (dlon, dlat, dele) en varints signés (vide : aucune).
    pub geometry: std::ops::Range<u32>,
    /// Points intermédiaires absolus (pour l'appariement des points de passage).
    pub transfer: std::ops::Range<u32>,
}

#[derive(Clone, Debug)]
pub struct DecodedNode {
    pub ilon: i32,
    pub ilat: i32,
    pub selev: i16,
    pub description: Option<Arc<[u8]>>,
    pub restrictions: std::ops::Range<u32>,
    pub links: std::ops::Range<u32>,
}

/// Case décodée en tableaux plats, réutilisables d'une case à l'autre (pas d'allocation par nœud).
#[derive(Clone, Debug, Default)]
pub struct DecodedCell {
    pub nodes: Vec<DecodedNode>,
    pub links: Vec<DecodedLink>,
    pub restrictions: Vec<TurnRestriction>,
    pub geom: Vec<u8>,
    pub transfer: Vec<(i32, i32)>,
    faid: Vec<i32>,
}

impl DecodedCell {
    pub fn clear(&mut self) {
        self.nodes.clear();
        self.links.clear();
        self.restrictions.clear();
        self.geom.clear();
        self.transfer.clear();
    }

    pub fn links_of(&self, n: &DecodedNode) -> &[DecodedLink] {
        &self.links[n.links.start as usize..n.links.end as usize]
    }

    pub fn restrictions_of(&self, n: &DecodedNode) -> &[TurnRestriction] {
        &self.restrictions[n.restrictions.start as usize..n.restrictions.end as usize]
    }

    pub fn geometry_of(&self, l: &DecodedLink) -> &[u8] {
        &self.geom[l.geometry.start as usize..l.geometry.end as usize]
    }

    pub fn transfer_of(&self, l: &DecodedLink) -> &[(i32, i32)] {
        &self.transfer[l.transfer.start as usize..l.transfer.end as usize]
    }
}

fn expand_table() -> &'static [[i64; 1024]; 3] {
    static T: OnceLock<[[i64; 1024]; 3]> = OnceLock::new();
    T.get_or_init(|| {
        fn expand(mut id32: i32) -> i64 {
            let (mut dlon, mut dlat) = (0i32, 0i32);
            let mut bm = 1;
            while bm < 0x8000 {
                if id32 & 1 != 0 {
                    dlon |= bm;
                }
                if id32 & 2 != 0 {
                    dlat |= bm;
                }
                id32 >>= 2;
                bm <<= 1;
            }
            ((dlon as i64) << 32) | dlat as i64
        }
        let mut t = [[0i64; 1024]; 3];
        for (k, row) in t.iter_mut().enumerate() {
            for (i, v) in row.iter_mut().enumerate() {
                *v = expand((i as i32) << (10 * k));
            }
        }
        t
    })
}

fn varint_signed(out: &mut Vec<u8>, v: i32) {
    // ByteDataWriter.writeVarLengthSigned : zigzag BRouter (signe dans le bit 0).
    let mut u = if v < 0 { ((-v) << 1) | 1 } else { v << 1 } as u32;
    loop {
        let mut b = (u & 0x7f) as u8;
        u >>= 7;
        if u != 0 {
            b |= 0x80;
        }
        out.push(b);
        if u == 0 {
            break;
        }
    }
}

/// Décode un micro-cache dans l'ordre exact de `DirectWeaver` (nouvelle case).
pub fn decode_cell(
    bc: &mut BitReader,
    lon_idx: i32,
    lat_idx: i32,
    divisor: i32,
    way_validator: Option<&mut dyn TagValueValidator>,
) -> DecodedCell {
    let mut out = DecodedCell::default();
    decode_cell_into(bc, lon_idx, lat_idx, divisor, way_validator, true, &mut out).expect("cellule corrompue");
    out
}

/// Décode un micro-cache dans `out` (vidé d'abord). `want_transfer` : garder les points
/// intermédiaires pour l'apparieur de points de passage.
pub fn decode_cell_into(
    bc: &mut BitReader,
    lon_idx: i32,
    lat_idx: i32,
    divisor: i32,
    way_validator: Option<&mut dyn TagValueValidator>,
    want_transfer: bool,
    out: &mut DecodedCell,
) -> Result<(), &'static str> {
    out.clear();
    let cellsize = 1_000_000 / divisor;
    let id64_base = ((lon_idx.wrapping_mul(cellsize) as i64) << 32) | (lat_idx.wrapping_mul(cellsize) as i64 & 0xffff_ffff);
    let way_tag_coder = TagValueCoder::new(bc, way_validator);
    let node_tag_coder = TagValueCoder::new(bc, None);
    let node_idx_diff = NoisyDiffCoder::new(bc);
    let node_ele_diff = NoisyDiffCoder::new(bc);
    let ext_lon_diff = NoisyDiffCoder::new(bc);
    let ext_lat_diff = NoisyDiffCoder::new(bc);
    let trans_ele_diff = NoisyDiffCoder::new(bc);

    let size = bc.decode_noisy_number(5);
    if size < 0 || i64::from(size) > bc.bit_len() {
        return Err("corrupt cell: node count");
    }
    let size = size as usize;
    out.faid.clear();
    out.faid.resize(size, 0);
    bc.decode_sorted_array(&mut out.faid, 0, size as i32, 29, 0);
    let t = expand_table();
    for i in 0..size {
        let id32 = out.faid[i];
        let id = id64_base + t[0][(id32 & 1023) as usize] + t[1][((id32 >> 10) & 1023) as usize] + t[2][((id32 >> 20) & 1023) as usize];
        out.nodes.push(DecodedNode {
            ilon: (id >> 32) as i32,
            ilat: id as i32,
            selev: 0,
            description: None,
            restrictions: 0..0,
            links: 0..0,
        });
    }

    let _netdatasize = bc.decode_noisy_number(10);
    let mut selev = 0i32;
    for n in 0..size {
        let (ilon, ilat) = (out.nodes[n].ilon, out.nodes[n].ilat);
        let tr_start = out.restrictions.len() as u32;
        let mut tr_exceptions: i16 = 0;
        loop {
            let feature_id = bc.decode_var_bits();
            if feature_id == 0 {
                break;
            }
            let bitsize = bc.decode_noisy_number(5);
            if feature_id == 2 {
                tr_exceptions = bc.decode_bounded(1023) as i16;
            } else if feature_id == 1 {
                let is_positive = bc.decode_bit();
                let tr = TurnRestriction {
                    exceptions: tr_exceptions,
                    is_positive,
                    from_lon: ilon + bc.decode_noisy_diff(10),
                    from_lat: ilat + bc.decode_noisy_diff(10),
                    to_lon: ilon + bc.decode_noisy_diff(10),
                    to_lat: ilat + bc.decode_noisy_diff(10),
                };
                tr_exceptions = 0;
                out.restrictions.push(tr);
            } else {
                for _ in 0..bitsize {
                    bc.decode_bit();
                }
            }
        }
        out.nodes[n].restrictions = tr_start..out.restrictions.len() as u32;
        selev += node_ele_diff.decode_signed_value(bc);
        out.nodes[n].selev = selev as i16;
        out.nodes[n].description = node_tag_coder.decode_tag_value_set(bc).map(|w| w.data.clone());

        let links_start = out.links.len() as u32;
        let links = bc.decode_noisy_number(1);
        if links < 0 || i64::from(links) > bc.bit_len() {
            return Err("corrupt cell: link count");
        }
        for _ in 0..links {
            let node_idx = (n as i32).wrapping_add(node_idx_diff.decode_signed_value(bc));
            if node_idx < 0 || node_idx as usize >= size {
                return Err("corrupt cell: node index");
            }
            let node_idx = node_idx as usize;
            let mut is_reverse = false;
            let (mut dlon_rem, mut dlat_rem);
            if node_idx != n {
                dlon_rem = out.nodes[node_idx].ilon - ilon;
                dlat_rem = out.nodes[node_idx].ilat - ilat;
            } else {
                is_reverse = bc.decode_bit();
                dlon_rem = ext_lon_diff.decode_signed_value(bc);
                dlat_rem = ext_lat_diff.decode_signed_value(bc);
            }
            let way_tags = way_tag_coder.decode_tag_value_set(bc);
            let (access_type, way_tags) = match way_tags {
                Some(w) => (w.access_type, Some(w.data.clone())),
                None => (0, None),
            };
            let (linklon, linklat) = (ilon + dlon_rem, ilat + dlat_rem);
            let geom_start = out.geom.len() as u32;
            let transfer_start = out.transfer.len() as u32;
            if !is_reverse {
                let transcount = bc.decode_var_bits();
                if transcount < 0 || i64::from(transcount) > bc.bit_len() {
                    return Err("corrupt cell: transfer count");
                }
                let mut count = transcount + 1;
                for _ in 0..transcount {
                    let dlon = bc.decode_predicted_value(dlon_rem / count);
                    let dlat = bc.decode_predicted_value(dlat_rem / count);
                    dlon_rem -= dlon;
                    dlat_rem -= dlat;
                    count -= 1;
                    let elediff = trans_ele_diff.decode_signed_value(bc);
                    if way_tags.is_some() {
                        varint_signed(&mut out.geom, dlon);
                        varint_signed(&mut out.geom, dlat);
                        varint_signed(&mut out.geom, elediff);
                    }
                    if want_transfer {
                        out.transfer.push((linklon - dlon_rem, linklat - dlat_rem));
                    }
                }
            }
            let target = if node_idx != n { LinkTarget::Internal(node_idx) } else { LinkTarget::External { ilon: linklon, ilat: linklat } };
            out.links.push(DecodedLink {
                target,
                is_reverse,
                access_type,
                way_tags,
                geometry: geom_start..out.geom.len() as u32,
                transfer: transfer_start..out.transfer.len() as u32,
            });
        }
        out.nodes[n].links = links_start..out.links.len() as u32;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::varint_signed;
    use crate::util::byte_reader::ByteDataReader;

    #[test]
    fn varint_signe_relu_par_byte_data_reader() {
        for v in [0, 1, -1, 63, -64, 300, -300, 1 << 20, -(1 << 27)] {
            let mut out = Vec::new();
            varint_signed(&mut out, v);
            assert_eq!(ByteDataReader::new(&out).read_var_length_signed(), v);
        }
    }
}
