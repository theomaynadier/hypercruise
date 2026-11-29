//! Lecture rapide dans un tableau d'octets (`ByteDataReader.java`).

#[derive(Clone, Debug, Default)]
pub struct ByteDataReader<'a> {
    pub ab: &'a [u8],
    pub pos: usize,
}

impl<'a> ByteDataReader<'a> {
    pub fn new(ab: &'a [u8]) -> Self {
        Self { ab, pos: 0 }
    }

    pub fn at(ab: &'a [u8], pos: usize) -> Self {
        Self { ab, pos }
    }

    #[inline]
    fn next(&mut self) -> u8 {
        let b = self.ab[self.pos];
        self.pos += 1;
        b
    }

    pub fn read_int(&mut self) -> i32 {
        let mut v = 0u32;
        for _ in 0..4 {
            v = (v << 8) | self.next() as u32;
        }
        v as i32
    }

    pub fn read_long(&mut self) -> i64 {
        let mut v = 0u64;
        for _ in 0..8 {
            v = (v << 8) | self.next() as u64;
        }
        v as i64
    }

    pub fn read_boolean(&mut self) -> bool {
        self.next() != 0
    }

    pub fn read_byte(&mut self) -> i8 {
        self.next() as i8
    }

    pub fn read_short(&mut self) -> i16 {
        let hi = self.next() as u16;
        let lo = self.next() as u16;
        ((hi << 8) | lo) as i16
    }

    /// Lit une taille et renvoie la position qui suit la section de cette taille.
    pub fn get_end_pointer(&mut self) -> usize {
        let size = self.read_var_length_unsigned() as usize;
        self.pos + size
    }

    /// `null` en Java quand la section est vide.
    pub fn read_data_until(&mut self, end: usize) -> Option<Vec<u8>> {
        if end == self.pos {
            return None;
        }
        let v = self.ab[self.pos..end].to_vec();
        self.pos = end;
        Some(v)
    }

    pub fn read_var_bytes(&mut self) -> Option<Vec<u8>> {
        let len = self.read_var_length_unsigned() as usize;
        if len == 0 {
            return None;
        }
        let v = self.ab[self.pos..self.pos + len].to_vec();
        self.pos += len;
        Some(v)
    }

    pub fn read_var_length_signed(&mut self) -> i32 {
        let v = self.read_var_length_unsigned();
        if v & 1 == 0 { v >> 1 } else { -(v >> 1) }
    }

    pub fn read_var_length_unsigned(&mut self) -> i32 {
        let mut b = self.next() as i8;
        let mut v = (b as i32) & 0x7f;
        if b >= 0 {
            return v;
        }
        b = self.next() as i8;
        v |= ((b as i32) & 0x7f) << 7;
        if b >= 0 {
            return v;
        }
        b = self.next() as i8;
        v |= ((b as i32) & 0x7f) << 14;
        if b >= 0 {
            return v;
        }
        b = self.next() as i8;
        v |= ((b as i32) & 0x7f) << 21;
        if b >= 0 {
            return v;
        }
        b = self.next() as i8;
        v |= ((b as i32) & 0xf) << 28;
        v
    }

    pub fn read_fully(&mut self, out: &mut [u8]) {
        out.copy_from_slice(&self.ab[self.pos..self.pos + out.len()]);
        self.pos += out.len();
    }

    pub fn has_more_data(&self) -> bool {
        self.pos < self.ab.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entiers_gros_boutiens_et_varint() {
        let data = [0x80, 0, 0, 1, 0xff, 0xfe, 0xac, 0x02, 0x03];
        let mut r = ByteDataReader::new(&data);
        assert_eq!(r.read_int(), i32::MIN + 1);
        assert_eq!(r.read_short(), -2);
        assert_eq!(r.read_var_length_unsigned(), 300);
        assert_eq!(r.read_var_length_signed(), -1);
        assert!(!r.has_more_data());
    }
}
