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

## Todo
- [x] arena 3p/4p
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
