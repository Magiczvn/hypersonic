# v1 duel deaths (submission 41832260, 35 two-player battles)

Tools: `python scripts/duel-deaths.py logs/battles/41832260` (death cause per game, from
`replay <log> timeline` death lines) and `replay <log> doom` (last turn with a way out, given the
opponent's real moves and no more bombs from us).

## Classification (16 deaths)
| Kind | Deaths | Won |
|---|---|---|
| Died with the opponent (lives traded), more boxes | 9 | 9 |
| Died with the opponent, fewer boxes | 2 | 0 |
| Died alone, own bombs in the blast that hit us | 5 | 0 |

- Trades work as designed (`trade` + `mutual`): 9 of 11 won on boxes.
- Every lone death was a loss while level or ahead on boxes (0 to +7): surviving would have won.
- The blast that hit us was always ours (in 1 case ours and theirs): self-traps, usually a column of
  our own bombs and a dead end (929599238: bombs (4,0) (4,1) (4,2) (4,4), we end in (4,5)).

## Why: too few iterations at the real budget
The losing move is a bomb drop 2-8 turns before the death. Rerun at 20 000 iterations, the search picks
the same move without the bomb; at the logged budget (5-9k iterations) it mostly picks the bomb:

| Game, turn | Real move | 20 000 iterations | 12 seeds at the real budget |
|---|---|---|---|
| 929599238 t58 (6 048 it.) | down+bomb | down (+0.32 vs -0.74) | down+bomb 10, down 2 |
| 929620225 t93 (5 184 it.) | up+bomb | up (+0.07 vs -0.19) | up 7, up+bomb 3, stay+bomb 2 |
| 929637076 t54 (8 640 it.) | down+bomb | — | down 9, down+bomb 3 |
| 929609868 t74 (4 928 it.) | right+bomb | up (all moves within 0.04) | 4 different moves |
| 929638416 t84 (8 384 it.) | right+bomb | — | right+bomb 12 (a real misjudgement) |

Duel iterations per turn: median 6-10k, minimum 2-4k. With 10 actions per tree that is too few to tell a
fatal bomb from a safe step a few turns deep.

## Directions
1. More iterations for the same 75 ms: `State` owns two `Vec`s, so every iteration clones with two heap
   allocations; fixed arrays (bombs, doomed boxes) would cut that. Measure iterations per second first.
2. Final move choice: most visits; a bomb variant wins when visits are close. A bomb drop that the
   search has not separated from the same step without bomb could defer to the no-bomb move.

## Unresolved
- Two rows show 50 000+ logged iterations at the doom turn; the per-turn `iters=` lines may not map
  1:1 to turns in those logs. Those two (929636450, 929619633) are left out of the budget table.
