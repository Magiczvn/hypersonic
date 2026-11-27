//! Xorshift64 generator of the search, and the bit picking it shares with the rollout policy.

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed | 1) // xorshift must not start at 0
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Uniform pick among the set bits of a non-empty mask.
    pub fn pick(&mut self, mask: u16) -> usize {
        let k = (self.next_u64() % mask.count_ones() as u64) as u32;
        nth_set_bit(mask, k)
    }
}

/// Index of the `k`-th (0-based) set bit of `mask`, which must have more than `k` bits set.
pub fn nth_set_bit(mask: u16, k: u32) -> usize {
    let mut m = mask;
    for _ in 0..k {
        m &= m - 1;
    }
    m.trailing_zeros() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nth_set_bit_counts_from_the_lowest_bit() {
        let mask = 0b10_0110;
        assert_eq!((nth_set_bit(mask, 0), nth_set_bit(mask, 1), nth_set_bit(mask, 2)), (1, 2, 5));
        let mut rng = Rng::new(0);
        assert!((0..100).all(|_| mask & (1 << rng.pick(mask)) != 0));
    }
}
