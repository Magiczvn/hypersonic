"""Bundles the current src/ into a version or experiment folder (see docs/bot-strategy.md, "Versions").

usage: python scripts/snapshot-bot.py versions/v1/experiments/crowd-chain [--note "crowd.chain=0.05"]
Writes <folder>/bot.rs (the single file CodinGame takes) and appends the git commit,
whether src/ has uncommitted changes, and the note to <folder>/info.txt.
"""
import argparse
import datetime
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True, check=True).stdout.strip()


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("folder")
    p.add_argument("--note", default="")
    args = p.parse_args()
    folder = ROOT / args.folder
    if not folder.resolve().is_relative_to((ROOT / "versions").resolve()):
        sys.exit("snapshot: the folder must be under versions/")
    subprocess.run([sys.executable, str(ROOT / "scripts" / "bundle-rust.py")], check=True)
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "bot.rs").write_bytes((ROOT / "submission" / "hypersonic-bot.rs").read_bytes())
    dirty = " (with uncommitted src changes)" if git("status", "--porcelain", "src") else ""
    line = f"{datetime.date.today()} bot.rs from commit {git('rev-parse', '--short', 'HEAD')}{dirty}"
    with open(folder / "info.txt", "a", encoding="utf-8") as f:
        f.write(line + (f" — {args.note}" if args.note else "") + "\n")
    print(f"{folder.relative_to(ROOT)}/bot.rs: {line}")


if __name__ == "__main__":
    main()
