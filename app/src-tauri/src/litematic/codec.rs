//! Packed block-state index arrays, as written by Litematica's `LitematicaBitArray`.
//!
//! Entries are packed tightly: entry `i` starts at bit `i * bits` and may span two longs
//! (unlike vanilla chunk storage since 1.16, which pads each long).

/// Bits per entry for a palette of `palette_len` states (Litematica uses at least 2).
pub fn bits_for(palette_len: usize) -> u32 {
    let max_index = palette_len.saturating_sub(1) as u64;
    (u64::BITS - max_index.leading_zeros()).max(2)
}

/// Unpack `count` entries of `bits` bits each. Missing longs read as zero.
pub fn decode(longs: &[i64], bits: u32, count: usize) -> Vec<u32> {
    let mut out = Vec::with_capacity(count);
    for_each(longs, bits, count, |v| out.push(v));
    out
}

/// Visit each entry without materialising the whole array (large regions hold
/// tens of millions of entries).
pub fn for_each(longs: &[i64], bits: u32, count: usize, mut f: impl FnMut(u32)) {
    let mask = (1u64 << bits) - 1;
    let word = |i: usize| longs.get(i).copied().unwrap_or(0) as u64;
    for i in 0..count {
        let bit = i * bits as usize;
        let (start, offset) = (bit / 64, (bit % 64) as u32);
        let end = (bit + bits as usize - 1) / 64;
        let mut v = word(start) >> offset;
        if end != start {
            v |= word(end) << (64 - offset);
        }
        f((v & mask) as u32);
    }
}

/// Pack entries into longs; inverse of [`decode`]. Values must fit in `bits` bits.
pub fn encode(values: &[u32], bits: u32) -> Vec<i64> {
    let mask = (1u64 << bits) - 1;
    let mut out = vec![0u64; (values.len() * bits as usize).div_ceil(64)];
    for (i, &value) in values.iter().enumerate() {
        let v = value as u64 & mask;
        let bit = i * bits as usize;
        let (start, offset) = (bit / 64, (bit % 64) as u32);
        let end = (bit + bits as usize - 1) / 64;
        out[start] |= v << offset;
        if end != start {
            out[end] |= v >> (64 - offset);
        }
    }
    out.into_iter().map(|w| w as i64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn bits_for_palette_sizes() {
        assert_eq!(bits_for(1), 2);
        assert_eq!(bits_for(2), 2);
        assert_eq!(bits_for(4), 2);
        assert_eq!(bits_for(5), 3);
        assert_eq!(bits_for(16), 4);
        assert_eq!(bits_for(17), 5);
        assert_eq!(bits_for(304), 9);
    }

    #[test]
    fn entry_spanning_two_longs() {
        // bits = 5: entry 12 occupies bits 60..65, crossing from long 0 into long 1.
        let values: Vec<u32> = (0..13).map(|i| (i * 7 % 32) as u32).collect();
        let longs = encode(&values, 5);
        assert_eq!(longs.len(), 2);
        assert_eq!(decode(&longs, 5, 13), values);
    }

    #[test]
    fn known_layout() {
        // bits = 2, values 1,2,3 -> 0b11_10_01 = 57
        assert_eq!(encode(&[1, 2, 3], 2), vec![57]);
        assert_eq!(decode(&[57], 2, 3), vec![1, 2, 3]);
    }

    #[test]
    fn top_bit_of_long_is_preserved() {
        // 32 entries of 2 bits fill a long exactly; value 3 last sets the sign bit.
        let mut values = vec![0u32; 32];
        values[31] = 3;
        let longs = encode(&values, 2);
        assert!(longs[0] < 0);
        assert_eq!(decode(&longs, 2, 32), values);
    }

    proptest! {
        #[test]
        fn roundtrip(bits in 2u32..=12, seed in proptest::collection::vec(any::<u32>(), 0..2000)) {
            let values: Vec<u32> = seed.iter().map(|v| v & ((1u32 << bits) - 1)).collect();
            let longs = encode(&values, bits);
            prop_assert_eq!(longs.len(), (values.len() * bits as usize).div_ceil(64));
            prop_assert_eq!(decode(&longs, bits, values.len()), values);
        }
    }
}
