---
status: completed
---
# 4 players: win the mid-game box race

Context: plans/reports/analysis-261130-2010-four-player-losses.md. 4p games are mostly lost alive (46%) by a few boxes
(median 3). The gap opens in rounds 20-60: in losses the winner takes 3.5 boxes outside its zone vs our 1.7, and others
take 3.0 from ours; 60% of our away bombs hit no fresh box (opponents 37%). Profiles: `quad` (4 alive) is tuned apart
from `trio` since 0184b8b.

## Options
| # | Idea | Gain | Risk |
|---|---|---|---|
| A | Leaf box-mass term: `heuristic::potentials` keeps only the best spot `boxes_hit / (d + 2)`; add boxes reachable within radius R (or top-k spots), weight `mass_weight`, so a rich area 8 cells away pulls earlier | earlier expansion to box-rich ground | medium: leaf cost (one more BFS-layer sum), double counting with the spot term; may pull us into crowded zones (deaths) |
| B | Worthless away bombs: compare the worth the search expects when placing (root stats / leaf) with the real `bomb_worth`; check shared credit (same-turn destruction credits every owner) and pending blasts at leaves | fewer wasted bombs, capacity free sooner | low to measure (replay only); the fix depends on what it finds |
| C | `quad.death`: v7 4p deaths 13% vs v6 3%; replay 4-alive solo self-seals like the 3p study, then try 3-4 | fewer 4p deaths | low; may cost boxes (more caution) |

Recommended first: B (diagnostic, cheap), then A.

## Steps
1. B: script over 4p logs (v6/v7), per our bomb: real worth vs `replay <log> <turn>` expectation; classify worthless ones
   (already targeted / shared credit / blocking or trap bombs).
2. A: config `mass_weight` + `mass_radius`, off by default (same decisions when off: 48 replay positions + arena identical).
3. A: arena quad, 3 seeds, values 0.1/0.2/0.4; GA `--profile quad --genes mass_weight,...` if a value leads.
4. Gauntlet `--only 4` (30 pairs) vs current base, then Legend if ahead.
5. C: as the 3p study (`analysis-261130-2001-three-player-losses.md`), then `quad.death` gauntlet.

Never edit src while a GA/arena run is in progress (it rebuilds from src): snapshot from a git worktree.

## Success
4p avg rank better on the gauntlet (B - A < 0 beyond one sd) and on Legend; 4p deaths not above v7's 13%.

## Result B (2026-11-30)
Script: scratchpad `worthless-bombs.py` (15 688 bombs, 268 4p games since v5; blast from `replay json` cells, where
`r`/`b` are boxes holding an item and `1`/`2` floor items). Per game, rounds 20-60:

| | bombs | worth > 0 | no box in blast | boxes already targeted (own / opp) |
|---|---|---|---|---|
| us | 11.0 | 5.6 (51%) | 3.7 (34%) | 1.1 / 0.6 |
| each opponent | 7.3 | 5.1 (70%) | 1.5 (20%) | 0.4 / 0.3 |

- "Chasing boxes others already target" is minor (0.6/game). The waste is bombs in empty space (3.7 vs 1.5) and
  re-bombing our own targets (1.1 vs 0.4).
- Waste does not separate outcomes: lost alive vs won, empty 4.1 vs 3.8, already targeted 1.7 vs 2.0. What differs is
  the worth of the good bombs: 6.9 vs 8.9 boxes. Losses come from too few productive spots, not from waste: points to A.
- The search prices an empty-space bomb slightly above the same move without it (80 v6/v7 positions, 5000 iterations:
  median +0.025, bomb better 67-76%). The premium stays with death=0,win=0, potential=0, item=0 or bomb_odds=1000, so it is
  not phantom kills, leaf potential, items or rollout bombing. Source unknown (blocking corridors with bombs in the
  simulation is the remaining guess). Fixing it is low value given the outcome data (`bomb_cost` 0.15 was even too).

Verdict: B closed. Next is A.

## Result A (2026-11-30)
Leaf box mass (`box_mass`: each box reachable within `mass_radius`, worth 1/(d+2), x contest) on branch feat/leaf-mass
(106f526, now deleted). Identical play when off. versions/v7/experiments/quad-mass:
- CodinGame gauntlet 30 pairs 4p, quad.mass=0.2 vs v7: B-A -0.10 +- 0.25 (10 / 11).
- Arena 4p sweep (logs/arena-quad-mass.txt): mass 0.1/0.2/0.4 and radius 6/16, means -0.08..+0.08, runs +-0.3: noise.

Verdict: dropped (user, 2026-11-30). The search at depth 15 likely sees those boxes already; the expansion gap is
elsewhere (opponent model, racing for contested boxes). Plan status: A and B closed, C (`quad.death`) open.

## Result C analysis (2026-12-01)
Script: scratchpad `solo4.py` (anatomy.jsonl, 557 4p games since 41830036; fatal turn from `replay <log> doom`).
- v7 (41856514) 4p: 46 games, win 46% (best since v1), avg pos 0.96, dead 13% = 6 games: 3 with 2 alive, 1 with 3,
  2 alone with 4 alive; 5 are same-round trades. v6's 3% (1/29) is the outlier; other submissions are 7-32%.
- Solo self-seals with 4 alive: 21 in 557 games (3.8%; 3p: 80 in 534). Share of fatal moves the search replays
  (5000 iterations, 3 seeds): v7 (quad death 2.0) 17%, death 3 14%, death 4 10%, death 6 8% (3p: 39% -> 7%).
- Upper bound of `quad.death`: fewer than 0.5% of 4p games change; a gauntlet (30 pairs, sd ~0.25) cannot see that.

Verdict: cheap death is not a 4p problem; C closed without a gauntlet (user, 2026-12-01). All options closed.

## Unresolved
- Correlation vs cause: maps where our zone is cut off may explain part of the losses (zone box counts at t0 not measured).
- Whether A also helps trio (3p shows the same away-box gap: 4.0 vs 7.1 per game).
