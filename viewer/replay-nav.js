// Navigation of replay-viewer.html: event jump keys and deep links (#log=<path>&t=<turn>).
// Loads after replay-panel.js (deaths, bomb records) and before replay-viewer.js / replay-browser.js.
"use strict";

/**
 * Turns of each event kind, cached on the game:
 * deaths (any player), bombs = our bomb drops, waste = our bombs that destroy no box,
 * gap = turns where our box gap to the best other living player changes sign.
 */
function gameEvents(g) {
  if (g.events) return g.events;
  const me = g.me, frames = g.frames;
  const deaths = [...new Set(g.deaths.filter(d => d != null))].sort((a, b) => a - b);
  const bombs = [], waste = [], gap = [];
  let lastSign = 0;
  frames.forEach((f, t) => {
    if (me == null) return;
    if (f.moves && (f.moves[me] || "").endsWith("+bomb")) bombs.push(t);
    if ((f.placed || []).some(([o, , , boxes]) => o === me && boxes <= 0)) waste.push(t);
    const others = f.players.filter((pl, p) => p !== me && pl[2]).map(pl => pl[5]);
    const sign = Math.sign(f.players[me][5] - (others.length ? Math.max(...others) : 0));
    if (t > 0 && sign !== lastSign) gap.push(t);
    lastSign = sign;
  });
  return (g.events = { deaths, bombs, waste, gap });
}

const JUMP_KEYS = { d: "deaths", b: "bombs", w: "waste", g: "gap" };

/** Next (or previous) event of `kind` after (before) the shown turn; deaths replay their step. */
function jump(kind, back) {
  if (!game) return;
  const list = gameEvents(game)[kind];
  const target = back ? [...list].reverse().find(e => e < t) : list.find(e => e > t);
  if (target == null) return;
  stop();
  if (kind === "deaths" && target > 0) { go(target - 1); go(target); } else go(target);
}

document.addEventListener("keydown", e => {
  if (e.target.tagName === "SELECT" || e.target.tagName === "INPUT" || e.ctrlKey || e.metaKey || e.altKey) return;
  const kind = JUMP_KEYS[e.key.toLowerCase()];
  if (kind) jump(kind, e.shiftKey);
});

/** Keeps the address bar on the shown game and turn (games opened from the log browser). */
function updateHash() {
  if (!game || !game.log) return;
  const hash = `#log=${encodeURIComponent(game.log)}&t=${t}`;
  if (location.hash !== hash) history.replaceState(null, "", hash);
}

/** Opens the game and turn of the address bar's #log=...&t=..., if any. Needs the log browser. */
async function openFromHash() {
  const params = new URLSearchParams(location.hash.slice(1));
  const log = params.get("log");
  if (!log) return;
  const dir = log.includes("/") ? log.slice(0, log.lastIndexOf("/")) : "";
  if ($("dir").value !== dir) {
    $("dir").value = dir;
    await openDir(dir);
  }
  $("filter-players").value = $("filter-result").value = "all";
  const i = visible().findIndex(g => g.log === log);
  if (i < 0) return;
  await openGame(i);
  const turn = Number(params.get("t"));
  if (game && Number.isInteger(turn)) go(turn);
}
