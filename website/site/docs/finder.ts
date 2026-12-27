import { hits, ranked, readied, type Entry } from "./rank.js";

const LONG = 150, MANY = 24;
let all: ReturnType<typeof readied> | undefined, coming: Promise<Entry[] | undefined> | undefined;
export const entries = (): Promise<Entry[] | undefined> => coming ??= fetch(new URL("search.json", import.meta.url)).then(answer => answer.json()).catch(() => { coming = undefined; });
const load = async () => { const found = await entries(); if (found) all ??= readied(found); };
const put = <K extends keyof HTMLElementTagNameMap>(tag: K, given: Partial<HTMLElementTagNameMap[K]>, ...inner: (Node | string)[]) => { const one = Object.assign(document.createElement(tag), given); one.append(...inner); return one; };

function marked(text: string, words: string[]) {
  const made = put("span", { className: "said" }), found = hits(text, words), first = found[0]?.[0] ?? 0;
  const from = first < 90 ? 0 : text.indexOf(" ", first - 60) + 1, end = from + LONG >= text.length ? text.length : text.lastIndexOf(" ", from + LONG);
  let at = from;
  if (from) made.append("…");
  for (const [start, stop] of found) if (start >= at && stop <= end) {
    made.append(text.slice(at, start), put("mark", {}, text.slice(start, stop)));
    at = stop;
  }
  made.append(text.slice(at, end), end < text.length ? "…" : "");
  return made;
}

export function finder({ follow, opened, closed }: { follow(hash: string): void; opened(): void; closed(): void }) {
  const side = document.querySelector(".side")!, label = side.querySelector(".find")!, field = label.querySelector("input")!, room = put("div", { id: "found", className: "found", hidden: true });
  let rows: HTMLAnchorElement[] = [], at = 0;
  room.setAttribute("role", "listbox");
  room.setAttribute("aria-label", "What was found");
  side.after(room);
  for (const [name, value] of Object.entries({ role: "combobox", "aria-controls": "found", "aria-expanded": "false" })) field.setAttribute(name, value);

  const dim = (topics?: Set<string>) => { for (const link of side.querySelectorAll<HTMLAnchorElement>(".all:not(.veil) a:not(.group)")) link.classList.toggle("empty", !!topics && !topics.has(link.hash)); };
  function shut() {
    room.hidden = true;
    rows = [];
    dim();
    side.classList.remove("finding");
    field.setAttribute("aria-expanded", "false");
    field.removeAttribute("aria-activedescendant");
  }
  function pick(i: number, scroll = true) {
    rows[at]?.setAttribute("aria-selected", "false");
    at = Math.max(0, Math.min(rows.length - 1, i));
    const row = rows[at];
    if (!row) return field.removeAttribute("aria-activedescendant");
    row.setAttribute("aria-selected", "true");
    field.setAttribute("aria-activedescendant", row.id);
    if (scroll) row.scrollIntoView({ block: "nearest" });
  }
  async function find() {
    if (!field.value.trim()) return shut();
    side.classList.add("finding");
    if (!all) await load();
    if (!field.value.trim()) return;
    const { found, words } = all ? ranked(all, field.value) : { found: [], words: [] };
    rows = found.slice(0, MANY).map((entry, i) => {
      const row = put("a", { href: entry.to, id: "found-" + i, tabIndex: -1 }, put(entry.kind === "name" ? "code" : "b", {}, entry.title), entry.kind === "page" ? "" : put("i", {}, entry.page), marked(entry.rest && (!entry.said || !hits(entry.said, words).length && hits(entry.rest, words).length) ? entry.rest : entry.said, words));
      row.setAttribute("role", "option");
      row.addEventListener("pointermove", () => { if (at !== i) pick(i, false); });
      return row;
    });
    room.replaceChildren(...rows.length ? rows : [put("p", {}, all ? "Nothing is called that, and no topic says it. Try another word." : "The search didn't arrive. Type once more to try again.")]);
    room.hidden = false;
    room.scrollTop = 0;
    field.setAttribute("aria-expanded", "true");
    dim(new Set(rows.map(({ hash }) => hash.split("/")[0])));
    pick(0);
  }
  const done = () => { field.value = ""; field.blur(); shut(); closed(); };

  field.addEventListener("input", find);
  field.addEventListener("focus", () => { load(); find(); });
  field.addEventListener("keydown", event => {
    const way = { ArrowDown: 1, ArrowUp: -1, PageDown: 6, PageUp: -6 }[event.key];
    if (way && rows.length) { event.preventDefault(); pick(at + way); }
    if (event.key === "Enter" && rows[at]) { event.preventDefault(); follow(rows[at].hash); }
    if (event.key === "Escape") { event.preventDefault(); event.stopPropagation(); done(); }
  });
  addEventListener("pointerdown", ({ target }) => { if (target instanceof Node && !room.hidden && !room.contains(target) && !label.contains(target)) { shut(); closed(); } });
  label.addEventListener("pointerenter", load);
  window.addEventListener("keydown", event => {
    const typing = event.target instanceof Element && event.target.closest("input, textarea, select");
    if (event.key.toLowerCase() === "k" && (event.ctrlKey || event.metaKey) || event.key === "/" && !typing && !event.ctrlKey && !event.metaKey) {
      event.preventDefault();
      opened();
      field.focus();
      field.select();
    }
  });
  return { done, ready: load };
}
