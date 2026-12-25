import { excerpt } from "./peeks.js";
import { hits, ranked, readied } from "./rank.js";

const LONG = 130, mac = /Mac|iPhone|iPad/.test(navigator.platform);
let all, coming, room, field, list, view, rows = [], at = 0, looking;

const load = () => coming ??= fetch(new URL("search.json", import.meta.url)).then(answer => answer.json()).then(found => all = readied(found)).catch(() => { coming = undefined; });

function marked(text, words) {
  const made = document.createElement("span"), found = hits(text, words), lit = hits(text, words.slice(0, 1)), first = (lit[0] ?? found[0])?.[0] ?? 0;
  const from = first < 60 ? 0 : text.indexOf(" ", first - 46) + 1, end = from + LONG >= text.length ? text.length : text.lastIndexOf(" ", from + LONG);
  let at = from;
  if (from) made.append("…");
  for (const [start, stop] of found) if (start >= at && stop <= end) {
    made.append(text.slice(at, start), Object.assign(document.createElement("mark"), { textContent: text.slice(start, stop) }));
    at = stop;
  }
  made.append(text.slice(at, end), end < text.length ? "…" : "");
  return made;
}

const said = text => list.replaceChildren(Object.assign(document.createElement("p"), { textContent: text }));

async function find() {
  if (!all) {
    rows = [];
    pick(0);
    said("The words of all pages are on their way.");
    await load();
    if (!all) return said("The words of the pages didn't arrive. Close this and open it again to try once more.");
  }
  const { found, words } = field.value.trim() ? ranked(all, field.value) : { found: all.all.filter(({ kind }) => kind === "page"), words: [] };
  rows = found.slice(0, 40).map((entry, i) => {
    const row = document.createElement("a"), title = document.createElement(entry.kind === "name" || entry.kind === "field" ? "code" : "b"), on = document.createElement("i");
    Object.assign(row, { href: entry.to, id: "found-" + i, tabIndex: -1 });
    row.setAttribute("role", "option");
    title.textContent = entry.title;
    row.append(title);
    if (entry.kind !== "page") row.append(Object.assign(on, { textContent: entry.page }));
    row.append(marked(entry.said, words));
    row.addEventListener("pointermove", () => { if (at !== i) pick(i, false); });
    row.$entry = entry;
    return row;
  });
  if (rows.length) list.replaceChildren(...rows); else said("Nothing is called that, and no page says it. Try another word.");
  list.scrollTop = 0;
  pick(0);
}

function pick(i, scroll = true) {
  rows[at]?.setAttribute("aria-selected", "false");
  at = Math.max(0, Math.min(rows.length - 1, i));
  const row = rows[at];
  view.hidden = !row;
  if (!row) return field.removeAttribute("aria-activedescendant");
  row.setAttribute("aria-selected", "true");
  field.setAttribute("aria-activedescendant", row.id);
  if (scroll) row.scrollIntoView({ block: "nearest" });
  clearTimeout(looking);
  if (innerWidth > 860) looking = setTimeout(async () => {
    const made = await excerpt(row.$entry.to, 6);
    if (!made.childElementCount) made.append(Object.assign(document.createElement("h3"), { textContent: row.$entry.title }), Object.assign(document.createElement("p"), { textContent: row.$entry.said }));
    if (rows[at] === row) view.replaceChildren(made);
    view.scrollTop = 0;
  }, 60);
}

function open() {
  if (!room) {
    room = document.createElement("dialog");
    room.className = "finder";
    room.setAttribute("aria-label", "Search the docs");
    room.innerHTML = `<input type="search" placeholder="A name, a word, a question" autocomplete="off" spellcheck="false" enterkeyhint="go" role="combobox" aria-expanded="true" aria-controls="found" aria-label="Search the docs"><div id="found" role="listbox" aria-label="What was found"></div><div class="view sheet"></div>`;
    [field, list, view] = room.children;
    document.body.append(room);
    field.addEventListener("input", find);
    field.addEventListener("keydown", event => {
      const way = { ArrowDown: 1, ArrowUp: -1, PageDown: 8, PageUp: -8 }[event.key];
      if (way) {
        event.preventDefault();
        pick(at + way);
      }
      if (event.key === "Enter") {
        event.preventDefault();
        rows[at]?.click();
      }
    });
    room.addEventListener("click", event => {
      if (event.target === room) room.close();
      const link = event.target.closest("a");
      if (link && new URL(link.href).pathname === location.pathname) room.close();
    });
  }
  if (room.open) return;
  room.showModal();
  field.select();
  find();
}

export function finder() {
  const button = document.querySelector(".bar .find");
  button.hidden = false;
  button.querySelector("kbd").textContent = mac ? "⌘ K" : "Ctrl K";
  button.addEventListener("click", open);
  for (const near of ["pointerenter", "pointerdown", "focus"]) button.addEventListener(near, load);
  addEventListener("keydown", event => {
    const typing = event.target.closest?.("input, textarea, select");
    if (event.key.toLowerCase() === "k" && (event.ctrlKey || event.metaKey) || event.key === "/" && !typing && !event.ctrlKey && !event.metaKey) {
      event.preventDefault();
      open();
    }
  });
  return load;
}
