use super::*;
use crate::game::idx;

fn profiles(reuse: bool) -> Profiles {
    let mut p = Profiles::default();
    p.crowd.tree_reuse = reuse;
    p.quad.tree_reuse = reuse;
    p.duel.tree_reuse = reuse;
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
