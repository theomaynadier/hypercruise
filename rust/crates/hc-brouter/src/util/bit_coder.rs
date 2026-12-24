//! Codage au bit près des micro-caches RD5 (`BitCoderContext.java`).
//!
//! Le tampon `b` et le compteur `bits` sont des `i32` comme en Java ; tous les décalages passent
//! par `wrapping_sh*` pour reproduire le masquage Java des distances de décalage.

use super::ushr;
use std::sync::OnceLock;

struct Tables {
    vl_values: [i32; 4096],
    vl_length: [i32; 4096],
    vc_values: [i32; 4096],
    vc_length: [i32; 4096],
    reverse_byte: [i32; 256],
}

/// Tables de lecture calculées à la compilation (mêmes valeurs que le bloc statique Java).
const fn read_tables() -> ([i32; 4096], [i32; 4096], [i32; 256]) {
    let mut vl_values = [0i32; 4096];
    let mut vl_length = [0i32; 4096];
    let mut i = 0;
    while i < 4096 {
        // decodeVarBits2 sur un tampon de 14 bits valant 0x1000 + i, lus bit de poids faible d'abord.
        let mut b = 0x1000 + i as i32;
        let mut used = 0;
        let mut range = 0i32;
        loop {
            let bit = b & 1;
            b >>= 1;
            used += 1;
            if bit != 0 {
                break;
            }
            range = 2 * range + 1;
        }
        let mut value = 0i32;
        let mut im = 1i32;
        while (value | im) <= range {
            if b & 1 != 0 {
                value |= im;
            }
            b >>= 1;
            used += 1;
            im <<= 1;
        }
        vl_values[i] = range + value;
        vl_length[i] = used;
        i += 1;
    }
    let mut reverse = [0i32; 256];
    let mut x = 0;
    while x < 256 {
        let mut r = 0;
        let mut k = 0;
        while k < 8 {
            if x & (1 << k) != 0 {
                r |= 1 << (7 - k);
            }
            k += 1;
        }
        reverse[x] = r;
        x += 1;
    }
    (vl_values, vl_length, reverse)
}

static READ: ([i32; 4096], [i32; 4096], [i32; 256]) = read_tables();

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut t =
            Tables { vl_values: [0; 4096], vl_length: [0; 4096], vc_values: [0; 4096], vc_length: [0; 4096], reverse_byte: [0; 256] };
        let mut buf = [0u8; 4];
        for i in 0..4096 {
            let mut bc = BitCoderContext::new(&mut buf);
            bc.bits = 14;
            bc.b = 0x1000 + i as i32;
            let b0 = bc.reading_bit_position();
            t.vl_values[i] = bc.decode_var_bits2();
            t.vl_length[i] = bc.reading_bit_position() - b0;
        }
        for i in 0..4096 {
            let mut buf = [0u8; 4];
            let mut bc = BitCoderContext::new(&mut buf);
            let b0 = bc.writing_bit_position();
            bc.encode_var_bits2(i as i32);
            t.vc_values[i] = bc.b;
            t.vc_length[i] = bc.writing_bit_position() - b0;
        }
        for (b, out) in t.reverse_byte.iter_mut().enumerate() {
            let mut r = 0;
            for i in 0..8 {
                if b & (1 << i) != 0 {
                    r |= 1 << (7 - i);
                }
            }
            *out = r;
        }
        t
    })
}

/// Contexte de lecture/écriture de bits. En lecture, `ab` n'est jamais modifié.
pub struct BitCoderContext<'a> {
    ab: &'a mut [u8],
    idx_max: i32,
    idx: i32,
    bits: i32,
    b: i32,
}

/// Lecteur seul, sur un tableau emprunté sans mutation.
pub struct BitReader<'a> {
    ab: &'a [u8],
    idx_max: i32,
    idx: i32,
    bits: i32,
    b: i32,
}

macro_rules! decoding {
    () => {
        #[inline]
        fn byte_at(&self, i: i32) -> i32 {
            // Hors tableau (données tronquées) : zéros, jamais de panique ; l'appelant contrôle la fin.
            self.ab.get(i as usize).map_or(0, |&b| b as i32)
        }

        pub fn decode_var_bits2(&mut self) -> i32 {
            let mut range = 0;
            while !self.decode_bit() {
                range = 2 * range + 1;
            }
            range + self.decode_bounded(range)
        }

        pub fn decode_var_bits(&mut self) -> i32 {
            let (vl_values, vl_length, _) = &READ;
            self.fill_buffer();
            let b12 = (self.b & 0xfff) as usize;
            let len = vl_length[b12];
            if len <= 12 {
                self.b = ushr(self.b, len as u32);
                self.bits -= len;
                return vl_values[b12];
            }
            if len <= 23 {
                let len2 = len >> 1;
                self.b = ushr(self.b, (len2 + 1) as u32);
                let mut mask = ushr(-1, (32 - len2) as u32);
                mask = mask.wrapping_add(self.b & mask);
                self.b = ushr(self.b, len2 as u32);
                self.bits -= len;
                return mask;
            }
            if self.b & 0xff_ffff != 0 {
                self.b = ushr(self.b, 12);
                let len3 = 1 + (vl_length[(self.b & 0xfff) as usize] >> 1);
                self.b = ushr(self.b, len3 as u32);
                let len2 = 11 + len3;
                self.bits -= len2 + 1;
                self.fill_buffer();
                let mut mask = ushr(-1, (32 - len2) as u32);
                mask = mask.wrapping_add(self.b & mask);
                self.b = ushr(self.b, len2 as u32);
                self.bits -= len2;
                return mask;
            }
            self.decode_var_bits2()
        }

        pub fn decode_bit(&mut self) -> bool {
            if self.bits == 0 {
                self.bits = 8;
                self.idx += 1;
                self.b = self.byte_at(self.idx);
            }
            let v = self.b & 1 != 0;
            self.b = ushr(self.b, 1);
            self.bits -= 1;
            v
        }

        pub fn decode_bounded(&mut self, max: i32) -> i32 {
            let mut value = 0;
            let mut im = 1i32;
            while (value | im) <= max {
                if self.bits == 0 {
                    self.bits = 8;
                    self.idx += 1;
                    self.b = self.byte_at(self.idx);
                }
                if self.b & 1 != 0 {
                    value |= im;
                }
                self.b = ushr(self.b, 1);
                self.bits -= 1;
                im = im.wrapping_shl(1);
            }
            value
        }

        pub fn decode_bits(&mut self, count: i32) -> i32 {
            self.fill_buffer();
            let mask = ushr(-1, (32 - count) as u32);
            let value = self.b & mask;
            self.b = ushr(self.b, count as u32);
            self.bits -= count;
            value
        }

        pub fn decode_bits_reverse(&mut self, mut count: i32) -> i32 {
            let rb = &READ.2;
            self.fill_buffer();
            let mut value = 0i32;
            while count > 8 {
                value = value.wrapping_shl(8) | rb[(self.b & 0xff) as usize];
                self.b >>= 8;
                count -= 8;
                self.bits -= 8;
                self.fill_buffer();
            }
            value = value.wrapping_shl(count as u32) | rb[(self.b & 0xff) as usize].wrapping_shr((8 - count) as u32);
            self.bits -= count;
            self.b = self.b.wrapping_shr(count as u32);
            value
        }

        fn fill_buffer(&mut self) {
            while self.bits < 24 {
                let i = self.idx;
                self.idx += 1;
                if i < self.idx_max {
                    self.b |= self.byte_at(self.idx).wrapping_shl(self.bits as u32);
                }
                self.bits += 8;
            }
        }

        pub fn reading_bit_position(&self) -> i32 {
            (self.idx << 3) + 8 - self.bits
        }

        pub fn set_reading_bit_position(&mut self, pos: i32) {
            self.idx = ushr(pos, 3);
            self.bits = (self.idx << 3) + 8 - pos;
            self.b = self.byte_at(self.idx);
            self.b = ushr(self.b, (8 - self.bits) as u32);
        }
    };
}

impl<'a> BitReader<'a> {
    /// Nombre de bits disponibles ; sert à borner les tailles lues dans des données douteuses.
    pub fn bit_len(&self) -> i64 {
        self.ab.len() as i64 * 8
    }

    pub fn new(ab: &'a [u8]) -> Self {
        Self { ab, idx_max: ab.len() as i32 - 1, idx: -1, bits: 0, b: 0 }
    }

    pub fn reset(&mut self) {
        self.idx = -1;
        self.bits = 0;
        self.b = 0;
    }

    decoding!();
}

impl<'a> BitCoderContext<'a> {
    pub fn new(ab: &'a mut [u8]) -> Self {
        let idx_max = ab.len() as i32 - 1;
        Self { ab, idx_max, idx: -1, bits: 0, b: 0 }
    }

    decoding!();

    pub fn encode_var_bits2(&mut self, mut value: i32) {
        let mut range = 0;
        while value > range {
            self.encode_bit(false);
            value -= range + 1;
            range = 2 * range + 1;
        }
        self.encode_bit(true);
        self.encode_bounded(range, value);
    }

    pub fn encode_var_bits(&mut self, value: i32) {
        if value & 0xfff == value {
            let t = tables();
            self.flush_buffer();
            self.b |= t.vc_values[value as usize].wrapping_shl(self.bits as u32);
            self.bits += t.vc_length[value as usize];
        } else {
            self.encode_var_bits2(value);
        }
    }

    pub fn encode_bit(&mut self, value: bool) {
        if self.bits > 31 {
            self.idx += 1;
            self.ab[self.idx as usize] = (self.b & 0xff) as u8;
            self.b = ushr(self.b, 8);
            self.bits -= 8;
        }
        if value {
            self.b |= 1i32.wrapping_shl(self.bits as u32);
        }
        self.bits += 1;
    }

    pub fn encode_bounded(&mut self, mut max: i32, value: i32) {
        let mut im = 1i32;
        while im <= max {
            if value & im != 0 {
                self.encode_bit(true);
                max -= im;
            } else {
                self.encode_bit(false);
            }
            im = im.wrapping_shl(1);
        }
    }

    fn flush_buffer(&mut self) {
        while self.bits > 7 {
            self.idx += 1;
            self.ab[self.idx as usize] = (self.b & 0xff) as u8;
            self.b = ushr(self.b, 8);
            self.bits -= 8;
        }
    }

    pub fn close_and_get_encoded_length(&mut self) -> usize {
        self.flush_buffer();
        if self.bits > 0 {
            self.idx += 1;
            self.ab[self.idx as usize] = (self.b & 0xff) as u8;
        }
        (self.idx + 1) as usize
    }

    pub fn writing_bit_position(&self) -> i32 {
        (self.idx << 3) + 8 + self.bits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Même test que `BitCoderContext.main` en Java.
    #[test]
    fn aller_retour_var_bits() {
        let mut ab = vec![0u8; 581_969];
        let mut ctx = BitCoderContext::new(&mut ab);
        for i in 0..31 {
            ctx.encode_var_bits((1 << i) + 3);
        }
        for i in (0..100_000).step_by(13) {
            ctx.encode_var_bits(i);
        }
        ctx.close_and_get_encoded_length();
        let mut r = BitReader::new(&ab);
        for i in 0..31 {
            assert_eq!(r.decode_var_bits(), (1 << i) + 3);
        }
        for i in (0..100_000).step_by(13) {
            assert_eq!(r.decode_var_bits(), i);
        }
    }

    #[test]
    fn tables_compilees_identiques() {
        let t = tables();
        assert_eq!(READ.0, t.vl_values);
        assert_eq!(READ.1, t.vl_length);
        assert_eq!(READ.2, t.reverse_byte);
    }

    #[test]
    fn bornes_et_bits_inverses() {
        let mut ab = vec![0u8; 64];
        let mut ctx = BitCoderContext::new(&mut ab);
        for v in 0..=10 {
            ctx.encode_bounded(10, v);
        }
        ctx.close_and_get_encoded_length();
        let mut r = BitReader::new(&ab);
        for v in 0..=10 {
            assert_eq!(r.decode_bounded(10), v);
        }
    }
}
