//! File de priorité à cases triées de BRouter (`SortedHeap.java`), portée telle quelle : l'ordre de
//! sortie des clés égales dépend de sa structure, et donc l'ordre d'exploration de l'A*.

#[derive(Clone, Debug)]
struct Bin<V> {
    next: Option<usize>,
    next_non_empty: Option<usize>,
    binsize: usize,
    al: Vec<i32>,
    vla: Vec<Option<V>>,
    lv: i32,
    lp: usize,
}

impl<V: Copy> Bin<V> {
    fn new(binsize: usize) -> Self {
        Self { next: None, next_non_empty: None, binsize, al: vec![0; binsize], vla: vec![None; binsize], lv: 0, lp: binsize }
    }
}

#[derive(Clone, Debug)]
pub struct SortedHeap<V> {
    size: usize,
    peaksize: usize,
    bins: Vec<Bin<V>>,
    first_non_empty: Option<usize>,
}

const FIRST: usize = 0;
const SECOND: usize = 1;

impl<V: Copy> Default for SortedHeap<V> {
    fn default() -> Self {
        Self::new()
    }
}

impl<V: Copy> SortedHeap<V> {
    pub fn new() -> Self {
        Self { size: 0, peaksize: 0, bins: vec![Bin::new(4), Bin::new(4)], first_non_empty: None }
    }

    pub fn clear(&mut self) {
        self.size = 0;
        self.bins = vec![Bin::new(4), Bin::new(4)];
        self.first_non_empty = None;
    }

    /// Visite les valeurs présentes (ordre quelconque).
    pub fn for_each(&self, mut f: impl FnMut(V)) {
        for b in &self.bins {
            for j in b.lp..b.binsize {
                if let Some(v) = b.vla[j] {
                    f(v);
                }
            }
        }
    }

    /// Remplace chaque valeur présente (les clés et l'ordre de sortie ne changent pas).
    pub fn map_values(&mut self, mut f: impl FnMut(V) -> V) {
        for b in &mut self.bins {
            for j in b.lp..b.binsize {
                if let Some(v) = b.vla[j] {
                    b.vla[j] = Some(f(v));
                }
            }
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn peak_size(&self) -> usize {
        self.peaksize
    }

    fn min_bin(&self, start: usize) -> usize {
        let mut min = start;
        let mut bin = start;
        for _ in 0..32 {
            match self.bins[bin].next_non_empty {
                None => return min,
                Some(b) => {
                    bin = b;
                    if self.bins[bin].lv < self.bins[min].lv {
                        min = bin;
                    }
                }
            }
        }
        min
    }

    fn unlink(&mut self, b: usize) {
        let mut ne = self.first_non_empty.expect("case non vide");
        if ne == b {
            self.first_non_empty = self.bins[b].next_non_empty;
            return;
        }
        loop {
            let next = self.bins[ne].next_non_empty.expect("case dans la liste");
            if next == b {
                self.bins[ne].next_non_empty = self.bins[b].next_non_empty;
                return;
            }
            ne = next;
        }
    }

    fn drop_lowest(&mut self, b: usize) -> V {
        let lp_old = self.bins[b].lp;
        self.bins[b].lp += 1;
        if self.bins[b].lp == self.bins[b].binsize {
            self.unlink(b);
        } else {
            let bin = &mut self.bins[b];
            bin.lv = bin.al[bin.lp];
        }
        self.bins[b].vla[lp_old].take().expect("valeur présente")
    }

    pub fn pop_lowest(&mut self) -> Option<V> {
        let f = self.first_non_empty?;
        self.size -= 1;
        let min = self.min_bin(f);
        Some(self.drop_lowest(min))
    }

    fn add4(&mut self, b: usize, key: i32, value: V) {
        let bin = &mut self.bins[b];
        let mut p = bin.lp;
        bin.lp -= 1;
        if p == 4 || key < bin.al[p] {
            bin.al[p - 1] = key;
            bin.lv = key;
            bin.vla[p - 1] = Some(value);
            return;
        }
        bin.al[p - 1] = bin.al[p];
        bin.lv = bin.al[p];
        bin.vla[p - 1] = bin.vla[p];
        p += 1;
        if p == 4 || key < bin.al[p] {
            bin.al[p - 1] = key;
            bin.vla[p - 1] = Some(value);
            return;
        }
        bin.al[p - 1] = bin.al[p];
        bin.vla[p - 1] = bin.vla[p];
        p += 1;
        if p == 4 || key < bin.al[p] {
            bin.al[p - 1] = key;
            bin.vla[p - 1] = Some(value);
            return;
        }
        bin.al[p - 1] = bin.al[p];
        bin.vla[p - 1] = bin.vla[p];
        bin.al[p] = key;
        bin.vla[p] = Some(value);
    }

    pub fn add(&mut self, key: i32, value: V) {
        self.size += 1;
        if self.bins[FIRST].lp == 0 && self.bins[SECOND].lp == 0 {
            self.sort_up();
        }
        if self.bins[FIRST].lp > 0 {
            self.add4(FIRST, key, value);
            if self.first_non_empty != Some(FIRST) {
                self.bins[FIRST].next_non_empty = self.first_non_empty;
                self.first_non_empty = Some(FIRST);
            }
        } else {
            self.add4(SECOND, key, value);
            if self.bins[FIRST].next_non_empty != Some(SECOND) {
                self.bins[SECOND].next_non_empty = self.bins[FIRST].next_non_empty;
                self.bins[FIRST].next_non_empty = Some(SECOND);
            }
        }
    }

    fn next_bin(&mut self, b: usize) -> usize {
        if let Some(n) = self.bins[b].next {
            return n;
        }
        let size = self.bins[b].binsize << 1;
        self.bins.push(Bin::new(size));
        let n = self.bins.len() - 1;
        self.bins[b].next = Some(n);
        n
    }

    fn sort_up(&mut self) {
        if self.size > self.peaksize {
            self.peaksize = self.size;
        }
        let mut cnt = 8;
        let mut tbin = SECOND;
        let mut last_non_empty = SECOND;
        loop {
            tbin = self.next_bin(tbin);
            let b = &self.bins[tbin];
            let nentries = b.binsize - b.lp;
            if nentries > 0 {
                cnt += nentries;
                last_non_empty = tbin;
            }
            if cnt <= self.bins[tbin].binsize {
                break;
            }
        }
        let binsize = self.bins[tbin].binsize;
        let mut tp = binsize - cnt;
        let other_non_empty = self.bins[last_non_empty].next_non_empty;
        self.bins[last_non_empty].next_non_empty = None;
        let mut al = std::mem::take(&mut self.bins[tbin].al);
        let mut vla = std::mem::take(&mut self.bins[tbin].vla);
        // Les valeurs encore présentes dans la case cible sont reprises par la fusion ci-dessous :
        // on travaille sur des copies pour la lecture (getMinBin/dropLowest) et l'écriture.
        self.bins[tbin].al.clone_from(&al);
        self.bins[tbin].vla.clone_from(&vla);
        while let Some(f) = self.first_non_empty {
            let min = self.min_bin(f);
            al[tp] = self.bins[min].lv;
            vla[tp] = Some(self.drop_lowest(min));
            tp += 1;
        }
        tp = binsize - cnt;
        let bin = &mut self.bins[tbin];
        bin.al = al;
        bin.vla = vla;
        bin.lp = tp;
        bin.lv = bin.al[tp];
        bin.next_non_empty = other_non_empty;
        self.first_non_empty = Some(tbin);
    }
}

#[cfg(test)]
mod tests {
    use super::SortedHeap;

    /// Même suite que `rust/oracle/java/HeapOracle.java` : clés très souvent égales, sorties
    /// intercalées. Le condensé de l'ordre de sortie doit être celui du Java.
    #[test]
    fn ordre_de_sortie_identique_au_java() {
        let mut h = SortedHeap::new();
        let mut x: i32 = 12345;
        let mut hash: i64 = 17;
        let mut last_key = i32::MIN;
        let mut keys = Vec::new();
        for i in 0..200_000 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let k = ((x as u32) >> 8) as i32 % 300;
            keys.push(k);
            h.add(k, i);
            if i % 3 == 0 {
                hash = hash.wrapping_mul(31).wrapping_add(h.pop_lowest().unwrap() as i64);
            }
        }
        while let Some(v) = h.pop_lowest() {
            assert!(keys[v as usize] >= last_key, "sortie non triée");
            last_key = keys[v as usize];
            hash = hash.wrapping_mul(31).wrapping_add(v as i64);
        }
        assert_eq!(hash, 7_698_192_881_981_869_479);
    }
}
