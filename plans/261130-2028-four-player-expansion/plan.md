---
status: pending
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

## Unresolved
- Correlation vs cause: maps where our zone is cut off may explain part of the losses (zone box counts at t0 not measured).
- Whether A also helps trio (3p shows the same away-box gap: 4.0 vs 7.1 per game).
