"""Candidate bot vs older versions, each running its own submitted code (src/bin/gauntlet).

  python scripts/gauntlet.py [--candidate src|<bot.rs>] [--pool v1,v2,v3,v4,v5]
                             [--players 2] [--games 40] [--seed 1] [--threads 2]

--candidate src (default) bundles the current src/ (scripts/bundle-rust.py); a path takes that
bundled bot.rs (e.g. versions/v5/experiments/opp-noise/bot.rs). Pool names are versions/<name>/bot.rs.
Each bot.rs is compiled once with rustc -O into target-versions/bots/<name>-<hash>.exe.

Bots think on the wall clock (65 ms a turn): --threads games at once times the player count
should stay under the free cores. Compare candidates by running each against the same pool,
seeds and player count; run the pool's best version as a candidate too for the reference.
"""
import argparse
import hashlib
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
BOTS = ROOT / "target-versions" / "bots"
EXE = ".exe" if os.name == "nt" else ""


def compile_bot(source: pathlib.Path, label: str) -> pathlib.Path:
    digest = hashlib.sha256(source.read_bytes()).hexdigest()[:10]
    exe = BOTS / f"{label}-{digest}{EXE}"
    if not exe.is_file():
        BOTS.mkdir(parents=True, exist_ok=True)
        subprocess.run(["rustc", "--edition", "2021", "-O", "-o", str(exe), str(source)], check=True)
    return exe


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--candidate", default="src")
    p.add_argument("--pool", default="v1,v2,v3,v4,v5")
    p.add_argument("--players", type=int, default=2)
    p.add_argument("--games", type=int, default=40)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--threads", type=int, default=2)
    args = p.parse_args()
    if args.candidate == "src":
        subprocess.run([sys.executable, str(ROOT / "scripts" / "bundle-rust.py")], check=True, stdout=subprocess.DEVNULL)
        candidate = compile_bot(ROOT / "submission" / "hypersonic-bot.rs", "candidate-src")
    else:
        source = pathlib.Path(args.candidate)
        candidate = compile_bot(source, "candidate-" + source.parent.name)
    pool = []
    for name in args.pool.split(","):
        source = ROOT / "versions" / name / "bot.rs"
        if not source.is_file():
            raise SystemExit(f"no bot for pool member {name}: {source}")
        pool.append(compile_bot(source, name.replace("/", "-")))
    subprocess.run(["cargo", "build", "--release", "-q", "--bin", "gauntlet"], cwd=ROOT, check=True)
    cmd = [str(ROOT / "target" / "release" / f"gauntlet{EXE}"), "--candidate", str(candidate), "--pool", ",".join(map(str, pool)),
           "--players", str(args.players), "--games", str(args.games), "--seed", str(args.seed), "--threads", str(args.threads)]
    subprocess.run(cmd, check=True)


if __name__ == "__main__":
    main()
