use super::*;
use crate::game::idx;

/// Default profiles on Smitsimax (the default plays the beam planner, which has no trees).
fn profiles(reuse: bool) -> Profiles {
    let mut p = Profiles::default();
    for cfg in [&mut p.trio, &mut p.quad, &mut p.duel] {
        cfg.tree_reuse = reuse;
        cfg.beam.enabled = false;
    }
    p
}

fn two_players() -> State {
    let mut s = State::empty();
    s.players[0].pos = idx(0, 0);
    s.players[1].pos = idx(12, 10);
    s.boxes[idx(4, 0) as usize] = true;
    s
}

#[test]
fn reuse_keeps_the_subtree_of_the_moves_played() {
    let root = two_players();
    let mut search = Search::new(1, profiles(true));
    let res = search.run(&root, Budget::Iterations(3000));
    let mut next = root.clone();
    next.step(res.actions);
    search.run(&next, Budget::Iterations(0));
    let visits: u32 = search.root_stats(0).iter().map(|s| s.0).sum();
    assert!(visits > 0, "the played child's statistics are the new root");

    // A state that does not follow from the last root: start from scratch.
    let mut other = root.clone();
    other.players[1].pos = idx(12, 8);
    search.run(&other, Budget::Iterations(0));
    assert_eq!(search.root_stats(0).iter().map(|s| s.0).sum::<u32>(), 0);

    // Without reuse nothing is kept.
    let mut fresh = Search::new(1, profiles(false));
    fresh.run(&root, Budget::Iterations(3000));
    fresh.run(&next, Budget::Iterations(0));
    assert_eq!(fresh.root_stats(0).iter().map(|s| s.0).sum::<u32>(), 0);
}

#[test]
fn opp_noise_spreads_the_opponent_tree_evenly() {
    let mut pr = profiles(false);
    pr.duel.opp_noise = 1.0;
    let root = two_players();
    let mut search = Search::new(7, pr);
    search.set_me(0);
    search.run(&root, Budget::Iterations(4000));
    let mask = root.legal_mask(1);
    let visits: Vec<u32> = (0..ACTIONS).filter(|a| mask & (1 << a) != 0).map(|a| search.root_stats(1)[a].0).collect();
    let even = 4000 / visits.len() as u32;
    assert!(visits.iter().all(|&v| v > even * 7 / 10 && v < even * 13 / 10), "random root moves for player 1: {visits:?}");
}