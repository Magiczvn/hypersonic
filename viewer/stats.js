// stats.html: compares submissions per player count (GET /api/dirs, GET /api/stats).
"use strict";

const $ = id => document.getElementById(id);
const COLUMNS = [
  // key, label, format, better (+1 higher, -1 lower, 0 none)
  ["games", "games", v => v, 0],
  ["win", "win", v => `${Math.round(100 * v)}%`, 1],
  ["avg_rank", "avg rank", v => v.toFixed(2), -1],
  ["die", "we die", v => `${Math.round(100 * v)}%`, -1],
  ["lost_dead", "lost while dead", v => `${Math.round(100 * v)}%`, -1],
  ["opp_die", "opponents die", v => `${Math.round(100 * v)}%`, 1],
  ["death_median", "death turn (median)", v => (v == null ? "-" : v), 0],
];
const PICKED_KEY = "stats-picked";

function escapeHtml(s) { return String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c])); }

function loadPicked() {
  try { return JSON.parse(localStorage.getItem(PICKED_KEY)) || []; } catch { return []; }
}
function savePicked(list) {
  try { localStorage.setItem(PICKED_KEY, JSON.stringify(list)); } catch { /* storage blocked: fine */ }
}

function picked() { return [...document.querySelectorAll("#subs input:checked")].map(i => i.value); }

async function refresh() {
  const subs = picked().slice(0, 8);
  savePicked(subs);
  if (!subs.length) { $("tables").innerHTML = '<div class="empty">Pick submissions on the left.</div>'; return; }
  try {
    const res = await fetch(`/api/stats?subs=${subs.join(",")}`);
    if (!res.ok) throw new Error(res.statusText || `HTTP ${res.status}`);
    render(await res.json());
  } catch (e) {
    $("tables").innerHTML = `<div class="empty">Cannot load stats: ${escapeHtml(e.message)}</div>`;
  }
}

/** One table per player count: a row per metric, a column per submission. */
function render(data) {
  const counts = [...new Set(data.flatMap(d => d.rows.map(r => r.players)))].sort();
  $("tables").innerHTML = counts.map(n => {
    const cells = data.map(d => d.rows.find(r => r.players === n));
    const head = data.map(d => `<th>${escapeHtml(d.sub)}<br><span class="tag">${escapeHtml(d.label || "-")}</span></th>`).join("");
    const body = COLUMNS.map(([key, label, fmt, better]) => {
      const values = cells.map(c => (c ? c[key] : null));
      const known = values.filter(v => v != null);
      const best = better > 0 ? Math.max(...known) : better < 0 ? Math.min(...known) : null;
      const tds = values.map(v => v == null ? "<td>-</td>"
        : `<td class="num${better && known.length > 1 && v === best ? " best" : ""}">${escapeHtml(fmt(v))}</td>`).join("");
      return `<tr><th>${label}</th>${tds}</tr>`;
    }).join("");
    return `<h3>${n} players</h3><table class="search stats"><thead><tr><th></th>${head}</tr></thead><tbody>${body}</tbody></table>`;
  }).join("") || '<div class="empty">No saved battles for these submissions.</div>';
}

async function init() {
  let dirs = [];
  try { dirs = await fetch("/api/dirs").then(r => r.json()); } catch { /* shown below */ }
  const subs = dirs.filter(d => /^battles\/\d+$/.test(d.dir)).map(d => ({ id: d.dir.split("/")[1], label: d.label, games: d.games }))
    .sort((a, b) => b.id.localeCompare(a.id));
  if (!subs.length) { $("subs").innerHTML = '<div class="empty">No logs/battles/&lt;id&gt; folders.</div>'; return; }
  const remembered = loadPicked();
  const initial = remembered.length ? remembered : subs.slice(0, 2).map(s => s.id);
  $("subs").innerHTML = subs.map(s => `<label class="sub-row"><input type="checkbox" value="${s.id}"${initial.includes(s.id) ? " checked" : ""}>` +
    `<b>${s.id}</b> <span class="tag">${escapeHtml(s.label || "")} · ${s.games} games</span></label>`).join("");
  $("subs").addEventListener("change", refresh);
  refresh();
}

init();
