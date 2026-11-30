"""Section profile of the search on real v5 Legend positions, per player count.

Build first: cargo build --release --features profile --target-dir target-profile --bin replay
Runs the profile build of `replay` (65 ms per position) on turns 15/45/80 of 3 v5 battles per
player count and sums the net cycles per section (probe cost subtracted by `search_probe`).
Also gives the plain build's iterations on the same positions (probe overhead).
"""
import collections
import pathlib
import re
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
PROF = str(ROOT / "target-profile/release/replay.exe")
PLAIN = str(ROOT / "target/release/replay.exe")
LOGS = sorted((ROOT / "logs/battles/41841564").glob("*.log"))
LINE = re.compile(r"^\s+([\w.]+)\s+([\d.]+)%\s+([\d.]+)\s+(\d+)$", re.M)


def run(exe, log, turn):
    return subprocess.run([exe, str(log), str(turn), "--ms", "65"], capture_output=True, text=True, cwd=ROOT).stdout


def iterations(out):
    m = re.search(r"search for me \((\d+) iterations\)", out)
    return int(m.group(1)) if m else 0


def players(log):
    m = re.search(r"actually played: (.*)", run(PLAIN, log, 5))
    return len(re.findall(r"\d:\S+", m.group(1))) if m else 0


def main():
    picked = collections.defaultdict(list)
    for log in LOGS:
        n = players(log)
        if n and len(picked[n]) < 3:
            picked[n].append(log)
        if all(len(picked[k]) == 3 for k in (2, 3, 4)):
            break
    for n in (2, 3, 4):
        cycles = collections.Counter()
        calls = collections.Counter()
        its = plain = 0
        for log in picked[n]:
            for turn in (15, 45, 80):
                out = run(PROF, log, turn)
                k = iterations(out)
                if not k:
                    continue
                its += k
                plain += iterations(run(PLAIN, log, turn))
                for name, _, per_iter, per_call in LINE.findall(out):
                    calls[name] += float(per_iter) * k
                    cycles[name] += float(per_iter) * k * int(per_call)
        total = cycles["iterate_total"] or 1
        print(f"== {n}p ({', '.join(l.stem for l in picked[n])}): iterations profile {its}, plain {plain}")
        for name in sorted((k for k in cycles if k != "iterate_total"), key=lambda k: -cycles[k]):
            print(f"  {name:<18} {100 * cycles[name] / total:5.1f}%  {cycles[name] / max(calls[name], 1):7.0f} cycles/call  {calls[name] / max(its, 1):5.1f} calls/iter")
        print(f"  net cycles/iteration {total / max(its, 1):.0f}")


if __name__ == "__main__":
    main()
