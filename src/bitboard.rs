//! 143-cell bitboard (13 x 11 grid, bit `c` = cell `c` in row-major order).
//!
//! Three 64-bit words: membership tests, unions and blast masks become a few
//! integer operations instead of scans over the bomb list.

use std::ops::{BitOr, BitOrAssign};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bits([u64; 3]);

impl Bits {
    pub const EMPTY: Bits = Bits([0; 3]);

    #[inline]
    pub fn has(&self, c: u8) -> bool {
        self.0[(c >> 6) as usize] >> (c & 63) & 1 != 0
    }

    #[inline]
    pub fn set(&mut self, c: u8) {
        self.0[(c >> 6) as usize] |= 1 << (c & 63);
    }

    #[inline]
    pub fn count(&self) -> u32 {
        self.0.iter().map(|w| w.count_ones()).sum()
    }

    /// Set cells in increasing order.
    pub fn iter(self) -> impl Iterator<Item = u8> {
        (0..3).flat_map(move |k| {
            let mut w = self.0[k];
            std::iter::from_fn(move || {
                (w != 0).then(|| {
                    let bit = w.trailing_zeros();
                    w &= w - 1;
                    (k as u32 * 64 + bit) as u8
                })
            })
        })
    }
}

impl BitOr for Bits {
    type Output = Bits;
    fn bitor(self, o: Bits) -> Bits {
        Bits([self.0[0] | o.0[0], self.0[1] | o.0[1], self.0[2] | o.0[2]])
    }
}

impl BitOrAssign for Bits {
    fn bitor_assign(&mut self, o: Bits) {
        *self = *self | o;
    }
}

#[cfg(test)]
mod tests {
    use super::Bits;

    #[test]
    fn set_has_iter_across_words() {
        let mut b = Bits::EMPTY;
        for c in [0u8, 63, 64, 127, 128, 142] {
            b.set(c);
        }
        assert_eq!(b.iter().collect::<Vec<_>>(), vec![0, 63, 64, 127, 128, 142]);
        assert!(b.has(64) && !b.has(65) && b.has(142));
        let mut u = Bits::EMPTY;
        u.set(5);
        assert_eq!((b | u).iter().collect::<Vec<_>>(), vec![0, 5, 63, 64, 127, 128, 142]);
    }
}
