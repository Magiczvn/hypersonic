"""Summarises arena result files: per run, wins and deaths of A and B and the avg-rank gain of B
(positive = variant B ranks better than A).

usage: python scripts/arena-diff.py logs/arena-<name>.txt [...]
"""
import re
import sys

ROW = re.compile(r"([AB]): outright wins (\d+).*avg rank ([\d.]+).*boxes/seat ([\d.]+).*deaths/seat ([\d.]+)")

for path in sys.argv[1:]:
    run, a = None, None
    for line in open(path, encoding="utf-8"):
        if line.startswith("=="):
            run = line[3:].strip()
        m = ROW.match(line)
        if not m:
            continue
        if m[1] == "A":
            a = m
        else:
            gain = float(a[3]) - float(m[3])
            print(f"{run:55s} B wins {m[2]:>3} deaths {m[5]} | A wins {a[2]:>3} deaths {a[5]} | gain {gain:+.2f}")
