# Search speed: more iterations per ms

Date: 2026-11-30. Context: Legend, v5 (41841564), resubmitted as 41853193.

## Problem
Deeper search alone does not pay. Crowd depth 13 -> 15 (`versions/v5/experiments/depth-sweep`) won the
arena 6/6 runs on a Legend-like wall clock but ranked 332 on Legend: 3p avg rank 1.03 vs 0.75, more
self-sealed deaths, iterations/move median 2 816 vs 3 232. The lever is iterations per ms: spend them
on less noisy estimates at the same depth, or on depth only where it pays.

Budget: 65 ms/turn (`src/main.rs` TURN_MS), 900 ms first turn. Legend v5 logs: median ~3 500
iterations/move, p10 ~1 900 (CodinGame machines busy at times).

## What was already tried
| Change | Result |
|---|---|
| v1 speedup: no heap in State, compile-time neighbor table, no danger map when nobody is out of tree | +38% iterations, identical decisions; better avg rank at every player count -> v2 |
| 75 ms per turn | 2 timeouts in 21 battles -> back to 65 ms |
| tree_reuse across turns (v3) | clearly worse: stats built on predicted opponent moves |
| per-leaf blocker table for bombing potential | +1%, dropped |
| crowd depth 15 | arena +, Legend - (above) |

## Options (ordered)
| # | Change | Expected gain | Risk |
|---|---|---|---|
| 1 | Profile: per-section cycle counters in `Search::iterate` (feature `profile`, off in the bot) | know where time goes | none |
| 2 | Root blast timeline: blasts of the root's bombs per round computed once per turn; rollout adds only new bombs; danger map updated incrementally | likely largest (danger map was most of the +38%) | medium: must keep decisions identical |
| 3 | Bitboard explosions (`bitboard.rs`): spread blasts by shifts, not per cell | +10..20% (guess) | low, testable against old code |
| 4 | Cheaper UCB: ln N once per node, sqrt/ln tables for small counts | a few % | very low |
| 5 | Context depth: shallower when iterations are low, deeper late (few boxes, few branches) | depth where affordable | high: arena did not predict Legend for depth |

Not proposed: > 65 ms (timeouts), tree reuse (lost), pondering between turns (next state unknown,
same flaw as reuse).

## Validation
- 2-4 change speed only: identical root stats at equal iterations (replay on real positions, the
  deterministic arena), then `scripts/search-speed.py` for iterations. No long arena needed.
- 5 changes play: arena on wall clock, then Legend. Legend noise is large: v5 alone ranked 308 and
  ~346 on two submissions; judge by per-player-count avg rank and deaths, not rank only.
- Bundle ~77-79k of 100k characters: tables and timeline code must stay small.

## Step 1 result: profile
Tool: `scripts/search-profile.py` after `cargo build --release --features profile --target-dir target-profile --bin replay`, then
`replay <log> <turn> --ms 65` prints cycles per section of `Search::iterate` (`src/search_probe.rs`,
`timed!` in `src/search.rs`; compiled out of the bot). Positions: 3 v5 Legend battles per player
count, turns 15/45/80, 65 ms each.

Probe overhead is large (profile build reaches 54% / 52% / 71% of the plain build's iterations in
2p / 3p / 4p), so short per-round sections are inflated. `leaf` is one long call per iteration and
reads true; against the plain build's cycles per iteration:

| | plain cycles/iter | leaf cycles/iter | leaf share of real time |
|---|---|---|---|
| 2p | ~10 500 | 5 350 | ~51% |
| 3p | ~9 300 | 4 380 | ~47% |
| 4p | ~24 200 | 12 620 | ~52% |

Probe shares (inflated): tree_select 14-17%, act 7-8%, explode 5-7%, rollout_action 5-8%,
danger_map 4-6%, tally 3-5%, backup <1%, clone 0.1%, unattributed 19-32% (probe cost and loop code).

Reading: the leaf evaluation (`Tally::leaf`: pending bombs go off, BFS per living player, then
`bombing_potential` scans the blast of every reachable cell with `for_blast`) is half the search.
It replaces options 2-3 as the first target: ~143 cells x 4 directions x range per player.

Next candidates for the leaf (same values, so decisions identical at equal iterations):
- per leaf, one sweep per direction giving each cell the distance to the first blocker and whether
  it is a box; a cell's box count for range r is then 4 lookups (exact `for_blast` stop rules needed);
- share that table among players with the same range;
- skip `bombing_potential` cells farther than the best value can beat (value <= boxes_max / (d+2)).
If the leaf halves, iterations rise ~+30%; danger map / explosions come after.

## Unresolved
- 3p positions are missing from `scripts/search-speed.py` (2p and 4p only).

## Step 2 result: leaf rewrite (commit below)
`Tally::leaf` now builds `heuristic::BoxRays` once (per direction and cell: steps to the first
blast stopper when it is a box; one sweep per line) and `heuristic::potentials` runs one bitboard
BFS layer at a time for all players together (`Bits::neighbors`), evaluating each layer with the
rays and stopping a player once no farther layer can beat its best (a cell hits at most 4 boxes,
layer d is worth at most 4 / (d + 2)). With `contest` rivals keep expanding in lockstep, so
"a rival reaches it strictly sooner" is a mask test. Values are bit-identical.

Checks: tests against the old scans (400 random maps: rays vs `for_blast` for every cell and
range 1..11, potentials vs full queue BFS + `for_blast` + rival min, contest 1 and 0.75);
48/48 real positions with identical root stats at 3 000 iterations; deterministic arena 2p/3p/4p
identical output. Speed, 4 v5 battles x turns 15/45/80 x 3 runs, 65 ms, interleaved old/new:

| | iterations old | new | gain |
|---|---|---|---|
| 2p | 654 368 | 695 040 | +6.2% |
| 3p | 641 056 | 702 848 | +9.6% |
| 4p | 263 136 | 356 992 | +35.7% |

A first version (rays + per-player bitboard BFS, no early stop) was -7% / -5% / +14%: the rays
table costs ~1 100-1 700 cycles per leaf, more than the old per-cell scans when few cells are
reachable. Still in the leaf (profile build): rays 1 100-1 700 cycles, potential 500-4 800
(duel late game: no early stop, rivals expand fully), pending bombs 500-800.
Bundle: 84 326 of 100 000 characters.

Next: rays as bitboards (per-step masks, branch-free) or only for evaluated cells; then
`tree_select` / `act` / `explode` (profile shares inflated by probes).
## Step 3: calibrated profiler, bitboard rays
`search_probe::report` now subtracts the probes' own cost (calibrated: 19 cycles inside a section,
71 for a probe pair to its caller), so short sections read about right.
`BoxRays` as bitboards: per blast length k and direction, cells whose blast hits a box within k
cells, `hit[k] = pull(boxes | (open & hit[k-1]))`, built up to the widest living range. Rays per
leaf 1 200-1 400 -> ~470-510 cycles. Identical decisions (same checks as step 2).
Tried, no gain (reverted or neutral): UCB scores computed once per action in `Tree::select`
(kept, same result), nodes aligned to 64 bytes (reverted).

Iterations vs the pre-leaf build (`same-and-speed` style run, 65 ms): 2p +21.3%, 3p +24.2%,
4p +45.3%.

Net profile now (share of an iteration): 2p tree_select 24%, leaf 23% (potential 10, pending
bombs 8, rays 5), act 12%, explode 10%, rollout_action 9%, danger_map 8%. 4p: leaf 24%
(potential 14%), tree_select 23%, rollout_action 13%, act 11%, danger_map 11%, explode 10%.Also tried, no gain (reverted): per-action mean cached in tree nodes (saves 9 divisions per select).
Remaining candidates: game simulation (act 11-12%, explode 8-10%, leaf pending bombs 7%), rollout_action + danger_map (15-23%), tree_select (23-29%, compute-bound, no cheap identical change left).

## CodinGame test games (2026-11-30): v5 vs fast build (b5f7fd0)
Same seeds 11/22/33 and opponents (boss), 2p and 4p, 12 games. Median iterations per turn (our
stderr), pooled: 2p 7 200 -> 9 120 (+27%), 4p 3 168 -> 6 400 (+102%; per game 2 288-4 112 ->
5 312-7 328). No timeout of ours (the 3 timeouts were boss seats); max ms 65-82 in both builds.
Results: 2p 3/3 wins both; 4p v5 2/3 wins, fast 3/3. One desync line in 931193635 (boss timeout).
## Step 4: UCB cost, ln table (4513ab6)
New probe `tree_select.ucb` (the `Tree::select` call): 79-104 cycles per call, 16-22% of an
iteration (one `ln` + per legal action a division and a `sqrt`). `search_tree::ln_table`
(`(t as f32).ln()` for t < 8192, 32 KB, built once per `Search`) replaces the `ln`: identical
values, +2.7% / +3.6% / +3.9% iterations (2p / 3p / 4p) vs 4e23057; same identity checks.
Cumulative vs the pre-leaf build: about +25% / +29% / +51%.

Left, each a few % at most with identical decisions: a lighter `leaf` pending-bomb loop (no
`act` bookkeeping), `escape_moves` buffers, `act` loops. Bigger only with different rounding
(not bit-identical, needs statistical checks): exploration term `sqrt(ln t) * inv_sqrt[v]`.
Tried, rejected (user): `fast_ucb` (scores from 1/v, sqrt(ln t), 1/sqrt v tables, 128 KB): best root move same as exact on 66/69 positions (seed change alone: 46/69), but only +2.1% / +2.9% / +1.5% iterations; divisions and sqrt pipeline, select is bound by node loads and branches. Not worth losing bit-identical checks. Code not committed.
