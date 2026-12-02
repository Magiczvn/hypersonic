# Phase 4: validation

## Context
- Arena: self-play vs v10 config on the same build; 6 threads max; no src edits while it runs.
- Legend metrics per player count: win share, avg rank, deaths (scripts used for v8-v10 reads).

## Overview
Priority high, status pending. The user decides each step past the arena.

## Steps
1. Arena `--a crowd.beam=true` vs `--b fearless=...` v10 spec, 3p and 4p, fresh seeds, ms mode (65 ms, so the
   beam's time split is real); report avg rank diff, deaths per seat, boxes per seat.
2. If ahead or mixed: sweep 2-3 knobs only (width 300/500/800, opp ms 3/5/8) on the same seeds.
3. Gauntlet vs v9..v2 3p/4p.
4. On the user's OK: versions/v10/experiments/beam-crowd/ snapshot, submit, read at 100%.

## Arena (2026-12-02, logs/arena-beam.txt)
B = `crowd.beam=true`, A = current default (endgame-press, 41874006), `--ms 65`, 6 threads, 60 games per run.

| run | B avg rank | A avg rank | gain | B wins | A wins | deaths/seat B / A | boxes/seat B / A |
|---|---|---|---|---|---|---|---|
| 3p 901 | 1.59 | 2.30 | +0.71 | 40 | 14 | 0.51 / 0.64 | 16.4 / 13.3 |
| 3p 902 | 1.68 | 2.13 | +0.45 | 37 | 17 | 0.51 / 0.62 | 15.7 / 13.5 |
| 3p 903 | 1.69 | 2.24 | +0.55 | 41 | 16 | 0.53 / 0.69 | 17.8 / 14.9 |
| 4p 901 | 2.09 | 2.62 | +0.53 | 30 | 18 | 0.41 / 0.47 | 13.2 / 12.2 |
| 4p 902 | 2.01 | 2.70 | +0.69 | 39 | 13 | 0.30 / 0.47 | 12.9 / 11.5 |
| 4p 903 | 2.03 | 2.61 | +0.58 | 34 | 11 | 0.46 / 0.50 | 14.0 / 12.9 |

All 6 runs ahead by +0.45..+0.71 (past tuning wins were +0.1..+0.2), fewer deaths and more boxes everywhere.
Self-play caveat stands; no knob sweep needed before a Legend read.
Note: 41874006 (endgame-press) finished at 340 / 822 (v10: 307-310), so the A side here is not v10.

## Ablation: evaluation or algorithm? (logs/arena-beam-ablation.txt)
Key `beam_leaf` (11c5fb0): Smitsimax scored by the beam evaluation (own value of the last state, dead = boxes since
root - profile death value, no survivability check). 60 games per run, `--ms 65`, 6 threads.

| run | B | A | gain (B) | wins B / A | boxes/seat B / A | deaths/seat B / A |
|---|---|---|---|---|---|---|
| eval 3p 911 | Smitsimax + beam eval | Smitsimax (v10) | -1.05 | 5 / 52 | 10.8 / 22.1 | 0.04 / 0.13 |
| eval 4p 911 | | | -1.33 | 4 / 49 | 8.7 / 16.7 | 0.06 / 0.16 |
| eval 3p 912 | | | -1.04 | 4 / 55 | 10.0 / 22.2 | 0.01 / 0.14 |
| eval 4p 912 | | | -1.59 | 2 / 51 | 8.3 / 16.8 | 0.04 / 0.09 |
| algo 3p 911 | beam | Smitsimax + beam eval | +1.31 | 56 / 1 | 23.9 / 9.7 | 0.03 / 0.02 |
| algo 4p 911 | | | +1.91 | 54 / 0 | 17.6 / 7.9 | 0.01 / 0.01 |
| algo 3p 912 | | | +1.31 | 59 / 0 | 23.4 / 9.6 | 0.02 / 0.06 |
| algo 4p 912 | | | +1.95 | 52 / 0 | 17.5 / 7.6 | 0.02 / 0.06 |

The gain is the search, not the evaluation: inside Smitsimax the beam evaluation halves the boxes (random rollouts
to depth 15 and an undiscounted state value give no urgency to bomb), while the beam with the same evaluation wins
almost every game. Not separated yet: beam alone vs opponent prediction vs root mask (`beam_opp_ms=0`,
`beam_kill_cap=0`).

## Beam in every profile (logs/arena-beam-duel.txt)
B = `beam=true` (duel too), A = crowd beam only. `--ms 65`, 6 threads.

| run | gain (B) | wins B / A | boxes/seat B / A | deaths/seat B / A |
|---|---|---|---|---|
| 2p 921 (100 games) | +0.76 | 86 / 10 | 26.9 / 20.8 | 0.13 / 0.15 |
| 2p 922 (100) | +0.75 | 85 / 10 | 26.5 / 20.7 | 0.13 / 0.15 |
| 2p 923 (100) | +0.74 | 84 / 10 | 25.5 / 20.5 | 0.09 / 0.14 |
| 3p 921 (60) | -0.01 | 25 / 28 | 19.1 / 18.5 | 0.02 / 0.09 |
| 4p 921 (60) | +0.04 | 21 / 20 | 14.5 / 14.3 | 0.04 / 0.06 |

Default since then: beam in every profile (versions/v10/experiments/beam-all). The 2p worry (no kill or win term
in the beam evaluation, Legend duels won by risk) did not show in self-play.

## Todo
- [x] arena 3p/4p
- [x] ablation evaluation vs algorithm
- [x] beam in every profile: arena
- [ ] knob sweep (if warranted)
- [ ] gauntlet
- [ ] Legend (user decides)

## Success
Arena ahead on both 3p and 4p without more deaths; Legend 3p/4p at least v10's.

## Risks
- Self-play arena shares our eval and escapes: a beam may beat Smitsimax there and not on Legend (seen before with
  seal_veto). Legend is the real test.
- Paper eval untuned for our bots: a loss here may be the weights, not the planner; then the next step is a GA on
  `beam_*` keys (out of scope here).

## Security
Never print or commit the CodinGame token.

## Next
Duel beam or GA of beam weights, depending on the Legend read.
