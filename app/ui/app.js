// Lists the connections on the left and the chosen connection's tool calls on the right, newest first. It reads again every 1.5 seconds while the window is visible and redraws only when something changed.

const invoke = window.__TAURI__.core.invoke;
const $ = (id) => document.getElementById(id);
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const time = (at) => new Date(at).toLocaleTimeString();
let chosen = null;
let drawn = "";

async function paint() {
  let sessions = [], calls = [], note = "";
  try {
    sessions = await invoke("scade_sessions");
    if (!sessions.some((s) => s.id === chosen)) chosen = sessions[0]?.id ?? null;
    if (chosen) calls = await invoke("scade_calls", { id: chosen });
    if (!sessions.length) note = "No agent has connected yet. Add the Scade plugin to an agent and ask it something about your code.";
  } catch (e) {
    note = String(e);
  }
  const next = JSON.stringify([sessions, calls, chosen, note]);
  if (next === drawn) return;
  drawn = next;
  $("note").textContent = note;
  $("sessions").innerHTML = sessions.map((s) => `<li><button class="session" data-id="${esc(s.id)}" aria-pressed="${s.id === chosen}">
    <b><i class="dot ${s.running ? "on" : ""}" title="${s.running ? "Connected" : "Ended"}"></i>${esc(s.agent || "Unknown agent")} ${esc(s.agentVersion)}</b>
    <span>${esc(s.server)} · ${s.calls} calls${s.failed ? `, ${s.failed} failed` : ""} · ${time(s.last)}</span>
    <span title="${esc(s.cwd)}">${esc(s.cwd)}</span></button></li>`).join("");
  $("calls").innerHTML = calls.reverse().map((c) => `<article class="call">
    <header><b>${esc(c.tool)}</b><span>${c.ok ? "" : "failed · "}${c.ms} ms · ${time(c.at)}</span></header>
    <pre>${esc(c.arguments)}</pre></article>`).join("") || (chosen ? `<p class="hint">Connected, no tool called yet.</p>` : "");
}

$("sessions").onclick = (e) => {
  const button = e.target.closest("[data-id]");
  if (button) { chosen = button.dataset.id; paint(); }
};
$("forget").onclick = async () => { await invoke("scade_forget"); paint(); };
paint();
setInterval(() => { if (!document.hidden) paint(); }, 1500);
