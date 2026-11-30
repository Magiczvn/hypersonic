"""Section profile of the search on real v5 Legend positions, per player count.

Runs the profile build of `replay` (65 ms per position) on early/mid/late turns of v5 battles and
sums the cycles per section.
Build first: cargo build --release --features profile --target-dir target-profile --bin replay Also compares iterations with the normal build (probe overhead).
"""
import collections
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROF = str(ROOT / "target-profile/release/replay.exe")
PLAIN = str(ROOT / "target/release/replay.exe")
LOGS = sorted((ROOT / "logs/battles/41841564").glob("*.log"))


def run(exe, log, turn):
    return subprocess.run([exe, str(log), str(turn), "--ms", "65"], capture_output=True, text=True, cwd=ROOT).stdout


def players(log):
    out = run(PLAIN, log, 5)
    m = re.search(r"actually played: (.*)", out)
    return len(re.findall(r"\d:\S+", m.group(1))) if m else 0


picked = collections.defaultdict(list)
for log in LOGS:
    n = players(log)
    if n and len(picked[n]) < 3:
        picked[n].append(log)
    if all(len(picked[k]) == 3 for k in (2, 3, 4)):
        break

for n in (2, 3, 4):
    cyc = collections.Counter()
    calls = collections.Counter()
    its_prof = its_plain = 0
    for log in picked[n]:
        for turn in (15, 45, 80):
            out = run(PROF, log, turn)
            m = re.search(r"search for me \((\d+) iterations\)", out)
            if not m:
                continue
            its_prof += int(m.group(1))
            p = re.search(r"search for me \((\d+) iterations\)", run(PLAIN, log, turn))
            its_plain += int(p.group(1)) if p else 0
            for name, share, k, per in re.findall(r"^\s+(\w+)\s+([\d.]+)% +(\d+) +(\d+)", out, re.M):
                cyc[name] += int(k) * int(per)
                calls[name] += int(k)
    total = cyc["iterate_total"] or 1
    print(f"== {n}p ({', '.join(l.stem for l in picked[n])}; turns 15/45/80): iterations profile {its_prof}, plain {its_plain}")
    for name in sorted((k for k in cyc if k != "iterate_total"), key=lambda k: -cyc[k]):
        print(f"  {name:<17} {100 * cyc[name] / total:5.1f}%  {cyc[name] / max(calls[name], 1):8.0f} cycles/call  {calls[name] / max(its_prof, 1):6.1f} calls/iter")
    print(f"  {'unattributed':<17} {100 * (total - sum(v for k, v in cyc.items() if k != 'iterate_total')) / total:5.1f}%")
    print(f"  cycles/iteration {total / max(its_prof, 1):.0f}")
