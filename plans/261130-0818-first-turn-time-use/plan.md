---
status: pending
---
# First turn: use the 1000 ms

Context: turn 0 already searches 900 ms (`src/main.rs` FIRST_TURN_MS): v5 Legend median
~134 000 iterations at turn 0 vs ~3 500 later, but the tree is thrown away (`tree_reuse` off),
so it only decides the first move, which barely matters.

## Options
| # | Idea | Gain | Risk |
|---|---|---|---|
| A | Keep our tree across the opening while no opponent is near (walking distance > 2 x (depth - t), or the first N turns): turns 1, 2, 3... start from a subtree with tens of thousands of visits | the 900 ms keeps paying through the opening race for boxes/items | medium: tree_reuse lost in v3 (stats built on predicted opponent moves), but players in corners hardly interact early; `Tree::reroot` keeps a tree only when every other player played its predicted move, which has to be relaxed for this gate |
| B | Solo opening plan: 900 ms searching only our player at depth 20-24, follow the first 8-15 moves while opponents are far, fall back to search when it diverges | a much deeper opening than depth 13 | higher: new code, a fixed plan can be wrong when an opponent arrives early |
| C | Per-map static tables (neighbor table without walls) | small per-turn speedup | low, small gain (walls already in tables/bitboards) |
| D | Measure machine speed at turn 0 (iterations/ms) and pick depth for the game | avoids depth 13 on a busy machine (p10 ~1 700 iterations) | medium; play change, no extra time |

Recommended first: A (reuses `Tree::reroot`, needs only an "opening, opponents far" gate).

## Steps (A)
1. Config `opening_reuse` (turns or distance gate), off by default; reroot keeps our tree when the gate holds, whatever the opponents played.
2. Replay check: turn 1 root visits with/without, same move most of the time.
3. Arena on wall clock: `--first-ms 900 --ms 33/45/55`, 3 seeds per player count vs current.
4. Legend if the arena is ahead; judge by per-player-count avg rank (gain is limited to ~10 turns, noise is large).

## Success
Arena ahead on most runs, no extra deaths; Legend avg rank not worse at any player count.

## Unresolved
- Gate: fixed turn count vs distance to the nearest opponent.
- Whether opponents' trees should be kept too (their predictions feed our tree's rollouts).

## Result (2026-11-30)
Option A lost in the arena (versions/v5/experiments/opening-reuse): opening_turns=10 2p -0.13, until-meet 2p -0.40 with 3x the deaths. Same flaw as v3 tree-reuse: stale visits from a shorter horizon outweigh the new search.

Value of the 900 ms itself (arena --first-ms 900 vs --first-ms-b 65, same code, 80 games, 12 threads, logs/arena-first-turn.txt), gain of the 65 ms side: 2p -0.08 -0.04 -0.01 (mean -0.04), 3p -0.06 +0.06 +0.07 (+0.02), 4p +0.01 -0.14 +0.17 (+0.01). Within noise: the extra first-turn time is worth nothing measurable, and the opening barely predicts Legend results (scripts/opening-stats.py). Direction closed.
