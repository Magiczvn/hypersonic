use super::*;
use crate::beam_eval::{future_boxes, items, Eval};
use crate::game::{idx, Bomb, ITEM_BOMB, W};

/// Open map, only player 0 alive at (6, 5).
fn alone() -> State {
    let mut s = State::empty();
    s.players[0].pos = idx(6, 5);
    s.players[1].alive = false;
    s
}

fn no_opponents() -> [Vec<usize>; P] {
    std::array::from_fn(|_| Vec::new())
}

fn run(s: &State, allowed: u16, budget: Budget) -> Plan {
    plan(s, 0, allowed, &no_opponents(), &BeamConfig::default(), budget)
}

#[test]
fn items_follow_the_paper_curve() {
    let mut s = alone();
    s.players[0].range = 5;
    s.players[0].bombs_left = 2;
    s.add_bomb(Bomb { pos: idx(0, 0), owner: 0, timer: 5, range: 5 });
    // 2 extra range, 2 extra bombs (one of them on the map).
    let expected = 0.9 * 2.0 + 0.4 * 2.0 + 3.4 * 2.0 + 1.7 * 2.0 + 0.7 * 2.0;
    assert!((items(&BeamConfig::default(), &s, 0) - expected).abs() < 1e-4);
}

#[test]
fn a_box_goes_to_the_first_bomb_reaching_it() {
    let cfg = BeamConfig::default();
    let mut s = alone();
    s.boxes[idx(6, 3) as usize] = true;
    s.add_bomb(Bomb { pos: idx(6, 5), owner: 0, timer: 3, range: 3 });
    assert!((future_boxes(&cfg, &s, 0) - 0.95f32.powi(3)).abs() < 1e-5);
    s.add_bomb(Bomb { pos: idx(6, 2), owner: 1, timer: 2, range: 3 });
    assert_eq!(future_boxes(&cfg, &s, 0), 0.0, "the rival's bomb goes off first");
    assert_eq!(future_boxes(&cfg, &s, 1), 0.95f32.powi(2));
}

#[test]
fn position_heads_for_the_centre_then_the_boxes() {
    let cfg = BeamConfig::default();
    let mut s = alone();
    s.players[0].pos = idx(0, 5);
    for x in 0..W {
        s.boxes[idx(x, 0) as usize] = true;
        s.boxes[idx(x, 10) as usize] = true;
    }
    assert!((Eval::new(&cfg, &s).position(&cfg, &s, 0) + 0.04 * 6.0).abs() < 1e-5, "26 boxes: centre 6 cells away");
    s.boxes.fill(false);
    s.boxes[idx(3, 5) as usize] = true;
    assert!((Eval::new(&cfg, &s).position(&cfg, &s, 0) + 0.1 * 3.0).abs() < 1e-5, "1 box 3 cells away");
}

#[test]
fn walks_out_of_a_blast() {
    let mut s = alone();
    s.add_bomb(Bomb { pos: idx(6, 5), owner: 1, timer: 3, range: 4 });
    let p = run(&s, u16::MAX, Budget::Iterations(20_000));
    assert!(p.levels >= 3, "levels {}", p.levels);
    assert!(p.score > -100.0, "a safe line exists, got {}", p.score);
    assert_ne!(p.first % 5, 0, "staying on the bomb is the only fatal first move class");
}

#[test]
fn one_level_takes_the_item_next_door() {
    let mut s = alone();
    s.items[idx(7, 5) as usize] = ITEM_BOMB;
    let p = run(&s, u16::MAX, Budget::Iterations(10));
    assert_eq!((p.levels, p.first % 5), (1, 1), "right, onto the item: {:?} {} {}", p.line, p.score, p.nodes);
}

#[test]
fn one_level_bombs_next_to_boxes() {
    let mut s = alone();
    s.boxes[idx(6, 4) as usize] = true;
    s.boxes[idx(6, 6) as usize] = true;
    let p = run(&s, u16::MAX, Budget::Iterations(10));
    assert!(p.first >= 5, "a bomb hits both boxes, got {}", p.first);
}

#[test]
fn the_root_mask_is_respected_unless_nothing_is_left() {
    let s = alone();
    assert_eq!(run(&s, 1 << 3, Budget::Iterations(2_000)).first, 3);
    let mut boxed = alone();
    for d in 1..5 {
        boxed.walls[neighbor_of(idx(6, 5), d) as usize] = true;
    }
    boxed.players[0].bombs_left = 0;
    assert_eq!(run(&boxed, 1 << 1, Budget::Iterations(100)).first, 0, "only stay is legal");
}

fn neighbor_of(c: u8, d: usize) -> u8 {
    crate::game::neighbor(c, d).unwrap()
}

#[test]
fn same_input_same_line_and_dead_players_stay() {
    let mut s = alone();
    s.boxes[idx(4, 5) as usize] = true;
    s.players[1] = crate::game::Player { pos: idx(0, 0), bombs_left: 1, range: 3, alive: true };
    let a = run(&s, u16::MAX, Budget::Iterations(5_000));
    let b = run(&s, u16::MAX, Budget::Iterations(5_000));
    assert_eq!((a.line, a.nodes), (b.line, b.nodes));
    s.players[0].alive = false;
    assert_eq!(run(&s, u16::MAX, Budget::Iterations(100)).first, 0);
}

/// Dead-end corridor x = 0..=3 on row 5 (walls above and below), open from x = 4 on;
/// player 1 at `rival` with range 6.
fn corridor(me: (i32, i32), rival: (i32, i32)) -> State {
    let mut s = State::empty();
    for x in 0..=3 {
        s.walls[idx(x, 4) as usize] = true;
        s.walls[idx(x, 6) as usize] = true;
    }
    s.players[0].pos = idx(me.0, me.1);
    s.players[1].pos = idx(rival.0, rival.1);
    s.players[1].range = 6;
    s
}

#[test]
fn entering_a_dead_end_next_to_a_rival_is_killable() {
    // Bombs appear after the moves of their round: from (3, 5) we can still step onto the
    // mouth (4, 5) as the rival bombs it, but not from (2, 5). With a bomb of ours on (3, 5)
    // (bomb+left) we survive on (0, 5): ours sets the rival's off and shields the blast.
    let s = corridor((3, 5), (5, 5));
    let killable = crate::beam_opponents::killable_mask(&s, 0, s.legal_mask(0), 100_000);
    assert_eq!(killable, 1 << 2, "only left walks into the trap: {killable:#b}");
    let mask = crate::beam_opponents::root_mask(&s, 0, &BeamConfig::default());
    assert_eq!(mask & (1 << 2), 0);
}

#[test]
fn when_every_action_is_killable_none_is_removed() {
    // Without bombs of our own (one could shield us from the blast) every move is a trap.
    let mut s = corridor((1, 5), (4, 5));
    s.players[0].bombs_left = 0;
    let legal = s.legal_mask(0);
    assert_eq!(crate::beam_opponents::killable_mask(&s, 0, legal, 100_000), legal);
    assert_eq!(crate::beam_opponents::root_mask(&s, 0, &BeamConfig::default()), legal);
    assert_eq!(crate::beam_opponents::killable_mask(&s, 0, legal, 0), 0, "cap 0 = off");
}

#[test]
fn a_rival_between_boxes_is_predicted_to_bomb() {
    let mut s = State::empty();
    s.players[0].pos = idx(0, 0);
    s.players[1].pos = idx(6, 5);
    s.boxes[idx(6, 4) as usize] = true;
    s.boxes[idx(6, 6) as usize] = true;
    let lines = crate::beam_opponents::predict(&s, 0, &BeamConfig::default(), || Budget::Iterations(20_000));
    assert!(lines[0].is_empty() && lines[2].is_empty());
    assert!(lines[1].iter().take(3).any(|&a| a >= 5), "line {:?}", lines[1]);
}
