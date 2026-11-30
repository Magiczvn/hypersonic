# Why we lose 3-player games

Data: 1691 Legend battles (submissions 41830036..41856514; 600 2p, 534 3p, 557 4p), `replay <log> timeline|doom`.
Script: scratchpad `loss-anatomy.py` (per-game boxes/items/bombs/deaths with killer).

## Outcome mix

| | win | lost alive (boxes) | lost dead |
|---|---|---|---|
| 2p | 57% | 37% | 6% |
| 3p | 38% | 39% | **23%** |
| 4p | 40% | 46% | 14% |

Box share is above fair in every count (3p: 0.346 vs 0.333), but the best opponent leads us from turn ~40 (3p: -0.8 at t40, -1.6 at t90).

## Deaths: 3p-specific pattern

- 89% of our 3p deaths are **self-sealed** (no way out even if opponents stand still); 2p 95%, 4p 78%.
- 2p: 85% of our deaths are same-round trades (duel `trade`/`mutual` handle them).
- 3p: **80/534 games (15%) we die alone with 3 alive -> last place 79/80**, median round 53, slightly behind (-0.9 boxes).
  4p, same pattern (4 alive, alone): 32/557 (6%).
- 3p trades with one opponent (44 games) gift the third player: final rank 1 in 29, win only 6.

## Cause: death is cheap in the crowd profile

Replay of the 64 solo 3p self-seals at the move that sealed us (5000 iterations, 3 seeds, current code):

| config | replays the fatal move |
|---|---|
| v7 (crowd death 2.0) | 39% |
| crowd.death=4 | 14% |
| crowd.death=6 | 7% |
| crowd.death=10 | 3% |
| crowd.pick_share=0.5 | 41% |
| pick_share 0.5 + death 4 | 12% |

Example 929533263 t47: at death 2 the fatal `down` averages +0.19 (sees the death, prices it at ~2 boxes); at death 10 it is -0.63 and never picked.
Root choice by visits lags the mean (19396 visits / 0.19 vs 10517 / 0.58), but pick_share does not fix the deaths.

Why 3p is hurt most: dying alone with 3 alive is last place (rank cost 2 of 2), yet the reward prices it at 2 boxes (~1.6 boxes at box_slope 1.25). The GA picked death 2.0 on 3p+4p self-play, where opponents share the same cheap death; Legend opponents rarely die (3p: opp deaths mostly caused by us).

## Other (not 3p-specific)

- Bombs: we place ~50% more than opponents, half reach no fresh box (51% vs 27%), fresh boxes per bomb 0.70 vs 1.09; we stand in a blast 43% of rounds vs 32%.

## Next

- GA trio (running) has `death` in its space: check where it lands.
- Direct test: `trio.death=4` / `6` gauntlet `--only 3` (CodinGame quota, no local CPU).

## Unresolved

- Cost of a higher death value on box race (more cautious = fewer boxes?) — only Legend/gauntlet tells.
- Logs span many versions; the 64 positions are replayed with v7 code, so 39% is v7's own replay rate, not the historical one.
