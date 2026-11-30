"""Small CodinGame API client (token from ~/.config/codingame/token; --puzzle, default hypersonic).

  python scripts/codingame-cli.py test [--games 3] [--opponent default] [--players 2-4] [--file submission/hypersonic-bot.rs]
  python scripts/codingame-cli.py submit [--file ...]
  python scripts/codingame-cli.py progress | opponents | statement
  python scripts/codingame-cli.py battles <submission> [...]   ranking battles -> logs/battles/<submission>/
  python scripts/codingame-cli.py stats <submission> [...]     per player-count stats of saved battles
  python scripts/codingame-cli.py follow [--compare <submission> ...] [--every 120]
      polls the current submission to 100% (logs/follow-<id>.txt), then fetches its battles and
      prints its stats next to the compared submissions

`test` saves each log to logs/<test_game_id>.log and prints a one-line summary per game.
The token is never printed.
"""
import argparse
import json
import pathlib
import re
import time
import urllib.error
import urllib.request

import battle_stats

API = "https://www.codingame.com/api/v1"
PUZZLE = "hypersonic"
ROOT = pathlib.Path(__file__).resolve().parent.parent
TOKEN = (pathlib.Path.home() / ".config" / "codingame" / "token").read_text().strip()


def set_puzzle(name: str) -> None:
    global PUZZLE
    PUZZLE = name


def call(method: str, path: str, body=None):
    """JSON request with retries on 429 (Retry-After) and busy test games (409)."""
    data = json.dumps(body).encode() if body is not None else None
    for _ in range(10):
        req = urllib.request.Request(API + path, data=data, method=method, headers={
            "Authorization": f"Bearer {TOKEN}", "Content-Type": "application/json"})
        try:
            with urllib.request.urlopen(req, timeout=60) as resp:
                raw = resp.read()
                if "json" in resp.headers.get("Content-Type", ""):
                    return json.loads(raw or b"{}")
                return raw.decode("utf-8")
        except urllib.error.HTTPError as err:
            problem = json.loads(err.read() or b"{}")
            if err.code == 429:
                time.sleep(int(err.headers.get("Retry-After", "10")) + 1)
                continue
            if err.code == 409 and problem.get("test_game_id"):
                wait_game(problem["test_game_id"])
                continue
            raise SystemExit(f"HTTP {err.code}: {problem.get('title')} - {problem.get('hint')}")
        except (urllib.error.URLError, TimeoutError, ConnectionError):
            # Network hiccup: retry. A repeated test-game POST may play the game again (same
            # seed and opponents), which only costs one test game.
            time.sleep(10)
    raise SystemExit("gave up after repeated rate limits or network errors")


def wait_game(game_id: int) -> dict:
    """Polls a running test game (text format: `status: ...` line, then hint or log)."""
    while True:
        text = call("GET", f"/test-games/{game_id}?wait=30")
        status = text.split("\n", 1)[0].removeprefix("status:").strip()
        if status in ("done", "failed"):
            hint = re.search(r"^hint: (.*)$", text, re.M)
            return {"test_game_id": game_id, "status": status, "log": text,
                    "hint": hint.group(1) if status == "failed" and hint else ""}


def summarize(log: str) -> str:
    scores = re.search(r"scores: (.*)", log)
    seed = re.search(r"seed=(-?\d+)", log)
    iters = [int(v) for v in re.findall(r"iters=(\d+)", log)]
    preds = re.findall(r"pred_hits=(\d+)/(\d+)", log)
    timeouts = len(re.findall(r"not provided|timeout", log, re.I))
    parts = [f"seed={seed.group(1) if seed else '?'}", f"scores[{scores.group(1) if scores else '?'}]",
             f"desync_lines={log.count('DESYNC')}", f"timeouts={timeouts}"]
    if iters:
        parts.append(f"iters min/avg={min(iters)}/{sum(iters) // len(iters)}")
    if preds:
        hits, total = map(int, preds[-1])
        parts.append(f"pred={hits}/{total}")
    return " ".join(parts)


def code_body(args) -> dict:
    return {"language": "Rust", "code": (ROOT / args.file).read_text(encoding="utf-8")}


def cmd_test(args) -> None:
    logs = ROOT / "logs"
    logs.mkdir(exist_ok=True)
    for _ in range(args.games):
        body = {**code_body(args), "opponents": [args.opponent] * (args.players - 1)}
        if args.seed:
            body["game_options"] = f"seed={args.seed}"
        res = call("POST", f"/puzzles/{PUZZLE}/test-games?wait=30", body)
        if res.get("status") not in ("done", "failed"):
            res = wait_game(res["test_game_id"])
        log = res.get("log", "")
        (logs / f"{res.get('test_game_id')}.log").write_text(log, encoding="utf-8")
        print(res.get("test_game_id"), res.get("status"), res.get("hint", ""), summarize(log),
              "| test games left:", res.get("limits", {}).get("test_games", {}).get("remaining"))


def fetch_battles(sub: str) -> int:
    """Saves the battle list and every finished game log of `sub`; skips logs already saved."""
    out_dir = ROOT / "logs" / "battles" / sub
    out_dir.mkdir(parents=True, exist_ok=True)
    battles, before = [], None
    while True:
        page = call("GET", f"/puzzles/{PUZZLE}/battles?submission={sub}&limit=100" + (f"&before={before}" if before else ""))
        battles += page.get("battles", [])
        before = page.get("next_before")
        if not before:
            break
    (out_dir / "battles.json").write_text(json.dumps(battles, indent=1), encoding="utf-8")
    for game in battles:
        path = out_dir / f"{game['game_id']}.log"
        if not game.get("done") or path.exists():
            continue
        res = call("GET", f"/games/{game['game_id']}")
        path.write_text(res["log"] if isinstance(res, dict) and "log" in res else str(res), encoding="utf-8")
        time.sleep(0.55)  # stays under the 120 requests per minute limit
    return len(battles)


def print_stats(subs: list) -> None:
    for sub in subs:
        print(f"== {sub}")
        print("\n".join(battle_stats.stats(ROOT / "logs" / "battles" / sub)) or " no saved battles")


def cmd_follow(args) -> None:
    """Polls progress every `--every` seconds until the ranking is final, then reports."""
    sub = None
    while True:
        res = call("GET", f"/puzzles/{PUZZLE}/progress")
        sub = str(res.get("submission_id"))
        line = f"{time.strftime('%H:%M')} {res.get('percentage')} {res.get('league_rank')} {res.get('league_total')} {res.get('score')} {sub}"
        print(line, flush=True)
        with (ROOT / "logs" / f"follow-{sub}.txt").open("a", encoding="utf-8") as fh:
            fh.write(line + "\n")
        if float(res.get("percentage") or 0) >= 100:
            break
        time.sleep(args.every)
    for s in [sub, *args.compare]:
        print(s, fetch_battles(s), "battles", flush=True)
    print_stats([sub, *args.compare])


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("command", choices=["test", "submit", "progress", "opponents", "statement", "battles", "stats", "follow"])
    parser.add_argument("submissions", nargs="*", help="for battles / stats")
    parser.add_argument("--compare", nargs="*", default=[], help="follow: submissions to compare with")
    parser.add_argument("--every", type=int, default=120, help="follow: seconds between polls")
    parser.add_argument("--puzzle", default=PUZZLE)
    parser.add_argument("--games", type=int, default=1)
    parser.add_argument("--opponent", default="default")
    parser.add_argument("--players", type=int, default=2, choices=[2, 3, 4], help="players per test game")
    parser.add_argument("--seed")
    parser.add_argument("--file", default="submission/hypersonic-bot.rs")
    args = parser.parse_args()
    set_puzzle(args.puzzle)
    if args.command in ("battles", "stats") and not args.submissions:
        parser.error(f"{args.command} needs at least one submission id")
    if args.command == "test":
        cmd_test(args)
    elif args.command == "submit":
        print(call("POST", f"/puzzles/{PUZZLE}/submissions", code_body(args)))
    elif args.command == "battles":
        for sub in args.submissions:
            print(sub, fetch_battles(sub), "battles", flush=True)
    elif args.command == "stats":
        print_stats(args.submissions)
    elif args.command == "follow":
        cmd_follow(args)
    elif args.command == "statement":
        res = call("GET", f"/puzzles/{PUZZLE}")
        (ROOT / "logs" / "statement.md").write_text(f"league: {res.get('league')}\n\n{res.get('statement')}", encoding="utf-8")
        print("league:", res.get("league"), "-> logs/statement.md")
    else:
        res = call("GET", f"/puzzles/{PUZZLE}/{args.command}")
        res.pop("limits", None)
        print(json.dumps(res, indent=1)[:4000])


if __name__ == "__main__":
    main()
