//! Unit tests for the rules simulator.

use super::*;

fn bomb(x: i32, y: i32, owner: u8, timer: u8) -> Bomb {
    Bomb { pos: idx(x, y), owner, timer, range: 3 }
}

fn blast(s: &State, x: i32, y: i32) -> Vec<u8> {
    let mut cells = Vec::new();
    s.for_blast(idx(x, y), 3, |c| cells.push(c));
    cells
}

#[test]
fn blast_reaches_two_cells_per_direction() {
    let s = State::empty();
    let cells = blast(&s, 6, 5);
    assert_eq!(cells.len(), 9);
    assert!(cells.contains(&idx(8, 5)) && !cells.contains(&idx(9, 5)));
}

#[test]
fn blast_stops_on_box_and_includes_it() {
    let mut s = State::empty();
    s.boxes[idx(7, 5) as usize] = true;
    let cells = blast(&s, 6, 5);
    assert!(cells.contains(&idx(7, 5)));
    assert!(!cells.contains(&idx(8, 5)));
}

#[test]
fn blast_is_clipped_at_grid_edge() {
    let s = State::empty();
    assert_eq!(blast(&s, 0, 0).len(), 5);
}

#[test]
fn bomb_explodes_when_timer_hits_zero_and_is_refunded() {
    let mut s = State::empty();
    s.players[0].bombs_left = 0;
    s.add_bomb(bomb(3, 3, 0, 2));
    s.boxes[idx(4, 3) as usize] = true;
    assert_eq!(s.step([0, 0, 0, 0]), [0, 0, 0, 0]);
    assert_eq!(s.bombs()[0].timer, 1);
    assert_eq!(s.step([0, 0, 0, 0]), [1, 0, 0, 0]);
    assert!(s.bombs().is_empty());
    assert_eq!(s.players[0].bombs_left, 1);
    assert!(!s.boxes[idx(4, 3) as usize]);
}

#[test]
fn chain_reaction_credits_each_owner() {
    let mut s = State::empty();
    s.add_bomb(bomb(3, 3, 0, 1));
    s.add_bomb(bomb(5, 3, 1, 6)); // in range of the first bomb
    s.boxes[idx(5, 5) as usize] = true; // only the second bomb reaches it
    assert_eq!(s.explode(), [0, 1, 0, 0]);
    s.act([0, 0, 0, 0]);
    assert!(s.bombs().is_empty());
    assert_eq!(s.players[1].bombs_left, 2);
}

#[test]
fn box_hit_by_both_players_scores_for_both() {
    let mut s = State::empty();
    s.add_bomb(bomb(3, 3, 0, 1));
    s.add_bomb(bomb(3, 5, 1, 1));
    s.boxes[idx(3, 4) as usize] = true; // shields the bombs from each other
    assert_eq!(s.explode(), [1, 1, 0, 0]);
}

#[test]
fn destroyed_box_still_blocks_moves_this_round() {
    let mut s = State::empty();
    s.players[0].pos = idx(4, 4);
    s.add_bomb(bomb(5, 2, 1, 1));
    s.boxes[idx(5, 4) as usize] = true;
    s.step([1, 0, 0, 0]); // try to move right into the exploding box
    assert_eq!(s.players[0].pos, idx(4, 4));
    assert!(!s.boxes[idx(5, 4) as usize]);
}

#[test]
fn destroyed_box_reveals_item_after_moves_and_it_can_be_picked() {
    let mut s = State::empty();
    s.players[0].pos = idx(4, 4);
    s.add_bomb(bomb(5, 2, 1, 1));
    s.boxes[idx(5, 4) as usize] = true;
    s.items[idx(5, 4) as usize] = ITEM_BOMB;
    s.step([1, 0, 0, 0]);
    assert_eq!(s.items[idx(5, 4) as usize], ITEM_BOMB, "item revealed on the floor");
    assert_eq!(s.explode(), [0, 0, 0, 0]);
    assert_eq!(s.act([1, 0, 0, 0]), [ITEM_BOMB, 0, 0, 0]);
    assert_eq!(s.players[0].bombs_left, 2);
    assert_eq!(s.items[idx(5, 4) as usize], 0);
}

#[test]
fn range_item_grows_future_bombs_only() {
    let mut s = State::empty();
    s.players[0].pos = idx(2, 2);
    s.items[idx(3, 2) as usize] = ITEM_RANGE;
    s.step([6, 0, 0, 0]);
    assert_eq!(s.players[0].range, 4);
    assert_eq!(s.bombs()[0].range, 3);
}

#[test]
fn floor_item_stops_and_is_destroyed_by_blast() {
    let mut s = State::empty();
    s.items[idx(4, 3) as usize] = ITEM_RANGE;
    s.boxes[idx(5, 3) as usize] = true;
    s.add_bomb(bomb(3, 3, 0, 1));
    assert_eq!(s.explode(), [0, 0, 0, 0], "item shields the box behind it");
    assert_eq!(s.items[idx(4, 3) as usize], 0);
}

#[test]
fn bomb_placed_then_player_moves_and_bomb_blocks() {
    let mut s = State::empty();
    s.players[0].pos = idx(2, 2);
    s.step([6, 0, 0, 0]); // bomb + move right
    assert_eq!(s.players[0].pos, idx(3, 2));
    assert_eq!(s.players[0].bombs_left, 0);
    assert_eq!(s.bombs(), [bomb(2, 2, 0, BOMB_TIMER)]);
    assert_eq!(s.legal_mask(0) & (1 << 2), 0, "cannot walk back onto the bomb");
    s.step([2, 0, 0, 0]);
    assert_eq!(s.players[0].pos, idx(3, 2));
}

#[test]
fn exploded_bomb_comes_back_only_at_end_of_round() {
    let mut s = State::empty();
    s.players[0].bombs_left = 0;
    s.add_bomb(bomb(3, 3, 0, 1));
    s.explode();
    assert_eq!(s.legal_mask(0) >> 5, 0, "no bomb available this round");
    assert!(!s.walkable(idx(3, 3)), "exploded bomb holds its cell until the end of the round");
    s.act([5, 0, 0, 0]);
    assert!(s.bombs().is_empty());
    assert_eq!(s.players[0].bombs_left, 1);
}

#[test]
fn wall_blocks_blast_and_movement() {
    let mut s = State::empty();
    s.walls[idx(4, 3) as usize] = true;
    let cells = blast(&s, 3, 3);
    assert!(!cells.contains(&idx(4, 3)) && !cells.contains(&idx(5, 3)));
    s.players[0].pos = idx(3, 3);
    assert_eq!(s.legal_mask(0) & (1 << 1), 0, "cannot walk into a wall");
}

#[test]
fn any_bomb_kills_its_owner_included() {
    let mut s = State::empty();
    s.players[0].pos = idx(3, 4);
    s.players[1].pos = idx(4, 3);
    s.add_bomb(bomb(3, 3, 0, 1));
    s.explode();
    assert!(!s.players[0].alive, "own bomb kills");
    assert!(!s.players[1].alive);
    assert_eq!(s.legal_mask(1), 1, "dead player can only stay");
    assert_eq!(s.alive_count(), 0);
}

#[test]
fn four_players_score_and_die_independently() {
    let mut s = State::empty();
    s.players[2].alive = true;
    s.players[3].alive = true;
    s.players[0].pos = idx(0, 0);
    s.players[1].pos = idx(12, 0);
    s.players[2].pos = idx(6, 7); // in the blast of player 3's bomb
    s.players[3].pos = idx(12, 10);
    s.add_bomb(bomb(6, 5, 3, 1));
    s.boxes[idx(4, 5) as usize] = true;
    assert_eq!(s.explode(), [0, 0, 0, 1]);
    assert!(!s.players[2].alive && s.players[3].alive);
    assert_eq!(s.scored, [0, 0, 0, 1], "explode keeps the running score");
    assert_eq!(s.alive_count(), 3);
}

#[test]
fn exploded_bombs_leave_in_order_and_the_list_has_a_cap() {
    let mut s = State::empty();
    s.add_bomb(bomb(0, 0, 0, 5));
    s.add_bomb(bomb(6, 6, 1, 1)); // goes off this round
    s.add_bomb(bomb(12, 10, 0, 7));
    s.step([0; P]);
    let left: Vec<u8> = s.bombs().iter().map(|b| b.pos).collect();
    assert_eq!(left, vec![idx(0, 0), idx(12, 10)], "the others keep their order");
    assert!(!s.bomb_at(idx(6, 6)) && s.bomb_at(idx(0, 0)));
    for k in 0..MAX_BOMBS as i32 + 3 {
        s.add_bomb(bomb(k % W, (k / W) % H, 0, 8));
    }
    assert_eq!(s.bombs().len(), MAX_BOMBS, "bombs past the cap are ignored");
}
