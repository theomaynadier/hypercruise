//! Dictionnaires de tags d'un micro-cache : arbre de Huffman dont les feuilles sont des jeux
//! de tags (`TagValueCoder.java`).

use crate::util::bit_coder::{BitCoderContext, BitReader};
use std::sync::Arc;

/// Jeu de tags décodé (`TagValueWrapper.java`) ; `data` est le codage BRouter des paires
/// (index de tag, valeur), partagé par `Arc` après unification.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagValueWrapper {
    pub data: Arc<[u8]>,
    pub access_type: i32,
}

/// Filtre/unificateur des tags de voies : le contexte d'expressions du profil (`TagValueValidator`).
pub trait TagValueValidator {
    fn access_type(&mut self, tag_value_set: &[u8]) -> i32;
    fn unify(&mut self, tag_value_set: &[u8]) -> Arc<[u8]>;
    fn is_lookup_idx_used(&self, idx: i32) -> bool;
    fn check_start_way(&mut self, ab: &[u8]) -> bool;
}

#[derive(Clone, Debug)]
enum Node {
    Branch(u32, u32),
    Leaf(Option<TagValueWrapper>),
}

#[derive(Clone, Debug)]
pub struct TagValueCoder {
    nodes: Vec<Node>,
    root: u32,
}

impl TagValueCoder {
    pub fn new<'v>(bc: &mut BitReader, validator: Option<&mut (dyn TagValueValidator + 'v)>) -> Self {
        let mut c = Self { nodes: Vec::new(), root: 0 };
        let mut v = validator;
        let mut tagbuf = [0u8; 256];
        c.root = c.decode_tree(bc, &mut v, &mut tagbuf);
        c
    }

    fn decode_tree<'v>(
        &mut self,
        bc: &mut BitReader,
        validator: &mut Option<&mut (dyn TagValueValidator + 'v)>,
        buffer: &mut [u8; 256],
    ) -> u32 {
        if bc.decode_bit() {
            let a = self.decode_tree(bc, validator, buffer);
            let b = self.decode_tree(bc, validator, buffer);
            self.nodes.push(Node::Branch(a, b));
            return self.nodes.len() as u32 - 1;
        }
        let leaf = Self::decode_leaf(bc, validator, buffer);
        self.nodes.push(Node::Leaf(leaf));
        self.nodes.len() as u32 - 1
    }

    fn decode_leaf<'v>(
        bc: &mut BitReader,
        validator: &mut Option<&mut (dyn TagValueValidator + 'v)>,
        buffer: &mut [u8; 256],
    ) -> Option<TagValueWrapper> {
        buffer.fill(0);
        let mut ctx = BitCoderContext::new(buffer);
        let mut inum = 0;
        let mut last_encoded = 0;
        let mut hasdata = false;
        loop {
            let delta = bc.decode_var_bits();
            if !hasdata && delta == 0 {
                return None;
            }
            if delta == 0 {
                ctx.encode_var_bits(0);
                break;
            }
            inum += delta;
            let data = bc.decode_var_bits();
            if validator.as_ref().is_none_or(|v| v.is_lookup_idx_used(inum)) {
                hasdata = true;
                ctx.encode_var_bits(inum - last_encoded);
                ctx.encode_var_bits(data);
                last_encoded = inum;
            }
        }
        let len = ctx.close_and_get_encoded_length();
        let bytes = &buffer[..len];
        let (data, access_type) = match validator {
            None => (Arc::from(bytes), 2),
            Some(v) => {
                let res = v.unify(bytes);
                let at = v.access_type(&res);
                (res, at)
            }
        };
        (access_type > 0).then_some(TagValueWrapper { data, access_type })
    }

    pub fn decode_tag_value_set(&self, bc: &mut BitReader) -> Option<&TagValueWrapper> {
        let mut n = self.root;
        loop {
            match &self.nodes[n as usize] {
                Node::Branch(a, b) => n = if bc.decode_bit() { *b } else { *a },
                Node::Leaf(w) => return w.as_ref(),
            }
        }
    }
}
