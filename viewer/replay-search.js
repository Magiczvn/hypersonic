// "Bot search" box of replay-viewer.html: our bot's root search at the shown turn, from
// /api/search (run by the bot version that played the game). Fetched only while the box is
// open, debounced while stepping or playing. Loads after replay-panel.js.
"use strict";

const searchBox = {
  details: document.getElementById("search-box"),
  body: document.getElementById("search"),
  iters: document.getElementById("search-iters"),
  timer: null,
  /** Aborts the request in flight when the turn changes. */
  abort: null,
  /** Key of the last result shown: "log|turn|iters". */
  shown: null,
};

function requestSearch(g, t) {
  clearTimeout(searchBox.timer);
  if (!searchBox.details.open || !g) return;
  if (!g.log) {
    searchBox.body.innerHTML = '<div class="tag">Only for games opened from the log browser.</div>';
    return;
  }
  const iters = Number(searchBox.iters.value);
  const key = `${g.log}|${t}|${iters}`;
  if (key === searchBox.shown) return;
  searchBox.timer = setTimeout(() => fetchSearch(g, t, iters, key), timer ? 600 : 150);
}

async function fetchSearch(g, t, iters, key) {
  if (searchBox.abort) searchBox.abort.abort();
  const abort = searchBox.abort = new AbortController();
  searchBox.body.innerHTML = `<div class="tag">Searching turn ${t}… (the first search of a version builds it, about a minute)</div>`;
  try {
    const res = await fetch(`/api/search?log=${encodeURIComponent(g.log)}&turn=${t}&iters=${iters}`, { signal: abort.signal });
    if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
    renderSearch(g, await res.json());
    searchBox.shown = key;
  } catch (e) {
    if (e.name !== "AbortError") searchBox.body.innerHTML = `<div class="tag error">Search failed: ${escapeHtml(e.message)}</div>`;
  }
}

/** "0:left 1:stay+bomb" -> {0: "left", 1: "stay+bomb"} */
function movesByPlayer(text) {
  return Object.fromEntries(text.split(/\s+/).filter(Boolean).map(m => m.split(":")).map(([p, a]) => [Number(p), a]));
}

function renderSearch(g, r) {
  const played = movesByPlayer(r.played), predicted = movesByPlayer(r.predicted);
  const top = Math.max(1, ...r.actions.map(a => a.visits));
  const chosen = r.chosen || (r.actions[0] && r.actions[0].action);
  const rows = r.actions.map(a => {
    const tags = (a.action === chosen ? '<span class="badge win">chosen</span>' : "") +
      (a.action === played[g.me] && a.action !== chosen ? '<span class="badge dead">played</span>' : "");
    return `<tr><td>${escapeHtml(a.action)}${tags}</td><td class="num">${a.visits}</td>` +
      `<td class="vbar"><i style="width:${(100 * a.visits) / top}%"></i></td><td class="num">${a.mean.toFixed(3)}</td></tr>`;
  }).join("");
  const preds = Object.entries(predicted).map(([p, a]) => {
    const real = played[p], hit = real === a;
    return `<li style="--c:${PLAYER_COLORS[p]}"><b>${escapeHtml(g.names[p])}</b> ${escapeHtml(a)}` +
      (real == null ? "" : hit ? ' <span class="ok">✓</span>' : ` <span class="miss">played ${escapeHtml(real)}</span>`) + "</li>";
  }).join("");
  searchBox.body.innerHTML =
    `<div class="tag">${escapeHtml(r.version)}${r.commit ? ` @ ${escapeHtml(r.commit)}` : ""} · turn ${r.turn} · ${r.iterations} iterations</div>` +
    `<table class="search"><thead><tr><th>move</th><th class="num">visits</th><th></th><th class="num">mean</th></tr></thead><tbody>${rows}</tbody></table>` +
    (preds ? `<div class="tag">predicted opponents</div><ul class="preds">${preds}</ul>` : "");
}

searchBox.details.addEventListener("toggle", () => { if (game) requestSearch(game, t); });
searchBox.iters.addEventListener("change", () => { if (game) requestSearch(game, t); });
