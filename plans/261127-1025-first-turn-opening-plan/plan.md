# Plan: use the 1000 ms first turn for an opening plan

Status: **closed, no gain** — kept in code, off by default (`plan_depth=0`).

## Why
- Turn 1 already searches 900 ms (`FIRST_TURN_MS`, src/main.rs:23; ~172k iterations vs ~14k on later turns),
  but the tree is dropped (`reuse_tree=false`) and the turn-1 move barely matters (corners, no bombs).
- Depth 15 sees only 1-2 bomb cycles (8-turn timers). The opening is a box race, and Legend ranks are mostly decided by boxes.
- Tree reuse between turns lost clearly (docs/bot-strategy.md, RT rows), so carry a *plan*, not the tree.

## Idea
On turn 1, run a deep single-player search for us (depth 30-40, opponents stand still: they start 10+ cells away).
Keep its best line (moves + bomb drops for ~10-15 turns). On later turns, while opponents stay far
(e.g. Manhattan > 6) and the line is still legal, bias the normal 80 ms search toward it:
- option A: our rollout plays the planned move with probability q;
- option B: small leaf bonus for being on the planned cell at that turn.
Drop the plan at the first deviation that the search chose, or when an opponent gets close.

## Phases
| # | Step | Status |
|---|---|---|
| 1 | Arena: `--first-ms N` (first-move budget, default = `--ms`) so turn 1 can be modelled | done |
| 2 | `opening` module: deep solo search on turn 1, returns the planned line | done: one deep line from one search thins out after ~4 turns, so the plan is built turn by turn (15 turns, solo search depth `plan_depth`, budget shared) |
| 3 | Search bias (A, then B) behind config keys `plan_q`, `plan_bonus`, `plan_far` (0 = off) | done differently: play the planned move while we are on its cell, no opponent within `plan_far` (6) and its mean reward is within `plan_margin` (0.1) of the search's choice; off for good once left |
| 4 | Arena: plan on vs off, `--ms 20 --first-ms 225` (same 1:11 ratio as 80/900), 2p and 4p, 2 seeds each | done (`logs/arena-opening.txt`, avg-rank gain of B, seeds 7 / 11): `plan_depth=24` 2p +0.06/−0.03, 4p 0.00/0.00; with `plan_margin=0.25` 2p −0.09/−0.01, 4p +0.11/−0.02; boxes/seat unchanged → noise |
| 5 | If clearly better (> noise ±0.07 rank): submit, follow to 100%, compare with the live rank | skipped: not better |
| 6 | Record results in docs/bot-strategy.md, commit | done |

## Files
- `src/bin/arena/main.rs`, `match_runner.rs` — first-move budget.
- New `src/opening.rs` — solo deep search + planned line (keep < 200 lines).
- `src/search.rs`, `src/rollout.rs`, `src/search_config.rs` — bias + keys.
- `src/main.rs` — call the opening search on turn 1; `scripts/bundle-rust.py` picks up the new module.

## Risks
- Turn-1 time over 1000 ms → keep the opening budget ≤ 850 ms, measure the slowest first turn in test games.
- Plan ignores opponents → only follow it while they are far; normal search keeps full safety.
- Self-play gain may not hold on Legend → confirm by submitting, as for the other changes.
