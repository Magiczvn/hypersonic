# Mid game: where Legend games are lost

Date: 2026-11-30. Data: 433 Legend battles of 41841564, 41853193 (v5), 41850798 (depth 15),
41848501 (crowd seal_veto); `replay <log> timeline` (every 10 turns) + battles.json.
Opening (turns 0-20) decides little (scripts/opening-stats.py, 1 855 games): the box gap at
turn 10/20 barely predicts the final position; from turn 30 on it does.

## Outcome classes, box gap to the best opponent (ours minus theirs)
| | class | games | gap@20 | gap@40 | gap@60 | gap@end | our fresh boxes/bomb |
|---|---|---|---|---|---|---|---|
| 2p | won | 80 | +0.3 | 0.0 | +0.8 | +2.6 | 0.80 |
| 2p | lost alive | 48 | +0.3 | -1.5 | -3.0 | -6.0 | 0.57 |
| 3p | won | 58 | +0.1 | -0.5 | +1.2 | +2.7 | 0.66 |
| 3p | lost alive | 56 | 0.0 | -1.8 | -3.5 | -5.5 | 0.51 |
| 3p | lost dead | 29 | 0.0 | -1.6 | -3.5 | -6.7 | 1.03 |
| 4p | won | 46 | +0.3 | 0.0 | +0.2 | +1.6 | 0.60 |
| 4p | lost alive | 80 | -0.2 | -1.8 | -3.1 | -3.7 | 0.54 |
(death detection from the timeline's deaths line is rough: few "lost dead" in 2p/4p.)

"Lost alive" is the largest losing class at every player count: we survive and lose the box
race, which opens between turns 20 and 40 (-1.5..-1.8) and keeps growing to turn 60.

## Us vs opponents (all games, per player)
| | placed bombs | fresh boxes/bomb | bombs with no fresh box | all bombs out (rounds) | in a blast | range+cap @50 | boxes 20-40 |
|---|---|---|---|---|---|---|---|
| 2p me / opp | 29.7 / 18.4 | 0.74 / 1.22 | 48% / 23% | 42% / 32% | 41% / 33% | 9.3 / 8.4 | 4.7 / 5.6 |
| 3p | 25.0 / 16.3 | 0.68 / 1.06 | 53% / 28% | 46% / 32% | 40% / 34% | 8.8 / 8.6 | 4.5 / 5.2 |
| 4p | 20.9 / 12.7 | 0.63 / 1.08 | 56% / 29% | 49% / 34% | 38% / 32% | 9.2 / 8.5 | 4.6 / 4.9 |

We bomb ~60% more often, half of our bombs hit no fresh box, our capacity is fully out
10-15 points more often, and we stand in blasts more. Items are not the gap (we have more).

## Hypotheses
1. Wasted bombs tie up capacity in the race (box/bomb 0.6-0.7 vs 1.1). Penalties were tried and
   lost the arena: bomb_cost 0.15/0.3 (v4, 16 of 18 runs worse), waste / waste_last (v1). But
   the arena is self-play: both sides waste alike, so it cannot show a gain against opponents
   that do not. Depth 15 also won the arena and not Legend: the arena misjudges in both ways.
2. Leaf potential = one best spot, boxes/(d+2): no value for a free bomb, for several spots
   (capacity > 1), or for heading to box-rich areas beyond reach; mid game boxes get far.
3. Contested boxes in crowds: `contest` is duel-only; in 3p/4p we may race for spots others get first.
4. 3p deaths (lost dead 29 of 143): mostly self-sealing (seal_veto halved them, rank flat).

## Recommendation
First fix the judge: a Legend gauntlet through CodinGame test games (600 per day) against
fixed real opponents (agent ids around our rank), same seeds for both variants, 100+ games per
variant. Then re-test the cheap levers there: bomb_cost/waste_last (code in git: cd80fa3),
capacity-aware potential, crowd contest.

## Unresolved
- Death detection per game needs `replay doom` (rough here).
- Whether test games against fixed agents track the Legend ranking (check v5 vs depth 15 there).
