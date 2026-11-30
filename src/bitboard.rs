//! 143-cell bitboard (13 x 11 grid, bit `c` = cell `c` in row-major order).
//!
//! Three 64-bit words: membership tests, unions and blast masks become a few
//! integer operations instead of scans over the bomb list.

use crate::game::{N, W};
use std::ops::{BitAnd, BitOr, BitOrAssign};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Bits([u64; 3]);

/// Cells of a column, as a compile-time bitboard.
const fn column(x: usize) -> Bits {
    let mut b = [0u64; 3];
    let mut c = x;
    while c < N {
        b[c / 64] |= 1 << (c % 64);
        c += W as usize;
    }
    Bits(b)
}

/// Every cell of the grid.
pub const ALL: Bits = {
    let mut b = [u64::MAX; 3];
    b[2] = (1 << (N - 128)) - 1;
    Bits(b)
};
const NOT_FIRST_COL: Bits = column(0).not_in(ALL);
const NOT_LAST_COL: Bits = column(W as usize - 1).not_in(ALL);

impl Bits {
    pub const EMPTY: Bits = Bits([0; 3]);

    /// Cells of `all` not in `self`.
    const fn not_in(self, all: Bits) -> Bits {
        Bits([all.0[0] & !self.0[0], all.0[1] & !self.0[1], all.0[2] & !self.0[2]])
    }

    /// Only cell `c`.
    pub fn one(c: u8) -> Bits {
        let mut b = Bits::EMPTY;
        b.set(c);
        b
    }

    pub fn is_empty(&self) -> bool {
        self.0 == [0; 3]
    }

    /// Cells of `self` not in `o`.
    pub fn minus(self, o: Bits) -> Bits {
        Bits([self.0[0] & !o.0[0], self.0[1] & !o.0[1], self.0[2] & !o.0[2]])
    }

    /// Bit `c` moves to `c + k` (`k` < 64), bits past the grid dropped.
    fn up_by(self, k: u32) -> Bits {
        let w = self.0;
        Bits([w[0] << k, w[1] << k | w[0] >> (64 - k), w[2] << k | w[1] >> (64 - k)]) & ALL
    }

    /// Bit `c` moves to `c - k` (`k` < 64).
    fn down_by(self, k: u32) -> Bits {
        let w = self.0;
        Bits([w[0] >> k | w[1] << (64 - k), w[1] >> k | w[2] << (64 - k), w[2] >> k])
    }

    /// Cells whose neighbor in direction `DIRS[d]` (1 right, 2 left, 3 down, 4 up) is in `self`.
    pub fn pull(self, d: usize) -> Bits {
        match d {
            1 => self.down_by(1) & NOT_LAST_COL,
            2 => self.up_by(1) & NOT_FIRST_COL,
            3 => self.down_by(W as u32),
            _ => self.up_by(W as u32),
        }
    }

    /// The cells next to a cell of `self` (4 directions, within the grid).
    pub fn neighbors(self) -> Bits {
        let w = W as u32;
        (self & NOT_LAST_COL).up_by(1) | (self & NOT_FIRST_COL).down_by(1) | self.up_by(w) | self.down_by(w)
    }

    #[inline]
    pub fn has(&self, c: u8) -> bool {
        self.0[(c >> 6) as usize] >> (c & 63) & 1 != 0
    }

    #[inline]
    pub fn set(&mut self, c: u8) {
        self.0[(c >> 6) as usize] |= 1 << (c & 63);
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

impl BitAnd for Bits {
    type Output = Bits;
    fn bitand(self, o: Bits) -> Bits {
        Bits([self.0[0] & o.0[0], self.0[1] & o.0[1], self.0[2] & o.0[2]])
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

    #[test]
    fn neighbors_match_the_neighbor_table() {
        use crate::game::{neighbor, N};
        for c in 0..N as u8 {
            let mut one = Bits::EMPTY;
            one.set(c);
            let mut want: Vec<u8> = (1..5).filter_map(|d| neighbor(c, d)).collect();
            want.sort();
            assert_eq!(one.neighbors().iter().collect::<Vec<_>>(), want, "cell {c}");
        }
    }
}
