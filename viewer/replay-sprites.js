// Procedural sprites for replay-viewer.html: every asset is drawn with canvas paths
// (original art, no image files). Static tiles are rendered once into offscreen canvases.
"use strict";

const CELL = 48;
const PLAYER_COLORS = ["#ef5b5b", "#4ea1ff", "#3fbf7f", "#f5b041"];

function offscreen(draw) {
  const c = document.createElement("canvas");
  c.width = c.height = CELL;
  draw(c.getContext("2d"));
  return c;
}

function roundRect(g, x, y, w, h, r) {
  g.beginPath();
  g.moveTo(x + r, y);
  g.arcTo(x + w, y, x + w, y + h, r); g.arcTo(x + w, y + h, x, y + h, r);
  g.arcTo(x, y + h, x, y, r); g.arcTo(x, y, x + w, y, r);
  g.closePath();
}

/** Small lightning bolt (range item mark). */
function bolt(g, cx, cy, s, color) {
  g.fillStyle = color;
  g.beginPath();
  g.moveTo(cx + 0.15 * s, cy - 0.5 * s); g.lineTo(cx - 0.3 * s, cy + 0.08 * s); g.lineTo(cx - 0.02 * s, cy + 0.08 * s);
  g.lineTo(cx - 0.15 * s, cy + 0.5 * s); g.lineTo(cx + 0.3 * s, cy - 0.1 * s); g.lineTo(cx + 0.02 * s, cy - 0.1 * s);
  g.closePath(); g.fill();
}

/** Bomb body: dark sphere with a highlight, fuse and optional owner ring. */
function bombShape(g, cx, cy, r, ring) {
  g.strokeStyle = "#8a6d3b"; g.lineWidth = Math.max(1.5, r * 0.18);
  g.beginPath(); g.moveTo(cx + r * 0.5, cy - r * 0.75); g.quadraticCurveTo(cx + r * 0.9, cy - r * 1.3, cx + r * 1.2, cy - r * 1.1); g.stroke();
  const body = g.createRadialGradient(cx - r * 0.35, cy - r * 0.35, r * 0.1, cx, cy, r);
  body.addColorStop(0, "#5b6270"); body.addColorStop(1, "#111318");
  g.fillStyle = body; g.beginPath(); g.arc(cx, cy, r, 0, Math.PI * 2); g.fill();
  if (ring) { g.strokeStyle = ring; g.lineWidth = Math.max(2, r * 0.22); g.stroke(); }
}

const TILES = {
  floor: offscreen(g => {
    g.fillStyle = "#2a3038"; g.fillRect(0, 0, CELL, CELL);
    g.strokeStyle = "rgba(255,255,255,.04)"; g.lineWidth = 1;
    g.strokeRect(0.5, 0.5, CELL - 1, CELL - 1);
    g.fillStyle = "rgba(0,0,0,.12)";
    for (const [x, y] of [[9, 12], [31, 8], [20, 33], [38, 36], [12, 40]]) g.fillRect(x, y, 2, 2);
  }),
  wall: offscreen(g => {
    g.fillStyle = "#2a3038"; g.fillRect(0, 0, CELL, CELL);
    const grad = g.createLinearGradient(0, 0, 0, CELL);
    grad.addColorStop(0, "#6c7684"); grad.addColorStop(1, "#3d444f");
    g.fillStyle = grad; roundRect(g, 2, 2, CELL - 4, CELL - 4, 6); g.fill();
    g.fillStyle = "#566070"; roundRect(g, 7, 6, CELL - 14, CELL - 16, 4); g.fill();
    g.fillStyle = "#9aa4b1";
    for (const [x, y] of [[9, 9], [CELL - 11, 9], [9, CELL - 15], [CELL - 11, CELL - 15]]) { g.beginPath(); g.arc(x, y, 1.6, 0, 7); g.fill(); }
  }),
  box: offscreen(g => {
    g.fillStyle = "#2a3038"; g.fillRect(0, 0, CELL, CELL);
    g.fillStyle = "#b07a45"; roundRect(g, 4, 4, CELL - 8, CELL - 8, 4); g.fill();
    g.strokeStyle = "#7a4f28"; g.lineWidth = 3; roundRect(g, 5.5, 5.5, CELL - 11, CELL - 11, 3); g.stroke();
    g.lineWidth = 2; g.strokeStyle = "#8c5c31";
    for (const y of [17, 25, 33]) { g.beginPath(); g.moveTo(7, y); g.lineTo(CELL - 7, y); g.stroke(); }
    g.lineWidth = 4; g.strokeStyle = "#7a4f28";
    g.beginPath(); g.moveTo(8, CELL - 8); g.lineTo(CELL - 8, 8); g.stroke();
  }),
};

/** Item badge on a box (`r` range, `b` bomb) or loose item on the floor (`1`, `2`). */
function drawItem(g, x, y, kind, onBox) {
  const cx = x + CELL / 2, cy = y + CELL / 2, range = kind === "r" || kind === "1";
  const r = onBox ? 8 : 12;
  const ox = onBox ? CELL / 2 - 11 : 0, oy = onBox ? -(CELL / 2 - 11) : 0;
  const glow = g.createRadialGradient(cx + ox, cy + oy, 1, cx + ox, cy + oy, r);
  glow.addColorStop(0, range ? "#e9d5ff" : "#fff3c4"); glow.addColorStop(1, range ? "#8b5cf6" : "#e0a800");
  g.fillStyle = glow; g.beginPath(); g.arc(cx + ox, cy + oy, r, 0, Math.PI * 2); g.fill();
  if (range) bolt(g, cx + ox, cy + oy, r * 1.4, "#3b1a78");
  else bombShape(g, cx + ox, cy + oy + 1, r * 0.45, null);
}

/** A bomb with its timer; `pulse` in 0..1 grows the bomb about to explode. */
function drawBomb(g, x, y, owner, timer, pulse) {
  const grow = timer === 1 ? 1 + 0.12 * Math.sin(pulse * Math.PI * 2) : 1;
  const cx = x + CELL / 2, cy = y + CELL / 2 + 3, r = 13 * grow;
  bombShape(g, cx, cy, r, PLAYER_COLORS[owner]);
  g.fillStyle = timer === 1 ? "#ffcf4a" : "#ff9f43";
  g.beginPath(); g.arc(cx + r * 1.2, cy - r * 1.1, 3 + (timer === 1 ? 2 : 0), 0, Math.PI * 2); g.fill();
  g.fillStyle = "#fff"; g.font = "bold 13px system-ui"; g.textAlign = "center"; g.textBaseline = "middle";
  g.fillText(String(timer), cx, cy + 1);
}

/** A player: rounded robot in its color, eyes looking in `dir` ([dx, dy]). */
function drawPlayer(g, px, py, p, isMe, dir) {
  const cx = px + CELL / 2, cy = py + CELL / 2, col = PLAYER_COLORS[p];
  g.fillStyle = "rgba(0,0,0,.3)"; g.beginPath(); g.ellipse(cx, cy + 15, 12, 4, 0, 0, Math.PI * 2); g.fill();
  g.strokeStyle = col; g.lineWidth = 2;
  g.beginPath(); g.moveTo(cx, cy - 13); g.lineTo(cx, cy - 19); g.stroke();
  g.fillStyle = col; g.beginPath(); g.arc(cx, cy - 20, 3, 0, Math.PI * 2); g.fill();
  const body = g.createLinearGradient(cx, cy - 14, cx, cy + 14);
  body.addColorStop(0, col); body.addColorStop(1, "#1d2129");
  g.fillStyle = body; roundRect(g, cx - 13, cy - 13, 26, 27, 9); g.fill();
  if (isMe) { g.strokeStyle = "#fff"; g.lineWidth = 2; roundRect(g, cx - 13, cy - 13, 26, 27, 9); g.stroke(); }
  g.fillStyle = "#f4f6f8"; roundRect(g, cx - 10, cy - 7, 20, 10, 5); g.fill();
  const [dx, dy] = dir;
  g.fillStyle = "#14171c";
  for (const ex of [-5, 5]) { g.beginPath(); g.arc(cx + ex + dx * 2, cy - 2 + dy * 2, 2.4, 0, Math.PI * 2); g.fill(); }
  g.fillStyle = "#14171c"; g.font = "bold 9px system-ui"; g.textAlign = "center"; g.textBaseline = "middle";
  g.fillText(String(p), cx, cy + 9);
}

/** Flames on a blast cell; `life` goes 1 -> 0 as the flames fade. */
function drawFlame(g, x, y, life) {
  const cx = x + CELL / 2, cy = y + CELL / 2;
  const f = g.createRadialGradient(cx, cy, 2, cx, cy, CELL * 0.6);
  f.addColorStop(0, `rgba(255,245,200,${life})`);
  f.addColorStop(0.45, `rgba(255,150,40,${0.85 * life})`);
  f.addColorStop(1, "rgba(200,40,20,0)");
  g.fillStyle = f; g.fillRect(x, y, CELL, CELL);
}

/** Faint warning on cells a bomb at timer 1 will hit next round. */
function drawDanger(g, x, y, pulse) {
  g.fillStyle = `rgba(255,110,50,${0.16 + 0.1 * Math.sin(pulse * Math.PI * 2)})`;
  g.fillRect(x + 1, y + 1, CELL - 2, CELL - 2);
}
