//! Utilitaires bas niveau de BRouter (`btools/util`).
//!
//! Règle de portage : l'arithmétique entière reproduit Java à l'identique (`i32`/`i64` avec
//! débordement, décalages masqués sur 5/6 bits, `>>>` = décalage sur non signé).

pub mod angle;
pub mod bit_coder;
pub mod byte_reader;
pub mod cheap_ruler;
pub mod crc32;
pub mod sorted_heap;

/// `x >>> n` de Java pour un `int`.
#[inline]
pub fn ushr(x: i32, n: u32) -> i32 {
    (x as u32).wrapping_shr(n) as i32
}

/// `x >>> n` de Java pour un `long`.
#[inline]
pub fn ushr64(x: i64, n: u32) -> i64 {
    (x as u64).wrapping_shr(n) as i64
}
