// Side panel and timeline of replay-viewer.html: player cards, header chips, death markers.
"use strict";

/** Turn each player died on (null when alive at the end), from the frames. */
function deathTurns(g) {
  return g.frames[0].players.map((_, p) => {
    const t = g.frames.findIndex(f => !f.players[p][2]);
    return t < 0 ? null : t;
  });
}

/**
 * From the frames' `placed` records ([owner, x, y, boxes, stolen], from `replay json`): sets
 * `f.bombWorth[i]` (boxes the i-th bomb of frame f adds for its owner, null if unknown) and
 * `g.bombTally[t][p]` = [bombs placed before turn t, how many of them worth no box].
 */
function annotateBombs(g) {
  const active = new Map(); // "x,y,owner" -> boxes
  const tally = g.frames[0].players.map(() => [0, 0]);
  g.bombTally = [];
  for (const f of g.frames) {
    const keys = f.bombs.map(([x, y, o]) => `${x},${y},${o}`);
    for (const k of [...active.keys()]) if (!keys.includes(k)) active.delete(k);
    f.bombWorth = keys.map(k => (active.has(k) ? active.get(k) : null));
    g.bombTally.push(tally.map(c => c.slice()));
    for (const [o, x, y, boxes] of f.placed || []) {
      active.set(`${x},${y},${o}`, boxes);
      tally[o][0] += 1;
      tally[o][1] += boxes <= 0 ? 1 : 0;
    }
  }
  g.hasWorth = g.frames.some(f => f.placed);
}

/** A small robot portrait for a player card. */
function avatar(p, isMe) {
  const c = document.createElement("canvas");
  const dpr = window.devicePixelRatio || 1;
  c.width = c.height = Math.round(40 * dpr);
  const g = c.getContext("2d");
  g.scale(dpr * 40 / CELL, dpr * 40 / CELL);
  drawPlayer(g, 0, 2, p, isMe, [0, 0], 0);
  return c;
}

function buildPanel(g) {
  g.deaths = deathTurns(g);
  g.maxBoxes = Math.max(1, ...g.frames[g.frames.length - 1].players.map(pl => pl[5]));
  const last = g.frames[g.frames.length - 1].players;
  const best = Math.max(...last.map(pl => pl[2] ? pl[5] : -1));
  g.winner = last.findIndex(pl => pl[2] && pl[5] === best);
  $("players").innerHTML = "";
  g.cards = g.names.map((name, p) => {
    const card = document.createElement("div");
    card.className = "player" + (p === g.me ? " me" : "");
    card.style.setProperty("--c", PLAYER_COLORS[p]);
    card.append(avatar(p, p === g.me));
    card.insertAdjacentHTML("beforeend",
      `<div class="name">${escapeHtml(name)}${p === g.me ? '<span class="badge me">me</span>' : ""}<span class="state"></span></div>` +
      `<div class="boxes">0</div><div class="stats"></div><div class="bar"><i></i></div>`);
    $("players").append(card);
    return card;
  });
  // Death markers on the timeline.
  const n = Math.max(1, g.frames.length - 1);
  $("markers").innerHTML = g.deaths.map((t, p) => t == null ? "" :
    `<span title="${escapeHtml(g.names[p])} dies (turn ${t})" data-t="${t}" style="left:${(100 * t) / n}%;background:${PLAYER_COLORS[p]}"></span>`).join("");
}

function updatePanel(g, t) {
  const f = g.frames[t], end = t === g.frames.length - 1;
  f.players.forEach(([, , alive, bombsLeft, range, boxes], p) => {
    const card = g.cards[p];
    card.classList.toggle("dead", !alive);
    card.querySelector(".boxes").textContent = boxes;
    card.querySelector(".bar i").style.width = `${(100 * boxes) / g.maxBoxes}%`;
    const move = f.moves && f.moves[p] ? `<span>${escapeHtml(f.moves[p])}</span>` : "";
    const [placed, wasted] = g.hasWorth ? g.bombTally[t][p] : [0, 0];
    const waste = placed ? `<span title="bombs placed so far that destroyed no box">no box ${wasted}/${placed} (${Math.round((100 * wasted) / placed)}%)</span>` : "";
    card.querySelector(".stats").innerHTML = `<span>bombs ${bombsLeft}</span><span>range ${range}</span>${waste}${move}`;
    card.querySelector(".state").innerHTML = !alive ? `<span class="badge dead">died t${g.deaths[p]}</span>`
      : end && p === g.winner ? '<span class="badge win">winner</span>' : "";
  });
  $("bombs").textContent = f.bombs.map(([x, y, o, tm, r]) => `(${x},${y}) owner ${o} timer ${tm} range ${r}`).join("\n") || "none";
  $("turn").textContent = `turn ${t} / ${g.frames.length - 1}`;
  $("slider").value = t;
  $("slider").style.setProperty("--fill", `${(100 * t) / Math.max(1, g.frames.length - 1)}%`);
}

function setChips(g, name) {
  const players = g.names.length;
  $("chips").innerHTML = [`<span class="chip"><b>${escapeHtml(name)}</b></span>`,
    `<span class="chip">${players} players</span>`, `<span class="chip">${g.frames.length - 1} turns</span>`,
    g.me != null ? `<span class="chip">me: <b>${escapeHtml(g.names[g.me])}</b></span>` : ""].join("");
}
