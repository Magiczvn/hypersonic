# 3 players: where the top bots score boxes

Data: 743 3p Legend battles (all logs/battles), every placed bomb with its credited worth (`replay json`), zone of the
bomb cell relative to its owner. Zones: own home quadrant, the empty corner (no spawn in 3p), an opponent's home
quadrant, the middle cross (x = 6 or y = 5). Map quadrants hold ~11 boxes each, the cross ~5.
Script: scratchpad `trio-zones.py` -> `trio-zones.jsonl` (one line per player per game).

## Seat decides most: the empty corner
Two players are adjacent to the empty corner, one is diagonal to it.

| seat | winner share | our win rate |
|---|---|---|
| adjacent to empty corner (2 seats) | 80% (40% each) | 44% (492 games) |
| diagonal (1 seat) | 20% | 27% (251 games) |

Empty-corner boxes taken per game by final position: 1st 3.8, 2nd 2.1, 3rd 1.0.

## Boxes scored per zone (mean per game)
Empty corner adjacent to the player:

| | own | empty | opp homes | mid | empty t30-60 | reaches empty | first scoring bomb there |
|---|---|---|---|---|---|---|---|
| opponent winner | 11.1 | **4.2** | 1.4 | 2.3 | 2.1 | 86% | t47 |
| us, won | 11.0 | 4.0 | 1.5 | 2.1 | 2.0 | 84% | t48 |
| us, 2nd | 10.4 | 2.1 | 1.4 | 1.4 | 1.1 | 58% | t55 |
| us, 3rd | 10.0 | 1.0 | 1.1 | 1.2 | 0.5 | 35% | t50 |

Diagonal to the empty corner: winners score in opponent homes (3.5) and the empty corner (2.9), arriving ~t57.
Our wins look the same (3.5 / 2.3).

- Own zone is nearly flat across outcomes (10-11): the game is decided outside it.
- The window is rounds 30-60: the winner takes 2.1 empty-corner boxes there vs 1.0 for a 2nd place.

## The race with the other adjacent player (492 games where we are adjacent)
- We take more of the empty corner in 43%, less in 46%, tie 10%: an even race, not a lead.
- Win rate: 70% when we win that race, 20% when we lose it.
- Means: us 2.66, them 2.91 (by t60: 1.48 vs 1.63). First scoring bomb there: median t53 both, earlier in 50%.
- v7 (41856514, 15 games): 2.33 vs 3.73, win 20%; v6 (41854684, 25 games): 4.0 vs 2.72. Small samples.

## Implications
- Our search has no notion of the empty corner; it is just boxes at distance. The winner's edge is arriving
  ~t45 and committing there. Candidates: a leaf bonus for boxes in the unclaimed quadrant (trio only), or a contest
  weight that counts the empty corner's boxes as contested by the other adjacent player (race pricing).
- A box-mass leaf term (4p plan, option A) did nothing in 4p, where no corner is empty; the 3p empty corner is a
  different case (11 free boxes, one rival).

## Unresolved
- Correlation vs cause: losing the race may follow from a weaker own zone opening, not from target choice.
- Whether the opponent model (rollouts) predicts the rival's arrival in the empty corner.
