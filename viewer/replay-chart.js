// Box-score chart at the top of the side panel of replay-viewer.html: one step line per player
// (frames[].players[p][5]), a cross where a player dies, a cursor on the shown turn.
// Click or drag on it to seek. Loads after replay-panel.js, before replay-viewer.js.
"use strict";

const CHART_PAD = { left: 26, right: 8, top: 8, bottom: 16 };

const chart = {
  canvas: document.getElementById("chart"),
  /** Mouse x over the chart in CSS pixels, null when outside. */
  hoverX: null,
  dragging: false,
};

function chartGeometry(g) {
  const w = chart.canvas.clientWidth, h = chart.canvas.clientHeight;
  const turns = Math.max(1, g.frames.length - 1);
  const top = Math.max(1, ...g.frames.map(f => Math.max(...f.players.map(pl => pl[5]))));
  const plotW = w - CHART_PAD.left - CHART_PAD.right, plotH = h - CHART_PAD.top - CHART_PAD.bottom;
  return {
    w, h, turns, top,
    x: t => CHART_PAD.left + (plotW * t) / turns,
    y: v => CHART_PAD.top + plotH * (1 - v / top),
    turnAt: px => Math.round(((px - CHART_PAD.left) / plotW) * turns),
  };
}

/** Last turn each player is drawn to: its death turn, else the end. */
function lineEnd(g, p, turns) {
  return g.deaths[p] == null ? turns : g.deaths[p];
}

function drawChart(g, t) {
  const c = chart.canvas;
  if (!g || !c.clientWidth) return;
  const dpr = window.devicePixelRatio || 1;
  if (c.width !== Math.round(c.clientWidth * dpr) || c.height !== Math.round(c.clientHeight * dpr)) {
    c.width = Math.round(c.clientWidth * dpr);
    c.height = Math.round(c.clientHeight * dpr);
  }
  const k = c.getContext("2d"), geo = chartGeometry(g);
  k.setTransform(dpr, 0, 0, dpr, 0, 0);
  k.clearRect(0, 0, geo.w, geo.h);
  k.font = "10px Segoe UI, system-ui, sans-serif";
  k.textBaseline = "middle";

  const step = geo.top > 20 ? 10 : geo.top > 8 ? 5 : 2;
  for (let v = 0; v <= geo.top; v += step) {
    k.strokeStyle = v ? "rgba(255,255,255,.06)" : "rgba(255,255,255,.18)";
    k.beginPath(); k.moveTo(CHART_PAD.left, geo.y(v)); k.lineTo(geo.w - CHART_PAD.right, geo.y(v)); k.stroke();
    k.fillStyle = "#8a95a5"; k.textAlign = "right"; k.fillText(v, CHART_PAD.left - 5, geo.y(v));
  }

  // Our line last so that it stays on top.
  const order = g.names.map((_, p) => p).sort((a, b) => (a === g.me) - (b === g.me));
  for (const p of order) {
    const end = lineEnd(g, p, geo.turns);
    k.strokeStyle = PLAYER_COLORS[p];
    k.lineWidth = p === g.me ? 2.4 : 1.6;
    k.globalAlpha = p === g.me ? 1 : 0.85;
    k.beginPath();
    for (let i = 0; i <= end; i++) {
      const v = g.frames[i].players[p][5], x = geo.x(i), y = geo.y(v);
      if (i === 0) k.moveTo(x, y);
      else { k.lineTo(x, geo.y(g.frames[i - 1].players[p][5])); k.lineTo(x, y); }
    }
    k.stroke();
    if (g.deaths[p] != null) {
      const x = geo.x(end), y = geo.y(g.frames[end].players[p][5]);
      k.lineWidth = 2;
      k.beginPath(); k.moveTo(x - 4, y - 4); k.lineTo(x + 4, y + 4); k.moveTo(x + 4, y - 4); k.lineTo(x - 4, y + 4); k.stroke();
    }
  }
  k.globalAlpha = 1;
  k.lineWidth = 1;

  const shown = chart.hoverX == null ? t : Math.max(0, Math.min(geo.turns, geo.turnAt(chart.hoverX)));
  drawChartCursor(k, g, geo, t, "rgba(255,181,71,.9)");
  if (shown !== t) drawChartCursor(k, g, geo, shown, "rgba(255,255,255,.35)");
  drawChartLabel(k, g, geo, shown);
}

function drawChartCursor(k, g, geo, t, color) {
  k.strokeStyle = color;
  k.beginPath(); k.moveTo(geo.x(t), CHART_PAD.top); k.lineTo(geo.x(t), geo.h - CHART_PAD.bottom); k.stroke();
}

/** "t42  me 7 · best other 9 (-2)" along the bottom axis, for the turn under the cursor. */
function drawChartLabel(k, g, geo, t) {
  const pl = g.frames[t].players;
  let text = `turn ${t}`;
  if (g.me != null) {
    const others = pl.filter((_, p) => p !== g.me && t <= lineEnd(g, p, geo.turns)).map(q => q[5]);
    const best = others.length ? Math.max(...others) : 0;
    const gap = pl[g.me][5] - best;
    text += `   me ${pl[g.me][5]} · best other ${best} (${gap > 0 ? "+" : ""}${gap})`;
  }
  k.fillStyle = "#e8ecf1";
  k.textAlign = "left";
  k.fillText(text, CHART_PAD.left, geo.h - CHART_PAD.bottom / 2 + 1);
}

function chartSeek(e) {
  if (!game) return;
  const r = chart.canvas.getBoundingClientRect();
  stop();
  go(chartGeometry(game).turnAt(e.clientX - r.left));
}

chart.canvas.addEventListener("pointerdown", e => {
  chart.dragging = true;
  chart.canvas.setPointerCapture(e.pointerId);
  chartSeek(e);
});
chart.canvas.addEventListener("pointermove", e => {
  chart.hoverX = e.clientX - chart.canvas.getBoundingClientRect().left;
  if (chart.dragging) chartSeek(e);
  else if (game) drawChart(game, t);
});
chart.canvas.addEventListener("pointerup", () => { chart.dragging = false; });
chart.canvas.addEventListener("pointerleave", () => {
  chart.hoverX = null;
  if (game) drawChart(game, t);
});
window.addEventListener("resize", () => { if (game) drawChart(game, t); });
