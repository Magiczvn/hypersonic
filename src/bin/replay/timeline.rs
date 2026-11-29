//! `replay <log> timeline`: how each player's game went (boxes, range, bombs) every
//! 10 rounds, bomb placement habits, and the round each player died.

use crate::action_of;
use crate::bitboard::Bits;
use crate::game::{neighbor, xy, State, P};
use crate::game_log::GameLog;

/// Per-player counters over the whole game.
#[derive(Default)]
struct Stats {
    boxes: [i32; P],
    bombs_placed: [u32; P],
    died: [Option<usize>; P],
    /// Bomb quality at placement: boxes in its blast that no bomb on the map already
    /// targets, and bombs with none.
    fresh_boxes: [u32; P],
    zero_bombs: [u32; P],
    /// Most own bombs on the map at once, and rounds alive with every bomb out (capacity-bound).
    max_out: [usize; P],
    all_out: [u32; P],
    alive_rounds: [u32; P],
    /// Bombs dropped next to a bomb (any owner / own), and inside a bomb's blast (they chain).
    next_to: [u32; P],
    next_to_own: [u32; P],
    chained: [u32; P],
    /// Bomb worth against not placing it, with no later bomb (`bomb_worth`): boxes it
    /// earned its owner, bombs that earned none, boxes it took from the others.
    earned: [i32; P],
    worthless: [u32; P],
    stolen: [i32; P],
}

/// Boxes each player gets from the bombs on the map if nobody bombs again.
fn settle(mut s: State) -> [i32; P] {
    let mut total = [0; P];
    for _ in 0..12 {
        if s.bombs().is_empty() {
            break;
        }
        let gains = s.step([0; P]);
        (0..P).for_each(|p| total[p] += gains[p]);
    }
    total
}

/// What `p`'s bomb of this round changes: boxes for `p` and boxes taken from the others,
/// from `before` (the state before the round) and `after` (with the bomb).
pub fn bomb_worth(before: &State, after: &State, acts: [usize; P], p: usize) -> (i32, i32) {
    let mut without = before.clone();
    let mut no_bomb = acts;
    no_bomb[p] %= 5;
    without.step(no_bomb);
    let (with, without) = (settle(after.clone()), settle(without));
    let stolen = (0..P).filter(|&q| q != p).map(|q| without[q] - with[q]).sum();
    (with[p] - without[p], stolen)
}

fn print_row(log: &GameLog, t: usize, s: &State, st: &Stats) {
    let cols: Vec<String> = (0..log.players)
        .map(|p| {
            let pl = &s.players[p];
            let mark = if p == log.me { "*" } else { " " };
            let cap = pl.bombs_left as usize + s.bombs().iter().filter(|b| b.owner as usize == p).count();
            format!("{mark}{p}: {:>2} boxes r{} cap{} placed {:>2}", st.boxes[p], pl.range, cap, st.bombs_placed[p])
        })
        .collect();
    println!("{t:>3} | {}", cols.join(" | "));
}

pub fn timeline(log: &GameLog) {
    let mut s = log.start.clone();
    let mut st = Stats::default();
    let mut causes = Vec::new();
    for (t, round) in log.rounds.iter().enumerate() {
        if t % 10 == 0 {
            print_row(log, t, &s, &st);
        }
        let targeted = s.bombs().iter().fold(Bits::EMPTY, |a, b| a | s.blast(b.pos, b.range));
        for p in (0..log.players).filter(|&p| round[p].bomb) {
            let pl = &s.players[p];
            let fresh = s.blast(pl.pos, pl.range).iter().filter(|&c| s.boxes[c as usize] && !targeted.has(c)).count() as u32;
            st.fresh_boxes[p] += fresh;
            st.zero_bombs[p] += (fresh == 0) as u32;
            let near: Vec<_> = s.bombs().iter().filter(|b| (1..5).any(|d| neighbor(pl.pos, d) == Some(b.pos))).collect();
            st.next_to[p] += !near.is_empty() as u32;
            st.next_to_own[p] += near.iter().any(|b| b.owner as usize == p) as u32;
            st.chained[p] += targeted.has(pl.pos) as u32;
        }
        for p in (0..log.players).filter(|&p| s.players[p].alive) {
            let out = s.bombs().iter().filter(|b| b.owner as usize == p).count();
            st.max_out[p] = st.max_out[p].max(out);
            st.all_out[p] += (s.players[p].bombs_left == 0) as u32;
            st.alive_rounds[p] += 1;
        }
        causes.extend(death_causes(&s, t, log.players));
        let acts: [usize; P] = std::array::from_fn(|p| action_of(&s, p, round[p]));
        let before = s.clone();
        let gains = s.step(acts);
        for p in (0..log.players).filter(|&p| acts[p] >= 5) {
            let (earned, stolen) = bomb_worth(&before, &s, acts, p);
            st.earned[p] += earned;
            st.worthless[p] += (earned <= 0) as u32;
            st.stolen[p] += stolen;
        }
        for p in 0..log.players {
            st.boxes[p] += gains[p];
            st.bombs_placed[p] += round[p].bomb as u32;
            if !s.players[p].alive && st.died[p].is_none() && log.start.players[p].alive {
                st.died[p] = Some(t);
            }
        }
    }
    print_row(log, log.rounds.len(), &s, &st);
    for p in 0..log.players {
        let n = st.bombs_placed[p].max(1) as f32;
        let pct = |count: u32| 100.0 * count as f32 / n;
        // scripts/bomb-capacity-stats.py and bomb-placement-stats.py parse this line.
        println!(
            "bombs {p}: placed {} | fresh boxes per bomb {:.2} | bombs with no fresh box {:.0}% | max on map {} \
             | all bombs out {:.0}% of rounds | next to a bomb {:.0}% (own {:.0}%) | in a blast {:.0}%",
            st.bombs_placed[p],
            st.fresh_boxes[p] as f32 / n,
            pct(st.zero_bombs[p]),
            st.max_out[p],
            100.0 * st.all_out[p] as f32 / st.alive_rounds[p].max(1) as f32,
            pct(st.next_to[p]),
            pct(st.next_to_own[p]),
            pct(st.chained[p])
        );
        println!(
            "bomb worth {p}: boxes per bomb {:.2} | bombs worth no box {:.0}% | boxes taken from others {}",
            st.earned[p] as f32 / n,
            pct(st.worthless[p]),
            st.stolen[p]
        );
    }
    let deaths: Vec<String> = (0..log.players).filter_map(|p| st.died[p].map(|t| format!("{p} at round {t}"))).collect();
    println!("deaths: {}", if deaths.is_empty() { "none".to_string() } else { deaths.join(", ") });
    for c in causes {
        println!("{c}");
    }
}

/// One line per player the explosions of round `t` will kill, from the state before it:
/// `death <p> round <t> at (x, y) by bombs of [owners] boxes <p's boxes so far> vs [others alive]`.
fn death_causes(s: &State, t: usize, players: usize) -> Vec<String> {
    let mut after = s.clone();
    after.explode();
    // Bombs that went off this round keep timer 0 until `act`.
    let exploded: Vec<_> = after.bombs().iter().filter(|b| b.timer == 0).collect();
    (0..players)
        .filter(|&p| s.players[p].alive && !after.players[p].alive)
        .map(|p| {
            let pos = s.players[p].pos;
            let mut owners: Vec<u8> = exploded.iter().filter(|b| s.blast(b.pos, b.range).has(pos)).map(|b| b.owner).collect();
            owners.sort_unstable();
            owners.dedup();
            let others: Vec<String> = (0..players)
                .filter(|&q| q != p && s.players[q].alive)
                .map(|q| format!("{q}:{}{}", after.scored[q], if after.players[q].alive { "" } else { " dies" }))
                .collect();
            format!("death {p} round {t} at {:?} by bombs of {owners:?} boxes {} vs [{}]", xy(pos), after.scored[p], others.join(", "))
        })
        .collect()
}
