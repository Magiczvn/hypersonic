# Why we lose 4-player games

Data: same 1691 Legend battles as `analysis-261130-2001-three-player-losses.md` (557 4p); `replay timeline|doom|json`.
Zone = nearest spawn corner of a bomb's cell; "worth" = boxes a bomb adds for its owner once every bomb has gone off.

## Nature of 4p (vs 3p)

- 4 spawns (0,0) (12,10) (12,0) (0,10): symmetric, every seat wins ~25% of games for all players (3p: seat 0 50%, seat 1 34%, seat 2 24%,
  because the empty corner (0,10) is 10 cells from seat 0, 12 from seat 1, and seat 2 sits between both). Our 4p win by seat: 37-43%, flat.
- Shorter games (median 87 rounds vs 99 in 3p), fewer boxes each: almost nothing is gained after round 60.
- Outcome: win 40%, **lost alive 46%**, dead 14%. Lost-alive margins are small: median 3 boxes, 43% within 2.
- Deaths are a smaller issue than in 3p: alone with 4 alive 6% of games (3p: alone with 3 alive 15%).
  v7 deaths 13% vs v6 3% (contest 0.75 more aggressive): to watch.

## Where the box gap opens

Boxes gained per window, lost-alive games, us vs the winner: t0-20 +0.31, **t20-40 -1.33, t40-60 -1.67**, t60-80 -0.49.
In wins the same windows are +0.25 / +0.72 for us. Items are not it (cap/range on par or slightly ahead at t30/t45).

Home/away split (bomb worth, rounds 20-60):

| | us home | us away | rival home | rival away |
|---|---|---|---|---|
| lost alive (257) | 5.2 | **1.7** | 6.0 | **3.5** |
| won (222) | 5.6 | 3.2 | 5.2 | 2.5 |

Others take 3.0 boxes/game from our zone in losses (2.2 in wins). v6+v7 subset: same pattern.
=> games are decided by mid-game expansion: the winner takes the contested and other zones' boxes, we stay home.

## Our bombs (4p, per game)

| rounds | where | us: bombs / worthless / worth per bomb | each opponent |
|---|---|---|---|
| <20 | home | 3.0 / 5% / 1.43 | 2.5 / 1% / 1.58 |
| 20-60 | home | 6.9 / 45% / 0.78 | 4.4 / 24% / 1.11 |
| 20-60 | away | 4.2 / **60%** / 0.54 | 2.7 / 37% / 0.85 |
| 60+ | all | 6.4 / 87% / 0.16 | 2.9 / 75% / 0.30 |

We do go away, but many away bombs add nothing. (Not mostly "boxes already targeted": see the B result in
plans/261130-2028-four-player-expansion/plan.md — most worthless bombs have no box in their blast at all.)
Waste also ties up capacity and time in blasts (41% of rounds vs 30%).
(`bomb_cost` 0.15 was even on the gauntlet, so waste alone is not the lever.)

## Hypotheses (to test)

1. Leaf potential is myopic: `potentials()` keeps only the single best spot, `boxes_hit / (d + 2)`. A rich area 8 cells away
   scores like one box next door, so the bot grinds thin home spots instead of moving early to box-rich ground.
   Test: a box-mass term (e.g. top-k spots, or boxes within radius R of reachable cells) in quad/trio, arena + gauntlet `--only 4`.
2. ~~Away bombs chase boxes already targeted~~: checked (plan option B), mostly false; waste does not separate wins from losses.
3. quad.death: v7 4p deaths 13% (v6 3%); the 3p fix (`trio.death=6`, 41858690) does not cover 4 alive.

## Unresolved

- Correlation vs cause for expansion: losses may also be maps where our zone is cut off by walls/boxes; zone box counts at t0 not measured.
- Timeline rows are every 10 rounds: window boundaries are approximate.
