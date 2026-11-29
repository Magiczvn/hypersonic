// stats.html: compares submissions per player count (GET /api/dirs, GET /api/stats).
// One row per submission, metrics grouped by player count, deltas against a reference row.
"use strict";

const $ = id => document.getElementById(id);
const pct = v => `${Math.round(100 * v)}%`;
// key, label, format, delta format, better (+1 higher, -1 lower)
const MAIN = [
  ["win", "win", pct, d => `${d > 0 ? "+" : ""}${Math.round(100 * d)}`, 1],
  ["avg_rank", "rank", v => v.toFixed(2), d => `${d > 0 ? "+" : ""}${d.toFixed(2)}`, -1],
  ["die", "die", pct, d => `${d > 0 ? "+" : ""}${Math.round(100 * d)}`, -1],
];
const MORE = [
  ["opp_die", "opp die", pct, d => `${d > 0 ? "+" : ""}${Math.round(100 * d)}`, 1],
  ["lost_dead", "lost dead", pct, d => `${d > 0 ? "+" : ""}${Math.round(100 * d)}`, -1],
  ["death_median", "death t", v => v, d => `${d > 0 ? "+" : ""}${Math.round(d)}`, 1],
];
const STORE = "stats-view";
let all = [], data = [], reference = null;

function escapeHtml(s) { return String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c])); }
function load() { try { return JSON.parse(localStorage.getItem(STORE)) || {}; } catch { return {}; } }
function save() {
  try { localStorage.setItem(STORE, JSON.stringify({ picked: picked(), reference, showAll: $("show-all").checked })); } catch { /* blocked: fine */ }
}
function picked() { return [...document.querySelectorAll("#subs input:checked")].map(i => i.value); }

function renderPicker(state) {
  const showAll = $("show-all").checked;
  const chosen = new Set(state.picked);
  $("subs").innerHTML = all.filter(s => showAll || s.label || chosen.has(s.id)).map(s =>
    `<label class="sub-row${s.label ? "" : " dim"}"><input type="checkbox" value="${s.id}"${chosen.has(s.id) ? " checked" : ""}>` +
    `<span class="sub-name">${escapeHtml(s.label || s.id)}</span><span class="tag">${s.label ? s.id + " · " : ""}${s.games}</span></label>`).join("");
}

async function refresh() {
  const subs = picked().slice(0, 8);
  if (!subs.includes(reference)) reference = subs[0] || null;
  save();
  $("picked").innerHTML = subs.map(id => `<span class="chip"><b>${escapeHtml(labelOf(id))}</b></span>`).join("");
  if (!subs.length) { data = []; return render(); }
  try {
    const res = await fetch(`/api/stats?subs=${subs.join(",")}`);
    if (!res.ok) throw new Error(res.statusText || `HTTP ${res.status}`);
    data = await res.json();
    render();
  } catch (e) {
    $("matrix").innerHTML = `<div class="empty">Cannot load stats: ${escapeHtml(e.message)}</div>`;
  }
}

function labelOf(id) { const s = all.find(x => x.id === id); return (s && s.label) || id; }

/** One matrix: a row per submission, `cols` metrics under each player-count group. */
function matrix(cols, withGames) {
  if (!data.length) return '<div class="empty">Pick submissions on the left.</div>';
  const counts = [...new Set(data.flatMap(d => d.rows.map(r => r.players)))].sort();
  const ref = data.find(d => d.sub === reference);
  const cell = (d, n) => d.rows.find(r => r.players === n);
  const head1 = counts.map(n => `<th colspan="${cols.length}" class="group">${n} players</th>`).join("");
  const head2 = counts.map(() => cols.map(([, label]) => `<th class="num">${label}</th>`).join("")).join("");
  const body = data.map(d => {
    const isRef = d.sub === reference;
    const tds = counts.map(n => {
      const c = cell(d, n), rc = ref && cell(ref, n);
      return cols.map(([key, , fmt, dfmt, better], i) => {
        if (!c || c[key] == null) return `<td class="num${i === 0 ? " first" : ""}">–</td>`;
        let delta = "";
        if (!isRef && rc && rc[key] != null) {
          const diff = c[key] - rc[key];
          const tone = Math.abs(diff) < 1e-9 ? "" : (diff * better > 0 ? " good" : " bad");
          delta = `<span class="delta${tone}">${dfmt(diff)}</span>`;
        }
        const games = withGames && i === 0 ? `<span class="games">${c.games}g</span>` : "";
        return `<td class="num${i === 0 ? " first" : ""}">${fmt(c[key])}${delta}${games}</td>`;
      }).join("");
    }).join("");
    return `<tr data-sub="${d.sub}" class="${isRef ? "ref" : ""}"><th class="name">${isRef ? "★ " : ""}${escapeHtml(d.label || d.sub)}<span class="tag">${d.sub}</span></th>${tds}</tr>`;
  }).join("");
  return `<table class="matrix"><thead><tr><th></th>${head1}</tr><tr><th></th>${head2}</tr></thead><tbody>${body}</tbody></table>`;
}

function render() {
  $("matrix").innerHTML = matrix(MAIN, true);
  $("matrix-more").innerHTML = matrix(MORE, false);
}

async function init() {
  const state = load();
  $("show-all").checked = !!state.showAll;
  let dirs = [];
  try { dirs = await fetch("/api/dirs").then(r => r.json()); } catch { /* shown below */ }
  all = dirs.filter(d => /^battles\/\d+$/.test(d.dir)).map(d => ({ id: d.dir.split("/")[1], label: d.label, games: d.games }))
    .sort((a, b) => b.id.localeCompare(a.id));
  if (!all.length) { $("subs").innerHTML = '<div class="empty">No logs/battles/&lt;id&gt; folders.</div>'; return; }
  if (!state.picked || !state.picked.length) state.picked = all.filter(s => s.label).slice(0, 3).map(s => s.id);
  reference = state.reference || null;
  renderPicker(state);
  $("subs").addEventListener("change", refresh);
  $("show-all").addEventListener("change", () => { renderPicker({ picked: picked() }); save(); });
  const pickRef = e => {
    const row = e.target.closest("tr[data-sub]");
    if (row) { reference = row.dataset.sub; save(); render(); }
  };
  $("matrix").addEventListener("click", pickRef);
  $("matrix-more").addEventListener("click", pickRef);
  refresh();
}

init();
