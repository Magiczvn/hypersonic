# 3p empty corner: who gets in, and when (plan option A)

Plan: plans/261201-0637-trio-empty-corner/plan.md. Data: 811 3p Legend battles (all logs/battles, v8 included).
Scripts (scratchpad): `corner-access.py` -> `corner-access.jsonl` (per player: turn the corner becomes reachable on
floor from the player's cell, `open`; turn the player first stands in it, `enter`; own-quadrant boxes left then; floor
distance every 5 turns), `doors.json` (per player at turn 0: fewest boxes to cross from spawn into the corner, 0-1 BFS).
Race = which adjacent player's bombs score more empty-corner boxes (`trio-zones.jsonl`).

## Timing (adjacent seat, medians)
| | corner open | enter | open -> enter | own boxes left at enter | floor dist t30 / t40 | never enters |
|---|---|---|---|---|---|---|
| opponent winners | 25 | 47 | 16-18 | 3 | 5 / 3 | 8% |
| us, race won | 22.5 | 44 | 16 | 2 | 4 / 3 | 0% |
| us, race lost | 32.5 | 61.5 | 27 | 1 | 7 / 6 | 40% |
| rival, when we lost | 25 | 46 | 16 | 3 | 4 / 3 | 0% |

Diagonal seat: our losses open at 35, enter at 64.5 and never enter in 56% (wins: 32.5 / 60 / 33%).
v8 alone (25 adjacent games): open 32.5, enter 49.5, gap 11.5 (rival 20 / 58); diagonal (9) enters in 2 games only.

Two things decide the race: when the way in opens (10 turns apart) and how long the player waits after that
(16 vs 27 turns). Winners leave home with ~3 boxes still there.

## The map decides most of the race
The two adjacent seats are not mirror images: the boxes between spawn and corner differ in 68% of games
(271 sampled; 0-4 boxes). Our race and game results against the rival, by door difference (ours - rival's):

| door diff | games | we win race | we win game | open lag us - rival (median) |
|---|---|---|---|---|
| -2 or less | 66 | 64% | 55% | -25 |
| -1 | 123 | 59% | 55% | -10 |
| 0 | 176 | 41% | 42% | 0 |
| +1 | 97 | 27% | 40% | +15 |
| +2 or more | 76 | 21% | 24% | +25 |

- With a longer way in we lose the race 3 times in 4; with a shorter one we win it ~60%. Equal doors: 41% won,
  so we are slightly behind on equal ground too.
- A door of +1 box costs 15 turns of opening: we do not dig toward the corner early when it is walled off.

## Why (search)
`heuristic::potentials` walks floor cells only; a box is a wall. Boxes behind the door are invisible to the leaf until
the door is destroyed, and a door box scores like any other box (1), though it unlocks ~11. Rollouts (depth 18,
bomb timer 8) see past one door only when bombing it, walking through and bombing again fit in the horizon.
The 4p box-mass trial counted boxes reachable within a radius (floor walk, as far as recorded), so it likely had the
same blind spot and says little about this.

## Implication for option B
Price access, not only spots: a leaf term for free-quadrant boxes reached through boxes (0-1 BFS, each box crossed
costs k steps or a factor), so a door box carries part of the corner's value. Off by default; trio first.
Test on the +1/+2 door games (173 of 538 adjacent games), where the gap is largest.

## Unresolved
- Door diff >= +1 still loses the race 73-79%: some of it may be unwinnable (rival opens first whatever we do).
- No replay counterfactual yet (needs the term in code); the mechanism is inferred from the code, not measured.
- Diagonal seat: no door to the free corner of its own; its route is through a rival's home (not covered here).
