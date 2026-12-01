---
status: completed
---
# 3 players: claim the empty corner

Context: plans/reports/analysis-261201-0038-three-player-target-zones.md. In 3p one quadrant has no spawn (~11 boxes).
Winners take 3.8 of its boxes, 3rd places 1.0; the seat adjacent to it wins 80% of games. Among the two adjacent
players, the one taking more of the corner wins 70% (us) vs 20%. Decisive window: rounds 30-60.

## Where v8 stands (Legend, scratchpad `trio-zones.py`)
| | seat | games | win | own boxes | empty-corner boxes | of which t30-60 | reaches corner |
|---|---|---|---|---|---|---|---|
| v7 41856514 | adjacent | 15 | 20% | 12.1 | 2.33 (rival 3.73) | 1.47 | 67% |
| v8 41860970 | adjacent | 25 | 56% | 12.4 | 3.44 (rival 2.88) | 1.76 | 88% |
| v8 41860970 | diagonal | 9 | 22% | 11.0 | 0.22 | 0 | 11% |

v8's GA trio profile already wins the race more (depth 18, potential 1.32, box_slope 0.02). Samples are small; the
diagonal seat (one game in three) looks like the weak spot now.

## Why the search misses it
`heuristic::potentials` (leaf) keeps only the best spot, `boxes_hit / (d + 2)`, and stops a player once no farther
layer can beat it. A 2-box spot 8 cells away (0.2) loses to a 1-box spot 2 cells away (0.25), so the corner only
pulls once we are near it. Rollouts (depth 18) can walk there, but a box-mass term (4p plan, option A) did nothing in
4p. The difference here: 11 boxes with one rival, not boxes shared by everyone.

## Options
| # | Idea | Gain | Risk |
|---|---|---|---|
| A | Diagnostic: adjacent-seat 3p games where the rival scored first in the corner; at rounds 25-45 replay our position: distance to the corner, best leaf spot, root stats with a corner bonus (`--cfg`). Same for diagonal-seat losses | tells if it is a horizon problem before code | low (replay only) |
| B | `free_bonus` (trio): leaf spot value x (1 + b) inside a free quadrant = a spawn quadrant whose owner is dead or never existed (covers 4p games down to 3 alive). Pruning bound becomes 4 (1 + b) / (d + 3) | earlier commitment to the corner | double counts rollout boxes; may pull us into the rival's blasts (deaths); bot must keep spawn positions from turn 0 (`State` / bot main, arena, replay) |
| C | Race pricing: contest for free-quadrant spots uses `contest_free` instead of `contest` (lower = we concede when the rival is closer, higher = we fight) | sharper race decisions | contest already in GA; small effect likely |

Recommended: A first. B only if A shows we stay home while a rich corner is reachable; C as a GA gene with B.

## Steps
1. A: script over v8 3p logs (41860970, then the next submissions): positions, `replay <log> <turn>` stats with
   and without a bonus; report in plans/reports/.
2. B: `free` quadrant mask from spawn positions (turn 0) and alive flags; `free_bonus` in `SearchConfig`, `trio.`
   prefix, 0 by default. Off = same play (48 replay positions + arena 2p/3p/4p identical, scratchpad `same-as-main.py`).
   Unit tests: mask for 3p start, 4p with one dead; potentials with bonus; pruning bound.
3. Arena 3p, seeds 7/11/13, b = 0.25/0.5/1.0 vs v8; GA `--profile trio` with `free_bonus` (and `contest_free`) if a
   value leads.
4. Gauntlet `--only 3` (90 pairs = 30 3p) vs versions/v8/bot.rs, then Legend if ahead.

Never edit main's src while a GA/arena run is in progress (it rebuilds from src): build in a git worktree.

## Success
3p avg rank better on the gauntlet (beyond one sd) and on Legend; empty-corner boxes per game up for both seats;
3p deaths not above v8's 24%.

## Result A (2026-12-01)
Report: plans/reports/analysis-261201-0637-empty-corner-access.md.
- The race is decided by when the way into the corner opens (lost races: 10 turns later) and the wait after it
  (27 vs 16 turns).
- The map drives it: adjacent seats differ in boxes to cross in 68% of games. One more box than the rival: race won
  27%, two more: 21%; one fewer: 59%. Equal: 41%.
- Cause (from code): leaf `potentials` walks floor only, so the corner behind a door is invisible and a door box is
  worth 1 like any box.

Verdict: B, reshaped: a leaf term for free-quadrant boxes reached through boxes (0-1 BFS, crossing cost), so door boxes
carry the corner's value. Evaluate on games where our door is longer.

## B progress (2026-12-01)
Branch feat/free-corner (worktree ../BomberMan-corner, 1b085a4): `src/free_quadrant.rs`, keys `free` (weight, 0 =
off) and `door` (extra steps per box crossed, default 3). Free cells = spawn quadrants of players not alive (spawns by
id: 0 (0,0), 1 (12,10), 2 (12,0), 3 (0,10), checked on 111 Legend logs). Leaf adds
`per_box x free x boxes_in_free / (steps + 2)`, x contest when a rival gets in sooner; steps by bucketed bitboard BFS.
Off = v8 (48/48 replay positions, arena 2p/3p/4p identical); `trio.free=0.5` changes 8/48 positions; no measurable
slowdown. Arena sweep 3p (logs/arena-trio-free.txt, ms 55, 6 threads, gain of the variant vs v8, seeds 7/11/13):

| variant | gains | mean |
|---|---|---|
| free 0.25 | -0.07 / +0.11 / -0.09 | -0.02 |
| free 0.5 | -0.10 / -0.15 / -0.05 | -0.10 |
| free 1 | -0.04 / -0.18 / +0.04 | -0.06 |
| free 0.5 door 1 | -0.04 / -0.02 / -0.03 | -0.03 |
| free 0.5 door 6 | +0.08 / +0.12 / +0.05 | +0.08 (deaths 0.21 vs 0.28) |

All within run noise (+-0.3) except a hint for a high door cost. Self-play caveat: the arena rival is v8 itself, not
a Legend bot that heads for the corner early.

## Result B (2026-12-01)
free 0.5 door 6: gauntlet 30 3p pairs -0.10 +- 0.19; Legend 41865068 rank 306/817, 3p 40 games win 55%, avg rank
0.60 (v8: 50%, 0.71). Adopted by the user as v9 (tag v9, versions/v9/info.txt).

## Unresolved
- Correlation vs cause: losing the race may follow a weak opening at home, not target choice.
- v8's numbers rest on 34 games; the race gain may already be most of what B could add.
- Whether the rollout opponent model predicts the rival's arrival in the corner.
