//! Positional potential used at search leaves: how good is a player's spot
//! for bombing boxes soon? (The old greedy bot's scoring, as a function.)

use crate::bitboard::Bits;
use crate::game::{neighbor, State, N, P};

/// max over reachable cells of `boxes_hit / (distance + 2)` for player `p`.
/// Counts every box, so call it after pending bombs are resolved.
pub fn bombing_potential(s: &State, p: usize) -> f32 {
    let start = s.players[p].pos;
    let range = s.players[p].range;
    let mut dist = [u8::MAX; N];
    let mut queue = [0u8; N];
    let (mut head, mut tail) = (0, 1);
    queue[0] = start;
    dist[start as usize] = 0;
    let mut best = 0.0f32;
    while head < tail {
        let c = queue[head];
        head += 1;
        let d = dist[c as usize];
        let mut boxes = 0;
        s.for_blast(c, range, |h| boxes += s.boxes[h as usize] as i32);
        best = best.max(boxes as f32 / (d as f32 + 2.0));
        for dir in 1..5 {
            if let Some(n) = neighbor(c, dir) {
                if dist[n as usize] == u8::MAX && s.walkable(n) {
                    dist[n as usize] = d + 1;
                    queue[tail] = n;
                    tail += 1;
                }
            }
        }
    }
    best
}

/// Cells each player's bombs would cover if they went off now: the union of the
/// blasts of every chain (bombs that set each other off) holding one of its bombs.
pub fn chain_coverage(s: &State) -> [u32; P] {
    let bombs = s.bombs();
    let n = bombs.len().min(64);
    let blasts: Vec<Bits> = bombs[..n].iter().map(|b| s.blast(b.pos, b.range)).collect();
    // Chain groups: a bomb joins the group of any bomb whose blast reaches it.
    let mut group: Vec<usize> = (0..n).collect();
    fn root(g: &mut [usize], mut i: usize) -> usize {
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    for (i, blast) in blasts.iter().enumerate() {
        for (j, b) in bombs[..n].iter().enumerate() {
            if i != j && blast.has(b.pos) {
                let (a, b) = (root(&mut group, i), root(&mut group, j));
                group[a] = b;
            }
        }
    }
    let mut area = vec![Bits::EMPTY; n];
    let mut owners = vec![0u8; n];
    for (i, (blast, b)) in blasts.iter().zip(bombs).enumerate() {
        let r = root(&mut group, i);
        area[r] |= *blast;
        owners[r] |= 1 << b.owner;
    }
    let mut cover = [Bits::EMPTY; P];
    for r in (0..n).filter(|&i| owners[i] != 0) {
        for (p, c) in cover.iter_mut().enumerate() {
            if owners[r] & (1 << p) != 0 {
                *c |= area[r];
            }
        }
    }
    cover.map(|c| c.count())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{idx, Bomb};

    #[test]
    fn a_chain_covers_the_union_of_its_blasts_for_each_owner() {
        let mut s = State::empty();
        let bomb = |x, y, owner| Bomb { pos: idx(x, y), owner, timer: 8, range: 2 };
        s.add_bomb(bomb(4, 4, 0));
        s.add_bomb(bomb(5, 4, 1)); // in the blast of (4,4): same chain
        s.add_bomb(bomb(10, 8, 0)); // alone
        let one = |x, y| s.blast(idx(x, y), 2).count();
        let chain = (s.blast(idx(4, 4), 2) | s.blast(idx(5, 4), 2)).count();
        let cover = chain_coverage(&s);
        assert_eq!(cover[1], chain);
        assert_eq!(cover[0], chain + one(10, 8));
        assert_eq!(cover[2], 0);
    }
}
