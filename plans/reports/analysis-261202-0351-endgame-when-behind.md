# Endgame when behind on boxes (phase 3)

Plan: plans/261201-1331-ga-quad-bomb-premium-endgame/phase-03-endgame-when-behind.md.
Data: 454 Legend games of v8, v9, quad-ga, v10 (41860970, 41865068, 41868008, 41869569). Scratchpad
`endgame-window.py`: the first round where, with us alive, boxes left < our gap to a living player ahead ("behind")
or < our lead over every living rival ("ahead"). From then on only deaths can change our place.

## Windows
| | games | lost alive | behind: games / start / rounds left | behind: kills in window / place improved / won | ahead: games / won |
|---|---|---|---|---|---|
| 2p | 163 | 38% | 58 (36%) / r89 / 32 | 0 / 0 / 0 | 22 / 22 |
| 3p | 142 | 38% | 54 (38%) / r70 / 29 | 3 games / 2 / 1 | 38 / 37 |
| 4p | 149 | 53% | 80 (54%) / r57 / 27 | 8 games / 12 / 1 | 30 / 29 |

Median gap 3-4 boxes, 1-2 boxes left. Nearly every lost-alive game is decided ~30 rounds before the end.
Ahead windows are safe: 88 of 90 won. "Protect the lead" (option b of the plan) has nothing to fix.

## What we do in a behind window (per round, scratchpad inline check)
| | distance to the leader | our bombs | rivals' bombs (all) | we stay |
|---|---|---|---|---|
| 2p behind | 9.4 | 0.16 | 0.09 | 20% |
| 2p ahead | 6.3 | 0.37 | 0.15 | 11% |
| 3p behind | 8.9 | 0.18 | 0.17 | 18% |
| 4p behind | 9.3 | 0.18 | 0.20 | 22% |

Backwards: behind, we keep half a map away and bomb half as often as when ahead.

Replay of 4 random 2p behind positions (v10, mid-window, 20 000 iterations): root means within ~0.05 of each other
(e.g. left 0.010, down 0.008, stay 0.001): the search sees no kill line, so nothing pulls us toward the leader, and
every approach costs `death` (1.746) in the simulated lines where the leader catches us.

## Why
- The reward counts boxes earned inside the search, not the frozen deficit: behind or not, a kill is worth death
  (+ win) and our death costs the same. With a best-responding opponent model no kill shows within depth 14, so the
  cheapest line is to keep away.
- When the game is lost on boxes, our death costs nothing real (we finish below the leader either way, 2p: lost).

## Options
- (a) Behind and decided at the root: our death and mutual penalties 0 (the leader's stay). Removes the reason to
  hide; adds no reason to attack. Cheap (root check + config key), likely small alone.
- (b) (a) plus a leaf pressure term in that state only: e.g. minus the leader's distance to us, or the leader's
  safe reachable cells. Gives a direction; a new heuristic to tune (arena self-play: opponents share our escape
  logic, so the arena may under-read it; Legend is the real test).
- (c) Nothing: Legend leaders bomb little (0.09/round in 2p) and stay safe; kills in open endgames may be rare.
  Upper bound: 36% / 38% / 54% of games enter a behind window, 0 / 1 / 1 are won today.

## Unresolved
- How often Legend bots die when pressed in an open endgame: unknown until tried (no data with an aggressive us).
- 2p "ahead" windows show our death in 9 of 22 games yet all 22 won: likely deaths in the last round (same-round
  trades at the end); not checked.
