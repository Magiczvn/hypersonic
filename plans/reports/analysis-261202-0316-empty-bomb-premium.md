# Empty-bomb premium: source (phase 2)

Plan: plans/261201-1331-ga-quad-bomb-premium-endgame/phase-02-empty-bomb-premium.md. Base v10 (41869569).

## Data
- Scratchpad `empty-bombs.py` (all player counts) over v9, quad-ga and v10 Legend logs: 17 050 bombs.

| players | our bombs/game | ours with no box and no item in blast | opponents' |
|---|---|---|---|
| 2p | 27.8 | 21% | 9% |
| 3p | 21.4 | 27% | 15% |
| 4p | 17.9 | 34% | 17% |

Opponent within 2 cells of the empty bomb: 9-17% of ours, so these are not attacks.

## Tooling (branch feat/bomb-breakdown, b2366e6)
- Cargo feature `breakdown`: `Tally` books every score change by source (boxes, death, win, items, leaf_box,
  potential, free; traded = rest). `replay` prints our mean reward per root action split by source; the parts add up
  to the mean (checked: 0.291 and 0.005 on 932226135 turn 35).
- `replay --force ACTION`: our root plays only that action, so actions are priced with equal search effort.
- Feature off: same root stats as before (same turn, 20 000 iterations: identical visits and means).

## Result
Scratchpad `forced-bomb.py`: 60 random v10 positions where we placed a bomb hitting no box and no item (25 2p,
21 3p, 14 4p). For each, the played action (X+bomb) and its twin (X), root forced, 10 000 iterations x 2 seeds.

| | free search: bomb visit share | free search: bomb - twin mean | forced: bomb - twin (median / mean) | forced: bomb better |
|---|---|---|---|---|
| all | 68% | +0.101 | -0.014 / +0.010 | 45% |
| 2p | 65% | +0.092 | -0.017 / +0.095 | 44% |
| 3p | 67% | +0.054 | -0.056 / -0.148 | 33% |
| 4p | 74% | +0.187 | +0.032 / +0.097 | 64% |

Mean forced difference by source, all positions: boxes -0.001, death +0.027, win -0.001, items +0.007,
leaf_box -0.010, potential -0.004, free -0.007.

## Reading
- With equal effort, the empty bomb is worth what its twin is worth (coin flip; 3p leans against the bomb). No reward
  component carries a premium: the reward is not defective.
- The premium of earlier measurements (+0.025 median, phase "Result B" of 261130 plan) and the +0.10 here come from
  the free search: the most visited action's mean is computed over a better-developed subtree, the twin's over a few
  early, poorly played iterations. Selection, not value.
- One example (932226135, turn 35): free search up+bomb 0.291 (19 849 visits) vs up 0.005 (42); forced up 0.82 / 0.53,
  up+bomb 0.32 / 0.46 (seeds 1 / 2). Forced values also swing +-0.15 between seeds: per position the call is noise.
- Why we still bomb twice as often in empty space: not established. Candidates: early lock-in with low `ucb_c`
  (0.49-0.79 in the profiles) when bomb and twin are near-equal, plus anything that makes bomb actions look good in
  the first iterations (rollout play after the root).

## Options
- (a) Close: no defect; the empty bombs cost little by this measure (forced difference ~0).
- (b) Root tie-break: when the chosen action places a bomb whose blast reaches no box or item and its twin's mean is
  within e (e.g. 0.05) with enough visits, play the twin (keeps the bomb for later). One config key, 0 = off; arena
  per player count, gauntlet, Legend.
- (c) Look into the lock-in itself (`ucb_c` at the root only, or a minimum visit share per root action): touches the
  whole search, broader than bombs.

## Unresolved
- 2 seeds x 10 000 iterations per action leave per-position noise around +-0.15; the aggregate over 60 positions is
  the signal, not single rows.
- Sample is v10 only, conditioned on positions where we bombed (twin-better cases where we did not bomb are not in it).

## Option (b) arena (2026-12-02, logs/arena-spare.txt)
`spare=M` vs v10, 3 seeds x 100 games per cell, gain = normalised avg rank (> 0: spare better):

| spare | 2p | 3p | 4p |
|---|---|---|---|
| 0.05 | -0.010 | +0.045 (3/3 >= 0) | +0.018 |
| 0.1 | +0.063 (one +0.24 seed) | +0.028 | -0.006 |
| 0.2 | +0.007 | -0.003 | +0.051 (3/3 > 0) |
| 1 | -0.060 (3/3 < 0, deaths 0.12 -> 0.17) | +0.020 | +0.002 |

Overall +0.013: noise, except that always sparing hurts duels (empty bombs there are pressure). Crowd-only margins
lean slightly positive, within arena noise.
