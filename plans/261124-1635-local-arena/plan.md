# Plan: local arena for tuning the bot

Goal: compare bot variants offline with the validated simulator (0 desyncs vs CodinGame),
without spending CodinGame test games (10/min, 600/day). Main question: why the Bronze bot
destroys fewer boxes than the boss.

| # | Step | Status |
|---|---|---|
| 1 | `SearchConfig` (all tunables) + `Budget::{Until, Iterations}` | done |
| 2 | Real map layout via first-turn `MAP` stderr dump | done: walls odd/odd, boxes mirrored on 2 axes, ~2/3 hold items, starts 0:(0,0) 1:(12,10) 2:(12,0) 3:(0,10) |
| 3 | `src/bin/arena/` — `map_gen.rs`, `match_runner.rs`, `main.rs` (threads, seat swap, stats) | done |
| 4 | Sanity: default vs default = 50% | done |
| 5 | Round 1: one-parameter variants vs default, 2p and 4p | running |
| 6 | Confirm the best variant against the Bronze boss on CodinGame, submit if better | pending |

## Design
- Fixed iterations per move (not wall clock): reproducible and independent of machine load.
- Each map is played twice with seats swapped; 4p seats alternate A,B,A,B.
- Ranking like the referee: later elimination wins; same turn (or timeout) → more boxes.
- End: ≤1 alive, 200 turns, or 20 turns after the last box. ("State unchanged 20 turns" not modelled.)

## Risks
- Self-play can overfit to our own style → every winner is re-checked against the CodinGame boss.
- Item ratio and box count of generated maps are estimates from one real map.
