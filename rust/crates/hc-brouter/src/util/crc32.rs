//! Somme de contrôle des fichiers RD5 (`Crc32.java`) : CRC-32 IEEE réfléchi, valeur initiale
//! 0xFFFFFFFF, **sans** inversion finale.

const fn table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

static TABLE: [u32; 256] = table();

pub fn crc(ab: &[u8]) -> i32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in ab {
        crc = (crc >> 8) ^ TABLE[((crc ^ b as u32) & 0xff) as usize];
    }
    crc as i32
}

#[cfg(test)]
mod tests {
    #[test]
    fn premieres_valeurs_de_la_table_java() {
        assert_eq!(super::TABLE[1], 0x7707_3096);
        assert_eq!(super::TABLE[255], 0x2d02_ef8d);
        // CRC-32 standard de "123456789" = 0xCBF43926, ici sans l'inversion finale.
        assert_eq!(super::crc(b"123456789") as u32, !0xCBF4_3926u32);
    }
}
