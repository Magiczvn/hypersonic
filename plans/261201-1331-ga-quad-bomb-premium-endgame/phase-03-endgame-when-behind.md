# Phase 3: endgame when behind on boxes

## Context
- Rule (docs/bot-strategy.md, section 1): the game ends at round 200, or 20 rounds after the last box, or after 20
  rounds with no change; everyone alive is then ranked by boxes. The last one standing wins.
- plans/reports/analysis-261130-2001-three-player-losses.md: lost alive 2p 37%, 3p 39%, 4p 46% of games
  (4p: median gap 3 boxes).
- Code: src/reward.rs (`rewards`: own score minus the others' mean; `win_value` for the last one standing;
  `play_on`), src/search_profiles.rs (`duel_no_boxes`: no box left -> duel profile).

## Overview
Priority medium, status pending. Analysis first; code only if the logs show room.

## Key insights
- With no box left the box difference is frozen: behind, only a kill changes the result, and there are 20 rounds;
  ahead, only survival matters. The reward has no term for "the ranking is decided unless someone dies".
- The window may open earlier: boxes left < our deficit means the game is lost on boxes already.
- `trap-check` (v1) and the seal vetoes were about our own safety and were too cautious; this is the opposite case
  (risk is cheap when the game is lost anyway).

## Requirements
- Measure before building: how often we are behind when the game becomes box-decided, how many rounds are left,
  how often a kill happens in that window (us and opponents), what we do then (bombs placed, distance to the leader).

## Architecture (if go)
At a leaf / terminal of a box-decided position, reward by final ranking instead of box difference: for the player
behind, death costs nothing extra and an opponent's death is worth the rank gained; for the leader, death costs the
rank lost. One config weight, 0 = off. Uses `scored`, alive flags and boxes left: no new state.

## Related files
- Create: scratchpad script (replay json: boxes left, scores, deaths per round).
- Modify (worktree, if go): src/reward.rs, src/search_config.rs (key), tests.

## Steps
1. Script over all logs: per game, the round the result becomes box-decided (boxes left < gap to the player ahead,
   or no box), our place then, rounds left, final outcome, kills in the window.
2. Table per player count: share of games entering the window behind / ahead; outcome changes inside it (who killed
   whom); our deaths while ahead.
3. Replay a sample of "behind" windows: does the search see any kill line (root stats of bombing moves)?
4. Report + options: (a) rank-based reward in decided positions, (b) only "protect the lead", (c) nothing.
5. If go: implement off by default, off-equals-base, arena per player count, gauntlet, Legend.

## Todo
- [x] window script and tables
- [x] replay sample
- [x] report + options: plans/reports/analysis-261202-0351-endgame-when-behind.md
- [x] (go, option b) implementation and tests: `fearless` (bool) and `press` (f32) keys, gate `reward::Chase`
  (locked last: every living rival leads by more than the boxes left; target = nearest rival). Off = base
  (replay identical on 3 turns). Branch feat/endgame-press, 2162634.
- [x] arena sweep (logs/arena-press.txt): noise everywhere (-0.014 overall), more deaths, see report
- [ ] gauntlet, Legend

## Success
Analysis: sizes of the "behind" and "ahead" windows and the upper bound of games that could flip. Code (if go):
fewer lost-alive games on Legend without more deaths while ahead.

## Risks
- Kills against Legend bots are rare (3p: opponents die mostly by our bombs, but seldom): the bound may be small.
- More aggression = more self-seals: gate on "behind and decided" only.
- The arena (self-play) may not show it: opponents there share our escape skills.

## Security
None.

## Next
Depends on phase 1 if the duel profile changes (it plays the no-box endgame).
