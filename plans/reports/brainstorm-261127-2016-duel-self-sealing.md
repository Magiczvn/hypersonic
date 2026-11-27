# Why the bot seals itself in during duels — options (decision pending)

Data: the 16 duel deaths of v1 (41832260) plus game 929651452 (speedup build).
Tool: `replay <log> doom` (last turn with a way out; whether our move alone sealed us in, with the
opponent doing nothing; whether the opponent could still escape at that moment).

## Findings
1. **Every death (17/17) is self-sealing**: at the turn that lost the way out, our own move left no
   escape even if the opponent did nothing. The bot walks into certain death on purpose.
2. **It is a bet on a trade** (duel profile: `trade=true`, death penalties of a same-round double kill
   cancel). The bets split cleanly:
   | When we sealed ourselves, the opponent... | Deaths | Won |
   |---|---|---|
   | was doomed too (forced trade) | 11 | 9 (2 lost on fewer boxes) |
   | could still escape | 6 | 0 |
3. **The simulation over-rates the trade.** Game 929651452 turn 44, 20 000 iterations, value of the
   suicidal `up+bomb` vs the safe `right`: default 0.198 / 0.277; `death=10` 0.226 / 0.080 (a 3x death
   penalty makes the suicide look *better*: the simulated opponent dies with us most of the time);
   `trade=false` -0.286 / 0.083. The opponent in our simulation (a shallow tree, then a random rollout)
   walks into our blasts far more often than the real one.
4. In the 2 forced trades that lost, we had fewer boxes and could still have survived: surviving next
   to a doomed opponent always wins, trading never does better.
5. Separate issue (929599238 t58): `down` had a much better mean (-0.03 vs -0.80) but slightly fewer
   visits than `down+bomb`, and the move is chosen by visits.

## Options
| | Idea | Expected effect | Risk | Cost |
|---|---|---|---|---|
| A | Root veto in duels: drop a root action after which we cannot escape even if the opponent does nothing, when another action can | Stops all 17 self-seals (the 6 lost bets and the 2 lost trades) | Loses trades that needed our sealing bomb to kill the opponent; the 9 won trades were ahead on boxes, so surviving should usually still win | small (an escape search at the root, ~0.1 ms) |
| B | Like A, but allow the sealing move when the opponent is doomed after it and we have at least as many boxes | Stops the 6 bets and the 2 lost trades, keeps forced winning trades | Needs an opponent escape check that ignores our future moves: may judge "doomed" wrongly | medium |
| C | `duel.trade=false` (a parameter, no code) | Trades stop looking free; t44 picks a safe move | Drops every trade; Legend once showed risk-taking wins duels (43% -> 68% with death 3.3) | none to try |
| D | Stronger opponent model in the simulation (e.g. the opponent's rollout never steps into a blast it could avoid, or bombs less) | Fixes the root cause (over-rated trades) everywhere | Changes every evaluation; earlier rollout changes (`fresh_odds`) lost | medium, broad |
| E | Final move by mean value among actions close in visits | Fixes 929599238-like cases | A low-visit action with a lucky mean may get picked | small |

Each option would be checked the same way before submitting: the 17 deaths and t44 with the replay
tool, arena 2p/4p on 3 seeds (120 games each), then Legend win/death rates per player count.

## Unresolved
- Whether the won trades relied on our sealing bomb to kill the opponent (decides A vs B).
