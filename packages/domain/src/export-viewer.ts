// The file is opened directly from disk. No imports, remote URLs, HTML sinks
// or network access. The two hashes cover the static script and styles only.
import type { TonarisExport } from "./export";

const styles = String.raw`:root{color-scheme:dark;--bg-app:oklch(0.174 0.003 285);--bg-panel:oklch(0.207 0.003 285);--border-subtle:oklch(0.309 0.004 285);--fg-primary:oklch(0.963 0.004 85);--fg-secondary:oklch(0.824 0.006 285);--accent-fill:oklch(0.925 0.006 85)}
*{box-sizing:border-box}
body{margin:auto;max-width:62rem;background:var(--bg-app);color:var(--fg-primary);font:1rem/1.5 system-ui,sans-serif;padding:clamp(1rem,4vw,3rem);overflow-wrap:anywhere}
header,nav,footer{display:flex;align-items:center;gap:.6rem;flex-wrap:wrap}
header{justify-content:space-between;margin-bottom:2rem;color:var(--accent-fill)}
header strong{font-size:1.35rem}
input,button,summary{font:inherit;color:inherit;cursor:pointer}
input,button,details{border:1px solid var(--border-subtle);border-radius:.7rem;background:var(--bg-panel)}
input,button{padding:.65rem 1rem;max-width:100%}
input{display:block;width:100%;margin:1rem 0;cursor:text}
button[aria-pressed=true]{color:var(--bg-app);background:var(--accent-fill)}
button:disabled{opacity:.55}
:focus-visible,summary:hover,button:enabled:hover{outline:2px solid var(--accent-fill);outline-offset:2px}
h1{font-size:clamp(1.4rem,4vw,2.1rem);margin-bottom:.4rem}
h1:focus{outline:none}
output,small,dt,span{color:var(--fg-secondary)}
#results{display:grid;gap:.6rem;margin:1rem 0}
#results button{text-align:left}
summary,dl{padding:1rem}
summary{display:grid;grid-template-columns:1fr 1fr auto;gap:1rem}
summary strong:before{content:"＋ ";color:var(--accent-fill)}
details[open] strong:before{content:"− "}
dl{margin:0;display:grid;grid-template-columns:minmax(8rem,1fr) 3fr;gap:.6rem;border-top:1px solid var(--border-subtle)}
dd,#description{margin:0;white-space:pre-wrap}
@media(max-width:36rem){summary,dl{grid-template-columns:minmax(0,1fr);gap:.2rem}dd{margin-bottom:.6rem}}`;

const script = String.raw`"use strict";
const byId = id => document.getElementById(id);
const data = JSON.parse(byId("collection").textContent);
const albums = new Map(data.albums.map(a => [a.id, a]));
const groups = new Map(data.tree.containers.map(c => [c.id, c]));
const units = new Map(data.trash.units.map(unit => [unit.id,unit]));
function dates(id) {
  const unit = units.get(id);
  return unit ? "Deleted " + unit.deletedAt.slice(0,10) + " · Expires " + unit.expiresAt.slice(0,10) + " UTC" : "";
}
function parentOf(c) {
  const p = groups.get(c.parentId);
  return p && p.trashUnitId === c.trashUnitId ? p : undefined;
}
const active = data.albums.filter(a => a.status === "active");
const lists = new Map();
for (const group of groups.values()) {
  if (group.status !== "active") continue;
  for (const id of group.albumIds) {
    if (!lists.has(id)) lists.set(id, []);
    lists.get(id).push(group);
  }
}
function text(value) {
  if (value == null) return "Unknown";
  if (Array.isArray(value)) return value.map(text).join(", ");
  if (typeof value === "boolean") return value ? "Yes" : "No";
  if (typeof value === "object") return value.label ?? "Withheld by source";
  return String(value);
}
function node(tag, value) {
  const element = document.createElement(tag);
  if (value !== undefined) element.textContent = text(value);
  return element;
}
function path(group) {
  const names = [];
  while (group && names.length < groups.size) {
    names.unshift(group.name);
    group = parentOf(group);
  }
  return names.join(" › ");
}
const query = byId("query");
const results = byId("results");
const navigation = byId("folders");
const names = {all:"All albums", unsorted:"Unsorted", trash:"Trash"};
let current = "all";
let offset = 0;
const size = 60;
function go(id) {
  current = id;
  offset = 0;
  query.value = "";
  draw();
  byId("heading").focus();
}
function button(name, id) {
  const action = node("button", name);
  action.addEventListener("click", () => go(id));
  return action;
}
function yearOf(album) {
  if (album.recordingYearStart != null) {
    return album.recordingYearEnd != null && album.recordingYearEnd !== album.recordingYearStart
      ? "rec. " + album.recordingYearStart + "–" + album.recordingYearEnd
      : "rec. " + album.recordingYearStart;
  }
  return album.originalYear;
}
function fold(s) {
  return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
}
function details(album) {
  const box = node("details");
  const title = node("summary");
  title.append(node("strong", album.title),node("span", album.artistCredit),node("small", yearOf(album)));
  box.append(title);
  box.addEventListener("toggle", () => {
    if (!box.open || box.childElementCount > 1) return;
    const table = node("dl");
    function row(name, value) { table.append(node("dt", name), node("dd", value)); }
    if (album.description) row("Description", album.description);
    row("Release type", album.releaseType);
    row("Live", album.isLive);
    row("Recording start", album.recordingYearStart);
    row("Recording end", album.recordingYearEnd);
    row("Status", album.status === "trashed" ? "Trash" : "Active");
    if (album.trashUnitId) row("Trash", dates(album.trashUnitId));
    if (lists.has(album.id)) row("Lists", lists.get(album.id).map(path).join("\n"));
    for (const field of Object.values(album.fields)) row(field.name, field.value ?? "Empty");
    for (const [service, address] of Object.entries(album.serviceLinks)) row(service, address);
    if (album.artworkUrl) row("Artwork URL", album.artworkUrl);
    for (const [key, value] of Object.entries(album.identifiers)) if (value) row(key, value);
    box.append(table);
  });
  return box;
}
function draw() {
  const group = groups.get(current);
  const scope = group?.status ?? (current === "trash" ? "trashed" : "active");
  const folder = group?.kind === "folder";
  const terms = fold(query.value).trim().split(/\s+/).filter(Boolean);
  const matches = s => terms.every(word => fold(s).includes(word));
  byId("heading").textContent = group ? path(group) : names[current];
  byId("description").textContent = [group?.description, dates(group?.trashUnitId)].filter(Boolean).join("\n");
  navigation.replaceChildren();
  if (group) navigation.append(button("↑ Back", parentOf(group)?.id ?? (scope === "active" ? "all" : "trash")));
  for (const tab of document.querySelectorAll("[data-view]")) {
    tab.setAttribute("aria-pressed", String(current === tab.dataset.view));
  }
  let source = active;
  if (current === "unsorted") source = active.filter(a => !lists.has(a.id));
  if (current === "trash") source = data.albums.filter(a => a.status === "trashed");
  if (group) source = group.albumIds.map(id => albums.get(id)).filter(a => a && (scope === 'trashed' || a.status === scope));
  const folders = [];
  if (folder || current === "all" || current === "trash") {
    const children = [...groups.values()].filter(c => c.status === scope &&
      (group ? parentOf(c)?.id === group.id : !parentOf(c)));
    const nested = new Set(children.map(c => c.id));
    if (folder) {
      const ids = new Set();
      const queue = [...children];
      const byParent = new Map();
      for (const c of groups.values()) {
        if (c.status !== scope || c.trashUnitId !== group.trashUnitId) continue;
        if (!byParent.has(c.parentId)) byParent.set(c.parentId, []);
        byParent.get(c.parentId).push(c);
      }
      for (const c of queue) {
        for (const id of c.albumIds) ids.add(id);
        for (const child of byParent.get(c.id) ?? []) {
          if (nested.has(child.id)) continue;
          nested.add(child.id);
          queue.push(child);
        }
      }
      source = [...ids].map(id => albums.get(id)).filter(a => a && (scope === 'trashed' || a.status === scope));
    }
    const candidates = query.value.trim() ? [...groups.values()].filter(c => c.status === scope && (!group || nested.has(c.id))) : children;
    for (const c of candidates) {
      if (matches(c.name)) folders.push(c);
    }
  }
  const found = source.filter(a => matches([a.artistCredit, a.title, a.originalYear, a.recordingYearStart, a.recordingYearEnd].filter(v => v != null).join(" ")));
  const total = folders.length + found.length;
  const end = Math.min(offset + size, total);
  byId("count").textContent = total ? (offset + 1) + "–" + end + " of " + total : "No matches";
  results.replaceChildren();
  for (let i=offset; i<end; i++) {
    const c = folders[i];
    if (c) results.append(button((c.kind === "folder" ? "Folder · " : "List · ") + (query.value.trim() ? path(c) : c.name), c.id));
    else results.append(details(found[i - folders.length]));
  }
  byId("previous").disabled = offset === 0;
  byId("next").disabled = end === total;
}
byId("date").textContent = data.exportedAt.slice(0,10) + " · Offline copy";
for (const tab of document.querySelectorAll("[data-view]")) tab.addEventListener("click", () => go(tab.dataset.view));
for (const [id, delta] of [["previous",-size],["next",size]]) {
  byId(id).addEventListener("click", () => {offset += delta; draw(); byId("heading").focus();});
}
query.addEventListener("input", () => {offset = 0; draw();});
draw();`;

const policy =
  "default-src 'none'; script-src 'sha256-pievzEwWHU3uxylioPLq1VictomWvmUgg+EgoUJVYd8='; style-src 'sha256-irh8QZ8pCPRioSG0iftV0bU1vrc7VYaWO6JvE8mmiqM='; base-uri 'none'; form-action 'none'";

export function renderViewer(data: TonarisExport): string {
  // A literal less-than could end the inert JSON block in the HTML tokenizer.
  const payload = JSON.stringify({
    exportedAt: data.exportedAt,
    albums: data.albums,
    tree: data.tree,
    trash: data.trash,
  }).replaceAll("<", "\\u003c");
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="${policy}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Collection · Tonaris</title><style>${styles}</style></head>
<body>
<header><strong>Tonaris</strong><span id="date"></span></header>
<main>
<nav aria-label="Collection"><button data-view="all">All albums</button><button data-view="unsorted">Unsorted</button><button data-view="trash">Trash</button></nav>
<h1 id="heading" tabindex="-1">All albums</h1>
<p id="description"></p>
<div id="folders"></div>
<input type="search" id="query" aria-label="Search this view" placeholder="Search title, artist, year, folder or list" autocomplete="off">
<output id="count" for="query"></output>
<div id="results"></div>
<footer><button id="previous">Previous</button><button id="next">Next</button></footer>
<noscript>Open collection.md for the readable outline without JavaScript.</noscript>
</main>
<script type="application/json" id="collection">${payload}</script>
<script>${script}</script>
</body></html>
`;
}
