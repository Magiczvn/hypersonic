"""Local server for viewer/replay-viewer.html: browse the game logs under logs/ and open them.

usage: python scripts/replay-server.py [--port 8765] [--open]   then open http://127.0.0.1:8765/
       (or double-click run-replay-viewer.bat at the repo root)

Serves viewer/ and a small JSON API (127.0.0.1 only, read-only):
  GET /api/dirs                  folders of logs/ holding game logs, with a version label
  GET /api/games?dir=<folder>    the games of a folder: players, our place, turns
  GET /api/replay?log=<path>     `replay <log> json` for one log (built into target-viewer/)
  GET /api/search?log=<path>&turn=<t>[&iters=<n>]
                                 our bot's search at turn t, run by the version that played the
                                 game (scripts/version_replay.py), else by the current source
  GET /api/stats?subs=<id>,<id>  per player-count stats of logs/battles/<id>/ (scripts/battle_stats.py)
  POST /api/play/new  {"players":2..4,"ms":10..1000[,"seed":n]}   a game against the bot
  POST /api/play/step {"id":..,"action":0..9}, /api/play/undo {"id":..}                     (viewer/play.html, scripts/play_session.py)
Paths are relative to logs/ and must stay inside it.
"""
import argparse
import functools
import http.server
import json
import os
import pathlib
import re
import subprocess
import urllib.parse
import webbrowser

import battle_stats
import play_session
import version_replay

ROOT = pathlib.Path(__file__).resolve().parent.parent
LOGS = (ROOT / "logs").resolve()
VIEWER = ROOT / "viewer"
REPLAY = ROOT / "target-viewer" / "release" / ("replay.exe" if os.name == "nt" else "replay")
PLAY = REPLAY.with_name("play.exe" if os.name == "nt" else "play")
MAX_BODY = 4096
AGENT = re.compile(r"^  (\d+) (\S+) \((me, )?agent_id", re.M)
RANKING = re.compile(r"^  ranking \(agent indexes, winner first\): (.*)$", re.M)
FRAME = re.compile(r"^frame (\d+)", re.M)


def inside_logs(rel: str) -> pathlib.Path:
    """`rel` resolved under logs/; raises ValueError for anything outside it."""
    path = (LOGS / rel).resolve()
    if path != LOGS and LOGS not in path.parents:
        raise ValueError("path outside logs/")
    return path


def is_game_log(path: pathlib.Path) -> bool:
    with path.open(encoding="utf-8", errors="replace") as fh:
        return fh.readline().startswith("game ")


def version_labels() -> dict:
    """Submission id -> version or experiment folder (versions/**/info.txt)."""
    return {sub: label for sub, (label, _) in version_replay.submissions().items()}


def list_dirs() -> list:
    counts = {}
    for log in LOGS.rglob("*.log"):
        if is_game_log(log):
            rel = log.parent.relative_to(LOGS).as_posix()
            rel = "" if rel == "." else rel  # logs/ itself
            counts[rel] = counts.get(rel, 0) + 1
    labels = version_labels()
    return [{"dir": d, "games": n, "label": labels.get(pathlib.PurePosixPath(d).name, "")} for d, n in sorted(counts.items())]


@functools.lru_cache(maxsize=4096)
def game_summary(path: str, mtime: float) -> dict | None:
    text = pathlib.Path(path).read_text(encoding="utf-8", errors="replace")
    agents = AGENT.findall(text)
    if not text.startswith("game ") or not agents:
        return None
    me = next((int(a[0]) for a in agents if a[2]), None)
    ranking = RANKING.search(text)
    order = [int(x) for x in ranking.group(1).split()] if ranking else []
    frames = [int(f) for f in FRAME.findall(text)]
    return {
        "log": pathlib.Path(path).relative_to(LOGS).as_posix(),
        "game": text.split(None, 2)[1],
        "names": [a[1] for a in agents],
        "me": me,
        "place": order.index(me) + 1 if me is not None and me in order else None,
        "turns": (max(frames) // len(agents)) if frames else 0,
    }


def list_games(rel: str) -> list:
    folder = inside_logs(rel)
    out = []
    for log in sorted(folder.glob("*.log"), reverse=True):
        summary = game_summary(str(log), log.stat().st_mtime)
        if summary:
            out.append(summary)
    return out


def replay_json(rel: str) -> bytes:
    log = inside_logs(rel)
    if log.suffix != ".log" or not log.is_file():
        raise ValueError("not a log file")
    done = subprocess.run([str(REPLAY), str(log), "json"], capture_output=True, timeout=60)
    if done.returncode != 0:
        raise ValueError(done.stderr.decode(errors="replace").strip().splitlines()[-1] if done.stderr else "replay failed")
    return done.stdout


def stats_json(query: dict) -> list:
    subs = [s for s in query.get("subs", [""])[0].split(",") if s]
    if not subs or len(subs) > 8 or not all(s.isdigit() for s in subs):
        raise ValueError("subs must be 1 to 8 submission ids")
    labels = version_labels()
    return [{"sub": s, "label": labels.get(s, ""), "rows": battle_stats.stats_rows(inside_logs(f"battles/{s}"))} for s in subs]


def search_json(query: dict) -> dict:
    log = inside_logs(query.get("log", [""])[0])
    if log.suffix != ".log" or not log.is_file():
        raise ValueError("not a log file")
    try:
        turn, iters = int(query.get("turn", [""])[0]), int(query.get("iters", ["20000"])[0])
    except ValueError:
        raise ValueError("turn and iters must be integers") from None
    return version_replay.search(log, turn, iters, REPLAY)


class Server(http.server.ThreadingHTTPServer):
    # SO_REUSEADDR on Windows lets a second server bind the same port: a second launch must
    # fail to bind instead, so that it opens the viewer already running.
    allow_reuse_address = os.name != "nt"


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(VIEWER), **kwargs)

    def do_GET(self):
        url = urllib.parse.urlparse(self.path)
        if not url.path.startswith("/api/"):
            if url.path == "/":
                self.path = "/replay-viewer.html"
            return super().do_GET()
        query = urllib.parse.parse_qs(url.query)
        try:
            if url.path == "/api/dirs":
                body = json.dumps(list_dirs()).encode()
            elif url.path == "/api/games":
                body = json.dumps(list_games(query.get("dir", [""])[0])).encode()
            elif url.path == "/api/replay":
                body = replay_json(query.get("log", [""])[0])
            elif url.path == "/api/stats":
                body = json.dumps(stats_json(query)).encode()
            elif url.path == "/api/search":
                body = json.dumps(search_json(query)).encode()
            else:
                return self.send_error(404)
        except (ValueError, OSError, subprocess.SubprocessError) as err:
            return self.send_error(400, str(err))
        self.send_json(body)

    def do_POST(self):
        url = urllib.parse.urlparse(self.path)
        try:
            length = int(self.headers.get("Content-Length") or 0)
            if not 0 < length <= MAX_BODY:
                raise ValueError("missing or oversized JSON body")
            data = json.loads(self.rfile.read(length))
            if not isinstance(data, dict):
                raise ValueError("the body must be a JSON object")
            if url.path == "/api/play/new":
                answer = play_session.new_game(data, PLAY)
            elif url.path == "/api/play/step":
                answer = play_session.step(data)
            elif url.path == "/api/play/undo":
                answer = play_session.undo(data)
            else:
                return self.send_error(404)
        except (ValueError, OSError) as err:  # json.JSONDecodeError is a ValueError
            return self.send_error(400, str(err))
        self.send_json(json.dumps(answer).encode())

    def send_json(self, body: bytes):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def end_headers(self):
        # Revalidate viewer files on every load: an updated viewer otherwise mixes old and new scripts.
        self.send_header("Cache-Control", "no-cache")
        super().end_headers()

    def log_message(self, fmt, *args):  # keep the console quiet
        pass


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--port", type=int, default=8765)
    p.add_argument("--open", action="store_true", help="open the viewer in the default browser")
    args = p.parse_args()
    url = f"http://127.0.0.1:{args.port}/"
    try:
        server = Server(("127.0.0.1", args.port), Handler)
    except OSError:
        # Port taken: most likely a viewer started earlier, so just show it.
        print(f"port {args.port} is in use (viewer already running?): opening {url}", flush=True)
        if args.open:
            webbrowser.open(url)
        return
    env = dict(os.environ, CARGO_TARGET_DIR=str(ROOT / "target-viewer"))
    try:
        subprocess.run(["cargo", "build", "--release", "-q", "--bin", "replay", "--bin", "play"], cwd=ROOT, env=env, check=True)
    except FileNotFoundError:
        if not REPLAY.is_file():
            raise SystemExit("cargo not found and no replay binary in target-viewer/: install Rust (rustup.rs)")
        print("cargo not found: using the replay binary already built", flush=True)
    print(f"replay viewer on {url} (Ctrl+C to stop)", flush=True)
    if args.open:
        webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
