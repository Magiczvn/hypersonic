"""Search speed on real positions: iterations reached in a fixed wall-clock budget.

usage: python scripts/search-speed.py [--ms 75] [--runs 5] [--exe target/release/replay.exe]
Run from the repo root, on an otherwise idle machine. Prints the median iterations per position
and their total, so two builds can be compared (`--exe` another replay binary).
"""
import argparse
import pathlib
import re
import statistics
import subprocess

# 2-player and 4-player positions from real games (early, middle, late).
POSITIONS = [
    ("logs/battles/41832260/929599238.log", 20), ("logs/battles/41832260/929599238.log", 58),
    ("logs/battles/41832260/929620225.log", 93), ("logs/battles/41832260/929637076.log", 54),
    ("logs/929576667.log", 10), ("logs/929576667.log", 34), ("logs/games/929574728.log", 60),
]


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--ms", type=int, default=75)
    p.add_argument("--runs", type=int, default=5)
    p.add_argument("--exe", default="target/release/replay.exe")
    args = p.parse_args()
    exe = str(pathlib.Path(args.exe).resolve())
    total = 0
    for log, turn in POSITIONS:
        its = []
        for _ in range(args.runs):
            out = subprocess.run([exe, log, str(turn), "--ms", str(args.ms)], capture_output=True, text=True).stdout
            its.append(int(re.search(r"search for me \((\d+) iterations\)", out).group(1)))
        med = int(statistics.median(its))
        total += med
        print(f"{pathlib.Path(log).stem} turn {turn:>3}: {med:>6} iterations (runs {min(its)}..{max(its)})")
    print(f"total {total} iterations in {len(POSITIONS)} x {args.ms} ms")


if __name__ == "__main__":
    main()
