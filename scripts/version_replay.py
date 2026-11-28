"""Version lookup and per-version `replay` search for scripts/replay-server.py.

A battle folder logs/battles/<submission>/ maps to the commit that was submitted, from
versions/**/info.txt. The `replay` binary of that commit is built once from `git archive`
into target-versions/<commit>/ (source deleted afterwards) and runs `replay <log> <turn>`,
so the search shown is the one of the bot that played the game.
"""
import functools
import io
import os
import pathlib
import re
import shutil
import subprocess
import tarfile
import threading

ROOT = pathlib.Path(__file__).resolve().parent.parent
BUILDS = ROOT / "target-versions"
EXE = "replay.exe" if os.name == "nt" else "replay"
# "v5 — submission 41841564 (...), git tag v5 = commit 7fd4b66." (a version's first line)
VERSION_LINE = re.compile(r"^v\d+ — submission (\d{8}).*?git tag v\d+ = commit ([0-9a-f]{7,40})", re.M)
# "Submitted as 41841564." / "Submitted (both on ..., commit 8725757) as 41836237."
SUBMITTED = re.compile(r"Submitted(?: \([^)]*\))? as (\d{8})")
SNAPSHOT = re.compile(r"bot\.rs from commit ([0-9a-f]{7,40})")
ROUNDS = re.compile(r"(\d+) rounds in the log")
ACTION = re.compile(r"^  (\S+)\s+(\d+)\s+(-?[\d.]+)$")
ITERS = (1_000, 200_000)

_build_locks: dict = {}
_build_locks_guard = threading.Lock()


@functools.lru_cache(maxsize=1)
def submissions() -> dict:
    """Submission id -> (label, commit). A version (versions/vN) wins over the experiment it came from."""
    found = {}
    infos = sorted((ROOT / "versions").glob("**/info.txt"), key=lambda p: (len(p.parts), str(p)))
    for info in infos:
        text = info.read_text(encoding="utf-8", errors="replace")
        label = "/".join(info.parent.relative_to(ROOT / "versions").parts).replace("experiments/", "")
        pairs = VERSION_LINE.findall(text)
        snapshot = SNAPSHOT.search(text)
        if snapshot:
            pairs += [(sub, snapshot.group(1)) for sub in SUBMITTED.findall(text)]
        for sub, commit in pairs:
            found.setdefault(sub, (label, commit))
    return found


def _lock_for(commit: str) -> threading.Lock:
    with _build_locks_guard:
        return _build_locks.setdefault(commit, threading.Lock())


def binary_for(commit: str) -> pathlib.Path:
    """The `replay` binary of `commit`, built on first use (about a minute)."""
    target = BUILDS / commit
    exe = target / "release" / EXE
    with _lock_for(commit):
        if exe.is_file():
            return exe
        src = BUILDS / f"src-{commit}"
        shutil.rmtree(src, ignore_errors=True)
        archive = subprocess.run(["git", "archive", "--format=tar", commit], cwd=ROOT, capture_output=True, check=True).stdout
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            tar.extractall(src, filter="data")
        try:
            env = dict(os.environ, CARGO_TARGET_DIR=str(target))
            done = subprocess.run(["cargo", "build", "--release", "-q", "--bin", "replay"], cwd=src, env=env,
                                  capture_output=True, text=True, timeout=900)
            if done.returncode != 0 or not exe.is_file():
                raise ValueError(f"build of {commit} failed: {done.stderr.strip()[-300:]}")
        finally:
            shutil.rmtree(src, ignore_errors=True)
    return exe


def parse_search(out: str) -> dict:
    """The `replay <log> <turn>` report as JSON: root actions, predictions, chosen move."""
    actions, iterations, played, predicted, chosen = [], None, "", "", ""
    in_actions = False
    for line in out.splitlines():
        if line.startswith("search for me ("):
            iterations = int(re.search(r"\((\d+) iterations\)", line).group(1))
            in_actions = True
            continue
        m = ACTION.match(line) if in_actions else None
        if m:
            actions.append({"action": m[1], "visits": int(m[2]), "mean": float(m[3])})
            continue
        in_actions = False
        if line.startswith("actually played: "):
            played = line.split(": ", 1)[1]
        elif line.startswith("predicted opponents: "):
            predicted = line.split(": ", 1)[1]
        elif line.startswith("our move: "):
            chosen = line.split(": ", 1)[1]
    if iterations is None:
        raise ValueError("no search in the replay output")
    return {"iterations": iterations, "actions": actions, "played": played, "predicted": predicted, "chosen": chosen}


@functools.lru_cache(maxsize=512)
def _cached_search(exe: str, log: str, mtime: float, turn: int, iters: int) -> str:
    done = subprocess.run([exe, log, str(turn), "--iters", str(iters)], capture_output=True, text=True, timeout=120)
    if done.returncode != 0:
        raise ValueError((done.stderr.strip().splitlines() or ["replay failed"])[-1])
    return done.stdout


def search(log: pathlib.Path, turn: int, iters: int, current_exe: pathlib.Path) -> dict:
    """Search of our bot at `turn` of `log`, run by the version that played it when known
    (folder name = submission id), else by the current source (`current_exe`)."""
    if not ITERS[0] <= iters <= ITERS[1]:
        raise ValueError(f"iters must be {ITERS[0]}..{ITERS[1]}")
    if turn < 0:
        raise ValueError("turn must be >= 0")
    known = submissions().get(log.parent.name)
    if known:
        label, commit = known
        exe = binary_for(commit)
    else:
        label, commit, exe = "current src", "", current_exe
    out = _cached_search(str(exe), str(log), log.stat().st_mtime, turn, iters)
    rounds = ROUNDS.search(out)
    if rounds and turn >= int(rounds.group(1)):
        raise ValueError(f"turn {turn} is past the last round of the log ({int(rounds.group(1)) - 1})")
    return {"version": label, "commit": commit, "turn": turn, **parse_search(out)}
