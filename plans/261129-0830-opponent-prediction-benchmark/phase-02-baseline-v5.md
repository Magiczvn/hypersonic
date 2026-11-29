# Phase 02: Baseline v5 and noise

## Overview
Priority high. Numbers for the current bot (src = v5 bot modules) on real opponents, and how much
they move between runs, before any variant is judged.

## Steps
1. `replay logs/battles/41841564 predict` (v5 games) and `logs/battles/41839337` (v4 games: same
   opponents pool, different our-bot behaviour; tests generalisation).
2. Repeat with `--seed 2` (and `--every 3` offset if added) to get run-to-run spread per player count.
3. Optional: `--iters 4000 / 16000` to see if prediction quality depends on budget (tells whether
   more think time would help the opponent model).
4. Record in `versions/v5/experiments/opponent-model/info.txt` (new experiment folder): command,
   table, spread. Logs in `logs/predict-*.txt`.

## Success criteria
- Baseline log-p and top-1 per player count, with spread; model clearly beats the uniform reference
  (if not: the opponent model itself is the problem, a strong finding).

## Risks
- If spread is as large as plausible variant effects: raise samples (`--every 1`, more folders).
