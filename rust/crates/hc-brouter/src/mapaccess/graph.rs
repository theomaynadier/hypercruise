//! Graphe routier en mémoire (`OsmNode`, `OsmLink`, `OsmNodesMap`, `TurnRestriction`,
//! `GeometryDecoder`).
//!
//! En Java, un lien est un objet partagé par ses deux nœuds : `n1 → n2`, chaîné dans la liste de
//! `n1` par `next` et dans celle de `n2` par `previous`. On garde exactement cette structure, avec
//! des indices dans deux arènes : l'ordre de parcours des liens d'un nœud conditionne l'ordre
//! d'exploration de l'A*, donc la parité des résultats.

use super::rd5::{DecodedCell, LinkTarget, TurnRestriction};
use crate::util::byte_reader::ByteDataReader;
use crate::util::cheap_ruler;
use rustc_hash::FxHashMap as HashMap;
use std::sync::Arc;

pub type NodeId = u32;
pub type LinkId = u32;
/// Index d'un chemin (`OsmPath`) dans l'arène du moteur ; les « link holders » de Java.
pub type HolderId = u32;

pub const HOLLOW_ELEV: i16 = -12345;

#[derive(Clone, Debug)]
pub struct Node {
    pub ilon: i32,
    pub ilat: i32,
    pub selev: i16,
    pub description: Option<Arc<[u8]>>,
    /// Dans l'ordre de parcours Java (dernière ajoutée en tête).
    pub restrictions: Vec<TurnRestriction>,
    pub visit_id: i32,
    pub firstlink: Option<LinkId>,
    /// En Java, `OsmNode` hérite d'`OsmLink` : l'objet nœud peut servir de lien. Index de ce
    /// « lien-nœud » s'il a déjà servi (sa description est lue par `KinematicPrePath`).
    pub self_link: Option<LinkId>,
}

impl Node {
    fn new(ilon: i32, ilat: i32) -> Self {
        Self { ilon, ilat, selev: i16::MIN, description: None, restrictions: Vec::new(), visit_id: 0, firstlink: None, self_link: None }
    }

    pub fn is_hollow(&self) -> bool {
        self.selev == HOLLOW_ELEV
    }

    pub fn id_from_pos(&self) -> i64 {
        ((self.ilon as i64) << 32) | (self.ilat as i64 & 0xffff_ffff)
    }

    pub fn elev(&self) -> f64 {
        self.selev as f64 / 4.0
    }

    /// `calcDistance` : distance entière, au moins 1 m.
    pub fn calc_distance(&self, ilon: i32, ilat: i32) -> i32 {
        (cheap_ruler::distance(self.ilon, self.ilat, ilon, ilat).round()).max(1.0) as i32
    }
}

#[derive(Clone, Debug, Default)]
pub struct Link {
    pub description: Option<Arc<[u8]>>,
    /// Plage (début, longueur) dans `Graph::geom`.
    pub geometry: Option<(u32, u32)>,
    pub n1: Option<NodeId>,
    pub n2: Option<NodeId>,
    pub previous: Option<LinkId>,
    pub next: Option<LinkId>,
    pub first_holder: Option<HolderId>,
    pub reverse_holder: Option<HolderId>,
}

impl Link {
    #[inline]
    pub fn target(&self, source: Option<NodeId>) -> Option<NodeId> {
        if self.n2 != source && self.n2.is_some() { self.n2 } else { self.n1 }
    }

    #[inline]
    pub fn next_for(&self, source: Option<NodeId>) -> Option<LinkId> {
        if self.n2 != source && self.n2.is_some() { self.next } else { self.previous }
    }

    #[inline]
    pub fn is_reverse(&self, source: Option<NodeId>) -> bool {
        self.n1 != source && self.n1.is_some()
    }

    pub fn is_bidirectional(&self) -> bool {
        self.n1.is_some() && self.n2.is_some()
    }

    pub fn is_unused(&self) -> bool {
        self.n1.is_none() && self.n2.is_none()
    }

    pub fn first_holder_for(&self, source: Option<NodeId>) -> Option<HolderId> {
        if self.n2.is_some() && self.n2 != source {
            self.first_holder
        } else if self.n1.is_some() && self.n1 != source {
            self.reverse_holder
        } else {
            panic!("internal error: getFirstLinkHolder: unknown source")
        }
    }

    pub fn set_first_holder_for(&mut self, holder: Option<HolderId>, source: Option<NodeId>) {
        if self.n2.is_some() && self.n2 != source {
            self.first_holder = holder;
        } else if self.n1.is_some() && self.n1 != source {
            self.reverse_holder = holder;
        } else {
            panic!("internal error: setFirstLinkHolder: unknown source")
        }
    }
}

/// `TurnRestriction.isTurnForbidden`.
pub fn is_turn_forbidden(
    restrictions: &[TurnRestriction],
    from_lon: i32,
    from_lat: i32,
    to_lon: i32,
    to_lat: i32,
    bike_mode: bool,
    car_mode: bool,
) -> bool {
    let (mut any_positive, mut positive, mut negative) = (false, false, false);
    for tr in restrictions {
        if (tr.exceptions & 1 != 0 && bike_mode) || (tr.exceptions & 2 != 0 && car_mode) {
            continue;
        }
        if tr.from_lon == from_lon && tr.from_lat == from_lat {
            if tr.is_positive {
                any_positive = true;
            }
            if tr.to_lon == to_lon && tr.to_lat == to_lat {
                if tr.is_positive {
                    positive = true;
                } else {
                    negative = true;
                }
            }
        }
    }
    !positive && (any_positive || negative)
}

/// Point intermédiaire d'un lien (`OsmTransferNode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferNode {
    pub ilon: i32,
    pub ilat: i32,
    pub selev: i16,
}

/// `GeometryDecoder.decodeGeometry` : points intermédiaires dans le sens de parcours.
pub fn decode_geometry(geometry: &[u8], source: (i32, i32, i16), target: (i32, i32, i16), reverse_link: bool) -> Vec<TransferNode> {
    let mut out = Vec::new();
    decode_geometry_into(&mut out, geometry, source, target, reverse_link);
    out
}

/// Comme `decode_geometry`, dans un tampon réutilisé (vidé d'abord).
pub fn decode_geometry_into(
    out: &mut Vec<TransferNode>,
    geometry: &[u8],
    source: (i32, i32, i16),
    target: (i32, i32, i16),
    reverse_link: bool,
) {
    out.clear();
    let start = if reverse_link { target } else { source };
    let mut r = ByteDataReader::new(geometry);
    let (mut olon, mut olat, mut oselev) = (start.0, start.1, start.2 as i32);
    while r.has_more_data() {
        let ilon = olon + r.read_var_length_signed();
        let ilat = olat + r.read_var_length_signed();
        let selev = (oselev + r.read_var_length_signed()) as i16;
        olon = ilon;
        olat = ilat;
        oselev = selev as i32;
        out.push(TransferNode { ilon, ilat, selev });
    }
    if reverse_link {
        out.reverse();
    }
}

/// Graphe + table des nœuds creux et compteurs mémoire (`OsmNodesMap`).
#[derive(Clone, Debug)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    /// Géométries des liens, bout à bout (une allocation pour tout le graphe).
    pub geom: Vec<u8>,
    hmap: HashMap<(i32, i32), NodeId>,
    pub nodes_created: i32,
    pub maxmem: i64,
    currentmaxmem: i64,
    pub last_visit_id: i32,
    pub base_id: i32,
    pub destination: Option<(i32, i32)>,
    pub current_path_cost: i32,
    pub current_max_cost: i32,
    pub end_node1: Option<NodeId>,
    pub end_node2: Option<NodeId>,
    pub cleanup_mode: i32,
    nodes2check: Vec<NodeId>,
}

impl Default for Graph {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            links: Vec::new(),
            geom: Vec::new(),
            hmap: HashMap::default(),
            nodes_created: 0,
            maxmem: 0,
            currentmaxmem: 4_000_000,
            last_visit_id: 1000,
            base_id: 1000,
            destination: None,
            current_path_cost: 0,
            current_max_cost: 1_000_000_000,
            end_node1: None,
            end_node2: None,
            cleanup_mode: 0,
            nodes2check: Vec::new(),
        }
    }
}

impl Graph {
    #[inline]
    pub fn node(&self, n: NodeId) -> &Node {
        &self.nodes[n as usize]
    }

    #[inline]
    pub fn node_mut(&mut self, n: NodeId) -> &mut Node {
        &mut self.nodes[n as usize]
    }

    #[inline]
    pub fn link(&self, l: LinkId) -> &Link {
        &self.links[l as usize]
    }

    /// Géométrie codée d'un lien.
    pub fn link_geometry(&self, l: LinkId) -> Option<&[u8]> {
        self.links[l as usize].geometry.map(|(s, n)| &self.geom[s as usize..(s + n) as usize])
    }

    #[inline]
    pub fn link_mut(&mut self, l: LinkId) -> &mut Link {
        &mut self.links[l as usize]
    }

    pub fn new_node(&mut self, ilon: i32, ilat: i32) -> NodeId {
        self.nodes.push(Node::new(ilon, ilat));
        self.nodes.len() as NodeId - 1
    }

    pub fn new_hollow_node(&mut self, ilon: i32, ilat: i32) -> NodeId {
        let n = self.new_node(ilon, ilat);
        self.nodes[n as usize].selev = HOLLOW_ELEV;
        n
    }

    pub fn new_link(&mut self, n1: Option<NodeId>, n2: Option<NodeId>) -> LinkId {
        self.links.push(Link { n1, n2, ..Link::default() });
        self.links.len() as LinkId - 1
    }

    /// L'objet nœud utilisé comme lien (créé à la première utilisation).
    pub fn node_as_link(&mut self, n: NodeId) -> LinkId {
        if let Some(l) = self.nodes[n as usize].self_link {
            return l;
        }
        let l = self.new_link(None, None);
        self.nodes[n as usize].self_link = Some(l);
        l
    }

    /// `node.isLinkUnused()`.
    pub fn node_link_unused(&self, n: NodeId) -> bool {
        self.nodes[n as usize].self_link.is_none_or(|l| self.links[l as usize].is_unused())
    }

    /// `node.descriptionBitmap` : description du lien-nœud.
    pub fn node_link_description(&self, n: NodeId) -> Option<&Arc<[u8]>> {
        self.nodes[n as usize].self_link.and_then(|l| self.links[l as usize].description.as_ref())
    }

    /// Itère les liens d'un nœud dans l'ordre Java (`firstlink`, puis `getNext`).
    pub fn links_of(&self, n: NodeId) -> LinkIter<'_> {
        LinkIter { g: self, node: n, cur: self.nodes[n as usize].firstlink }
    }

    // ---------- table des nœuds creux ----------

    pub fn hmap_get(&self, ilon: i32, ilat: i32) -> Option<NodeId> {
        self.hmap.get(&(ilon, ilat)).copied()
    }

    /// `put` : renvoie le nœud remplacé.
    pub fn hmap_put(&mut self, n: NodeId) -> Option<NodeId> {
        let k = (self.nodes[n as usize].ilon, self.nodes[n as usize].ilat);
        self.hmap.insert(k, n)
    }

    /// `remove` : les nœuds d'arrivée restent dans la table (analyse d'échappement).
    pub fn hmap_remove(&mut self, n: NodeId) {
        if Some(n) != self.end_node1 && Some(n) != self.end_node2 {
            let k = (self.nodes[n as usize].ilon, self.nodes[n as usize].ilat);
            if self.hmap.get(&k) == Some(&n) {
                self.hmap.remove(&k);
            }
        }
    }

    // ---------- tissage ----------

    /// `OsmNode.addLink(link, isReverse, tn)`.
    pub fn add_link(&mut self, this: NodeId, link: LinkId, is_reverse: bool, tn: NodeId) {
        assert!(self.nodes[this as usize].firstlink != Some(link), "UUUUPS");
        let this_first = self.nodes[this as usize].firstlink;
        let tn_first = self.nodes[tn as usize].firstlink;
        let l = &mut self.links[link as usize];
        if is_reverse {
            l.n1 = Some(tn);
            l.n2 = Some(this);
            l.next = tn_first;
            l.previous = this_first;
        } else {
            l.n1 = Some(this);
            l.n2 = Some(tn);
            l.next = this_first;
            l.previous = tn_first;
        }
        self.nodes[tn as usize].firstlink = Some(link);
        self.nodes[this as usize].firstlink = Some(link);
    }

    /// `OsmNode.addLink(linklon, linklat, description, geometry, hollowNodes, isReverse)` : lien vers un
    /// nœud hors de la case, créé creux au besoin.
    pub fn add_external_link(
        &mut self,
        this: NodeId,
        linklon: i32,
        linklat: i32,
        description: Option<Arc<[u8]>>,
        geometry: Option<(u32, u32)>,
        is_reverse: bool,
    ) {
        let (ilon, ilat) = (self.nodes[this as usize].ilon, self.nodes[this as usize].ilat);
        if linklon == ilon && linklat == ilat {
            return;
        }
        let mut tn = None;
        let mut link = None;
        let mut l = self.nodes[this as usize].firstlink;
        while let Some(li) = l {
            let lk = &self.links[li as usize];
            let t = lk.target(Some(this)).expect("cible");
            let tnode = &self.nodes[t as usize];
            if tnode.ilon == linklon && tnode.ilat == linklat {
                tn = Some(t);
                if is_reverse || (lk.description.is_none() && !lk.is_reverse(Some(this))) {
                    link = Some(li);
                    break;
                }
            }
            l = lk.next_for(Some(this));
        }
        let tn = match tn {
            Some(t) => t,
            None => match self.hmap_get(linklon, linklat) {
                Some(t) => t,
                None => {
                    let t = self.new_hollow_node(linklon, linklat);
                    self.hmap_put(t);
                    let lk = self.node_as_link(t);
                    self.add_link(this, lk, is_reverse, t);
                    link = Some(lk);
                    t
                }
            },
        };
        let link = match link {
            Some(l) => l,
            None => {
                let lk = self.new_link(None, None);
                self.add_link(this, lk, is_reverse, tn);
                lk
            }
        };
        if !is_reverse {
            let l = &mut self.links[link as usize];
            l.description = description;
            l.geometry = geometry;
        }
    }

    /// Tisse une case décodée dans le graphe (fin de `DirectWeaver`), en appelant l'apparieur de
    /// points de passage dans le même ordre que Java.
    pub fn weave(&mut self, cell: &DecodedCell, mut matcher: Option<&mut dyn LinkMatcher>) {
        let ids: Vec<NodeId> = cell
            .nodes
            .iter()
            .map(|dn| match self.hmap_get(dn.ilon, dn.ilat) {
                Some(n) => {
                    self.nodes[n as usize].visit_id = 1;
                    self.hmap_remove(n);
                    n
                }
                None => self.new_node(dn.ilon, dn.ilat),
            })
            .collect();
        for (n, dn) in cell.nodes.iter().enumerate() {
            let node = ids[n];
            {
                let nd = &mut self.nodes[node as usize];
                for tr in cell.restrictions_of(dn) {
                    nd.restrictions.insert(0, tr.clone());
                }
                nd.selev = dn.selev;
                nd.description = dn.description.clone();
            }
            let (ilon, ilat) = (dn.ilon, dn.ilat);
            for dl in cell.links_of(dn) {
                let (target_lon, target_lat) = match dl.target {
                    LinkTarget::Internal(i) => (cell.nodes[i].ilon, cell.nodes[i].ilat),
                    LinkTarget::External { ilon, ilat } => (ilon, ilat),
                };
                let use_matcher = dl.way_tags.is_some() && dl.access_type >= 2;
                if let (true, Some(m)) = (use_matcher, matcher.as_deref_mut()) {
                    let start_way = m.check_start_way(dl.way_tags.as_deref());
                    if !dl.is_reverse {
                        if m.start(ilon, ilat, target_lon, target_lat, start_way) {
                            for &(x, y) in cell.transfer_of(dl) {
                                m.transfer_node(x, y);
                            }
                            m.end();
                        }
                    } else if m.start(ilon, ilat, target_lon, target_lat, start_way) {
                        if let Some(first) = self.nodes[node as usize].firstlink {
                            let lk = &self.links[first as usize];
                            let pos = |id: Option<NodeId>| id.map(|i| (self.nodes[i as usize].ilon, self.nodes[i as usize].ilat));
                            let (p1, p2) = (pos(lk.n1), pos(lk.n2));
                            // Précédence Java conservée : (geometry != null && A) || B.
                            let matches = (lk.geometry.is_some() && p1 == Some((ilon, ilat)) && p2 == Some((target_lon, target_lat)))
                                || (p2 == Some((ilon, ilat)) && p1 == Some((target_lon, target_lat)));
                            if let (true, Some((gs, gn))) = (matches, lk.geometry) {
                                let g = &self.geom[gs as usize..(gs + gn) as usize];
                                // Java décode depuis un nœud cible neuf (selev = Short.MIN_VALUE).
                                let src = (ilon, ilat, self.nodes[node as usize].selev);
                                for t in decode_geometry(g, src, (target_lon, target_lat, i16::MIN), true) {
                                    m.transfer_node(t.ilon, t.ilat);
                                }
                            }
                        }
                        m.end();
                    }
                }
                let Some(tags) = &dl.way_tags else { continue };
                let gbytes = cell.geometry_of(dl);
                let geometry = if gbytes.is_empty() {
                    None
                } else {
                    let start = self.geom.len() as u32;
                    self.geom.extend_from_slice(gbytes);
                    Some((start, gbytes.len() as u32))
                };
                match dl.target {
                    LinkTarget::Internal(i) => {
                        let lk = if self.node_link_unused(node) {
                            self.node_as_link(node)
                        } else if self.node_link_unused(ids[i]) {
                            self.node_as_link(ids[i])
                        } else {
                            self.new_link(None, None)
                        };
                        self.links[lk as usize].description = Some(tags.clone());
                        self.links[lk as usize].geometry = geometry;
                        self.add_link(node, lk, dl.is_reverse, ids[i]);
                    }
                    LinkTarget::External { ilon: x, ilat: y } => {
                        self.add_external_link(node, x, y, Some(tags.clone()), geometry, dl.is_reverse);
                        self.nodes[node as usize].visit_id = 1;
                    }
                }
            }
        }
        self.cleanup_and_count(&ids);
    }

    // ---------- nettoyage et mémoire (OsmNodesMap) ----------

    fn cleanup_and_count(&mut self, nodes: &[NodeId]) {
        if self.cleanup_mode == 0 {
            for &n in nodes {
                if self.nodes[n as usize].firstlink.is_some() {
                    self.nodes_created += 1;
                }
            }
        } else {
            self.cleanup_peninsulas(nodes);
        }
    }

    fn cleanup_peninsulas(&mut self, nodes: &[NodeId]) {
        self.base_id = self.last_visit_id;
        self.last_visit_id += 1;
        for &n in nodes {
            let nd = &self.nodes[n as usize];
            if nd.firstlink.is_some() && nd.visit_id == 1 {
                self.min_visit_id_in_subtree(None, n, 0);
            }
        }
    }

    /// Java attrape `StackOverflowError` et abandonne ; on borne la profondeur de la même façon
    /// (la pile JVM d'un fil Android ≈ 1 Mo). Renvoie `None` si la récursion est abandonnée.
    fn min_visit_id_in_subtree(&mut self, source: Option<NodeId>, n: NodeId, depth: usize) -> Option<i32> {
        if depth > MAX_PENINSULA_DEPTH {
            return None;
        }
        {
            let nd = &mut self.nodes[n as usize];
            if nd.visit_id == 1 {
                nd.visit_id = self.base_id;
            } else {
                nd.visit_id = self.last_visit_id;
                self.last_visit_id += 1;
            }
        }
        let mut min_id = self.nodes[n as usize].visit_id;
        self.nodes_created += 1;
        let mut l = self.nodes[n as usize].firstlink;
        while let Some(li) = l {
            let next_link = self.links[li as usize].next_for(Some(n));
            let t = self.links[li as usize].target(Some(n)).expect("cible");
            l = next_link;
            if Some(t) == source || self.nodes[t as usize].is_hollow() {
                continue;
            }
            let mut min_sub = self.nodes[t as usize].visit_id;
            if min_sub == 1 {
                min_sub = self.base_id;
            } else if min_sub == 0 {
                let created_until_here = self.nodes_created;
                min_sub = self.min_visit_id_in_subtree(Some(n), t, depth + 1)?;
                if min_sub > self.nodes[n as usize].visit_id {
                    self.nodes_created = created_until_here;
                    self.unlink_link(n, li);
                    self.unlink_link(t, li);
                }
            } else if min_sub < self.base_id {
                continue;
            } else if self.cleanup_mode == 2 {
                min_sub = self.base_id;
            }
            if min_sub < min_id {
                min_id = min_sub;
            }
        }
        Some(min_id)
    }

    pub fn is_in_memory_bounds(&mut self, npaths: i32, extend: bool) -> bool {
        let mut total = self.nodes_created as i64 * 95 + npaths as i64 * 200;
        if extend {
            total += 100_000;
            let delta = total + 1_900_000 - self.currentmaxmem;
            if delta > 0 {
                self.currentmaxmem += delta;
                if self.currentmaxmem > self.maxmem {
                    self.currentmaxmem = self.maxmem;
                }
            }
        }
        total <= self.currentmaxmem
    }

    pub fn can_escape(&mut self, n0: NodeId) -> bool {
        let mut saw_low_ids = false;
        self.last_visit_id += 1;
        self.nodes2check.clear();
        self.nodes2check.push(n0);
        while let Some(n) = self.nodes2check.pop() {
            let vid = self.nodes[n as usize].visit_id;
            if vid < self.base_id {
                self.nodes[n as usize].visit_id = self.last_visit_id;
                self.nodes_created += 1;
                let mut l = self.nodes[n as usize].firstlink;
                while let Some(li) = l {
                    let lk = &self.links[li as usize];
                    self.nodes2check.push(lk.target(Some(n)).expect("cible"));
                    l = lk.next_for(Some(n));
                }
            } else if vid < self.last_visit_id {
                saw_low_ids = true;
            }
        }
        if saw_low_ids {
            return true;
        }
        self.nodes2check.push(n0);
        while let Some(n) = self.nodes2check.pop() {
            if self.nodes[n as usize].visit_id == self.last_visit_id {
                self.nodes_created -= 1;
                let mut l = self.nodes[n as usize].firstlink;
                while let Some(li) = l {
                    let lk = &self.links[li as usize];
                    self.nodes2check.push(lk.target(Some(n)).expect("cible"));
                    l = lk.next_for(Some(n));
                }
                self.vanish(n);
            }
        }
        false
    }

    pub fn clear_temp(&mut self) {
        self.nodes2check = Vec::new();
    }

    /// `collectOutreachers`. L'ordre de départ (valeurs d'une `HashMap` Java) n'influe que sur
    /// l'ordre de visite ; l'ensemble des nœuds effacés ne dépend que de la distance.
    pub fn collect_outreachers(&mut self) {
        self.nodes2check = Vec::with_capacity(self.nodes_created.max(0) as usize);
        self.nodes_created = 0;
        let starts: Vec<NodeId> = self.hmap.values().copied().collect();
        for n in starts {
            self.nodes[n as usize].visit_id = self.last_visit_id;
            self.nodes_created += 1;
            self.nodes2check.push(n);
        }
        self.last_visit_id += 1;
        self.base_id = self.last_visit_id;
        while let Some(n) = self.nodes2check.pop() {
            self.nodes[n as usize].visit_id = self.last_visit_id;
            let mut l = self.nodes[n as usize].firstlink;
            while let Some(li) = l {
                let lk = &self.links[li as usize];
                let t = lk.target(Some(n)).expect("cible");
                l = lk.next_for(Some(n));
                if self.nodes[t as usize].visit_id != self.last_visit_id {
                    self.nodes[t as usize].visit_id = self.last_visit_id;
                    self.nodes_created += 1;
                    self.nodes2check.push(t);
                }
            }
            if let Some((dlon, dlat)) = self.destination
                && self.current_max_cost < 1_000_000_000
            {
                let distance = self.nodes[n as usize].calc_distance(dlon, dlat);
                if distance > self.current_max_cost - self.current_path_cost + 100 {
                    self.vanish(n);
                }
            }
            if self.nodes[n as usize].firstlink.is_none() {
                self.nodes_created -= 1;
            }
        }
    }

    /// `OsmNode.vanish` : détache le nœud de ses voisins chargés.
    pub fn vanish(&mut self, n: NodeId) {
        if self.nodes[n as usize].is_hollow() {
            return;
        }
        let mut l = self.nodes[n as usize].firstlink;
        while let Some(li) = l {
            let lk = &self.links[li as usize];
            let target = lk.target(Some(n)).expect("cible");
            let next_link = lk.next_for(Some(n));
            if !self.nodes[target as usize].is_hollow() {
                self.unlink_link(n, li);
                if !self.links[li as usize].is_unused() {
                    self.unlink_link(target, li);
                }
            }
            l = next_link;
        }
    }

    /// `OsmLink.clear(source)` : renvoie le lien suivant dans la liste de `source`.
    fn clear_link(&mut self, link: LinkId, source: NodeId) -> Option<LinkId> {
        let l = &mut self.links[link as usize];
        let n;
        if l.n2.is_some() && l.n2 != Some(source) {
            n = l.next;
            l.next = None;
            l.n2 = None;
            l.first_holder = None;
        } else if l.n1.is_some() && l.n1 != Some(source) {
            n = l.previous;
            l.previous = None;
            l.n1 = None;
            l.reverse_holder = None;
        } else {
            panic!("internal error: setNext: unknown source");
        }
        if l.n1.is_none() && l.n2.is_none() {
            l.description = None;
            l.geometry = None;
        }
        n
    }

    /// `OsmNode.unlinkLink`.
    pub fn unlink_link(&mut self, this: NodeId, link: LinkId) {
        let n = self.clear_link(link, this);
        if self.nodes[this as usize].firstlink == Some(link) {
            self.nodes[this as usize].firstlink = n;
            return;
        }
        let mut l = self.nodes[this as usize].firstlink;
        while let Some(li) = l {
            let lk = &mut self.links[li as usize];
            if lk.n1 != Some(this) && lk.n1.is_some() {
                let nl = lk.previous;
                if nl == Some(link) {
                    lk.previous = n;
                    return;
                }
                l = nl;
            } else if lk.n2 != Some(this) && lk.n2.is_some() {
                let nl = lk.next;
                if nl == Some(link) {
                    lk.next = n;
                    return;
                }
                l = nl;
            } else {
                panic!("unlinkLink: unknown source");
            }
        }
    }
}

/// Profondeur au-delà de laquelle la récursion de `cleanupPeninsulas` est abandonnée, comme
/// l'aurait fait un `StackOverflowError` Java. Valeur à recaler sur le moteur Java si une
/// différence apparaît sur les bandes (très longues impasses seulement).
pub const MAX_PENINSULA_DEPTH: usize = 10_000;

pub struct LinkIter<'a> {
    g: &'a Graph,
    node: NodeId,
    cur: Option<LinkId>,
}

impl Iterator for LinkIter<'_> {
    type Item = LinkId;
    fn next(&mut self) -> Option<LinkId> {
        let l = self.cur?;
        self.cur = self.g.links[l as usize].next_for(Some(self.node));
        Some(l)
    }
}

/// Apparieur de points de passage appelé pendant le tissage (`WaypointMatcher`).
pub trait LinkMatcher {
    fn start(&mut self, ilon_start: i32, ilat_start: i32, ilon_target: i32, ilat_target: i32, use_as_start_way: bool) -> bool;
    fn transfer_node(&mut self, ilon: i32, ilat: i32);
    fn end(&mut self);
    fn check_start_way(&mut self, way_tags: Option<&[u8]>) -> bool;
}
