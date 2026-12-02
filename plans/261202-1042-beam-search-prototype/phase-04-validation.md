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

## Todo
- [ ] arena 3p/4p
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
