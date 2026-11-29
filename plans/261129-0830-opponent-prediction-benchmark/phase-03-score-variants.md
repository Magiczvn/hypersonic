# Phase 03: Score opponent-model variants

## Overview
Priority medium. Compare config variants on the same samples; keep only what beats the baseline
by more than the phase-02 spread.

## Variants (all via `--cfg`, both profiles unless noted)
| Variant | Spec | Why |
|---|---|---|
| greedy box-seeking opponents | `rollout_boxes=true,box_who=1` | real bots race for boxes; self-play said -0.50 in 4p, which says nothing about real opponents |
| same, softer | `rollout_boxes=true,box_who=1,box_odds=4` / `box_share=2` | tuning knobs never tried |
| exploration | `ucb=0.4`, `ucb=1.0` | sharper vs flatter opponent distributions |
| rollout bombing | `bomb_odds=5`, `bomb_odds=20` | opponents' bomb rate in rollouts |
| no escape rollouts | `rollout_escape=false` | v3 change, judged on self-play only |

Note: `--cfg` changes our tree too; the score only reads opponent trees, but they react to ours.
Per-seat configs (opponents only) need code: do it only if a variant shows a clear signal.

## Steps
1. Run each variant on the phase-02 folders and seeds.
2. Table: variant vs baseline delta log-p / top-1 per player count, with spread.
3. Pick at most one candidate; write results to the experiment `info.txt`.

## Success criteria
- A variant with delta log-p above the spread in 3p/4p (where v5 is weakest), or a clear "none".

## Risks
- Better prediction may not mean better play (our own tree changed too): phase 04 decides.
