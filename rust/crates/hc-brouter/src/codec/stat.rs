//! Lecture des nombres « bruités » et prédits (`StatCoderContext.java`, `NoisyDiffCoder.java`).

use crate::util::bit_coder::BitReader;
use std::sync::OnceLock;

fn noisy_bits() -> &'static [i32; 1024] {
    static T: OnceLock<[i32; 1024]> = OnceLock::new();
    T.get_or_init(|| {
        let mut t = [0; 1024];
        for (i, v) in t.iter_mut().enumerate() {
            let mut p = i as i32;
            while p > 2 {
                *v += 1;
                p >>= 1;
            }
        }
        t
    })
}

impl BitReader<'_> {
    pub fn decode_noisy_number(&mut self, noisybits: i32) -> i32 {
        let value = self.decode_bits(noisybits);
        value | self.decode_var_bits().wrapping_shl(noisybits as u32)
    }

    pub fn decode_noisy_diff(&mut self, noisybits: i32) -> i32 {
        let mut value = 0;
        if noisybits > 0 {
            value = self.decode_bits(noisybits) - (1 << (noisybits - 1));
        }
        let mut val2 = self.decode_var_bits().wrapping_shl(noisybits as u32);
        if val2 != 0 && self.decode_bit() {
            val2 = -val2;
        }
        value.wrapping_add(val2)
    }

    pub fn decode_predicted_value(&mut self, predictor: i32) -> i32 {
        let mut p = predictor.wrapping_abs();
        let mut noisybits = 0;
        while p > 1023 {
            noisybits += 1;
            p >>= 1;
        }
        predictor.wrapping_add(self.decode_noisy_diff(noisybits + noisy_bits()[p as usize]))
    }

    pub fn decode_sorted_array(&mut self, values: &mut [i32], mut offset: usize, mut subsize: i32, nextbitpos: i32, mut value: i32) {
        if subsize == 1 {
            if nextbitpos >= 0 {
                value |= self.decode_bits_reverse(nextbitpos + 1);
            }
            values[offset] = value;
            return;
        }
        if nextbitpos < 0 {
            while subsize > 0 {
                values[offset] = value;
                offset += 1;
                subsize -= 1;
            }
            return;
        }
        let size1 = self.decode_bounded(subsize);
        let size2 = subsize - size1;
        if size1 > 0 {
            self.decode_sorted_array(values, offset, size1, nextbitpos - 1, value);
        }
        if size2 > 0 {
            self.decode_sorted_array(values, offset + size1 as usize, size2, nextbitpos - 1, value | (1 << nextbitpos));
        }
    }
}

/// Différences signées dont le nombre de bits bruités est lu en tête.
#[derive(Clone, Copy, Debug)]
pub struct NoisyDiffCoder {
    noisybits: i32,
}

impl NoisyDiffCoder {
    pub fn new(bc: &mut BitReader) -> Self {
        Self { noisybits: bc.decode_var_bits() }
    }

    pub fn decode_signed_value(&self, bc: &mut BitReader) -> i32 {
        bc.decode_noisy_diff(self.noisybits)
    }
}
