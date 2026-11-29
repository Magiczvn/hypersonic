// Log browser of replay-viewer.html: lists the game logs served by scripts/replay-server.py
// and opens one with a click. Hidden when the page is opened as a plain file (no server).
"use strict";

const browser = {
  games: [],    // summaries of the selected folder (/api/games)
  current: -1,  // index in `visible()` of the game on screen
};

async function api(path) {
  const res = await fetch(path);
  if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
  return res.json();
}

function placeText(g) {
  if (g.place == null) return "?";
  return g.place === 1 ? "won" : `${g.place}/${g.names.length}`;
}

/** Games of the folder that pass the player-count and result filters. */
function visible() {
  const players = $("filter-players").value, result = $("filter-result").value;
  return browser.games.filter(g =>
    (players === "all" || g.names.length === Number(players)) &&
    (result === "all" || (result === "won") === (g.place === 1)));
}

function renderList() {
  const list = visible();
  $("game-count").textContent = `${list.length} game${list.length === 1 ? "" : "s"}`;
  $("game-list").innerHTML = list.map((g, i) => {
    const opponents = g.names.filter((_, p) => p !== g.me).map(escapeHtml).join(", ");
    return `<li data-i="${i}" class="${i === browser.current ? "active" : ""} ${g.place === 1 ? "won" : ""}">` +
      `<b>${escapeHtml(g.game)}</b> <span class="tag">${g.names.length}p · ${placeText(g)} · ${g.turns}t</span>` +
      `<div class="muted">${opponents}</div></li>`;
  }).join("");
}

async function openGame(i) {
  const list = visible();
  if (i < 0 || i >= list.length) return;
  browser.current = i;
  renderList();
  const g = list[i];
  $("chips").innerHTML = `<span class="chip"><b>${escapeHtml(g.game)}</b> loading…</span>`;
  try {
    const data = await fetch(`/api/replay?log=${encodeURIComponent(g.log)}`);
    if (!data.ok) throw new Error(`${data.status} ${data.statusText}`);
    load(await data.text(), `${g.game} · ${g.log}`, g.log);
  } catch (e) {
    $("chips").innerHTML = `<span class="chip"><b>${escapeHtml(g.game)}</b> ${escapeHtml(e.message)}</span>`;
  }
}

async function openDir(dir) {
  browser.games = await api(`/api/games?dir=${encodeURIComponent(dir)}`);
  browser.current = -1;
  renderList();
}

async function initBrowser() {
  let dirs;
  try {
    dirs = await api("/api/dirs");
  } catch {
    return; // opened as a file: keep the drop zone only
  }
  $("browser").hidden = false;
  $("dir").innerHTML = dirs.map(d =>
    `<option value="${escapeHtml(d.dir)}">${escapeHtml(d.dir || "logs")}${d.label ? ` — ${escapeHtml(d.label)}` : ""} (${d.games})</option>`).join("");
  $("dir").onchange = e => openDir(e.target.value);
  $("filter-players").onchange = $("filter-result").onchange = () => { browser.current = -1; renderList(); };
  $("game-list").onclick = e => {
    const li = e.target.closest("li");
    if (li) openGame(Number(li.dataset.i));
  };
  document.addEventListener("keydown", e => {
    if (e.key === "]") openGame(browser.current + 1);
    else if (e.key === "[") openGame(browser.current - 1);
  });
  if (dirs.length) {
    // Start on the most recent ranking folder when there is one.
    const battles = dirs.filter(d => /^battles\/\d+$/.test(d.dir));
    const start = (battles.length ? battles[battles.length - 1] : dirs[0]).dir;
    $("dir").value = start;
    await openDir(start);
    await openFromHash();
  }
}

initBrowser();
