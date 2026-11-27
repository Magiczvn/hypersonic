//! `replay <log> doom`: for each of our deaths, the last turn we could still have
//! survived, and the move that lost it.
//!
//! "Could survive from turn t": some sequence of our moves from the state of turn t
//! (no more bombs from us, the opponents playing their real logged moves) stays alive
//! for `HORIZON` rounds. Floor items are ignored for blasts (we might pick them up).

use crate::game::{neighbor, State, P};
use crate::game_log::GameLog;
use crate::{action_name, action_of};

/// Every bomb on the map goes off within 8 rounds.
const HORIZON: usize = 9;
/// How far back from a death we look for the losing move.
const LOOK_BACK: usize = 15;

/// Whether player `me` can survive from `world` at the start of round `t`. `still`: the
/// others stand still and drop nothing instead of playing their real moves.
fn can_survive(log: &GameLog, world: &State, t: usize, still: bool) -> bool {
    survives(log, world, t, still, log.me)
}

fn survives(log: &GameLog, world: &State, t: usize, still: bool, me: usize) -> bool {
    let mut world = world.clone();
    for c in 0..world.items.len() {
        if !world.boxes[c] {
            world.items[c] = 0;
        }
    }
    let mut cells = vec![world.players[me].pos];
    for round in log.rounds.iter().skip(t).take(HORIZON) {
        let mut seen = [false; 256];
        let mut next = Vec::new();
        for &c in &cells {
            let mut probe = world.clone();
            probe.players[me].pos = c;
            probe.players[me].alive = true;
            probe.explode();
            if !probe.players[me].alive {
                continue;
            }
            let legal = probe.legal_mask(me);
            for dir in (0..5).filter(|&d| legal & (1 << d) != 0) {
                let n = neighbor(c, dir).unwrap_or(c);
                if !std::mem::replace(&mut seen[n as usize], true) {
                    next.push(n);
                }
            }
        }
        if next.is_empty() {
            return false;
        }
        // The world goes on with the opponents' real moves; we are only a probe in it.
        let mut acts: [usize; P] = std::array::from_fn(|p| if still { 0 } else { action_of(&world, p, round[p]) });
        acts[me] = 0;
        world.explode();
        world.act(acts);
        cells = next;
    }
    true
}

pub fn doom(log: &GameLog) {
    let mut states = vec![log.start.clone()];
    for round in &log.rounds {
        let mut s = states.last().unwrap().clone();
        let acts: [usize; P] = std::array::from_fn(|p| action_of(&s, p, round[p]));
        s.step(acts);
        states.push(s);
    }
    let Some(death) = (1..states.len()).find(|&t| states[t - 1].players[log.me].alive && !states[t].players[log.me].alive) else {
        println!("doom: we did not die");
        return;
    };
    let death = death - 1; // the round whose explosions killed us
    let last_ok = (death.saturating_sub(LOOK_BACK)..=death).rev().find(|&t| can_survive(log, &states[t], t, false));
    match last_ok {
        Some(t) if t == death => println!("doom: death in round {death} looks avoidable in that round itself"),
        Some(t) => {
            let s = &states[t];
            let moves: Vec<String> = (0..log.players).map(|p| format!("{p}:{}", action_name(action_of(s, p, log.rounds[t][p])))).collect();
            // Our move alone sealed us in if, after it (the opponents doing nothing from round t
            // on), there is no way out.
            let mut after = s.clone();
            let mut acts = [0usize; P];
            acts[log.me] = action_of(s, log.me, log.rounds[t][log.me]);
            after.step(acts);
            let sealed = !after.players[log.me].alive || !can_survive(log, &after, t + 1, true);
            // In a duel: could the opponent still escape at that moment (we play our real moves)?
            let opp = (0..log.players).find(|&p| p != log.me && s.players[p].alive);
            let opp_note = match opp {
                Some(q) if log.players == 2 => {
                    if survives(log, s, t, false, q) { "; opponent could escape" } else { "; opponent was doomed too" }
                }
                _ => "",
            };
            println!(
                "doom: death in round {death}; last turn with a way out: {t} ({} rounds before); moves then: {}; {}",
                death - t,
                moves.join(" "),
                if sealed { "self-sealed (no way out even if the opponents do nothing)" } else { "the opponents' moves closed the way out" }
            );
            println!("doom: at that moment{opp_note}");
        }
        None => println!("doom: death in round {death}; no way out in the {LOOK_BACK} rounds before"),
    }
}
