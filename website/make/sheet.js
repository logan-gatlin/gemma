import { el, html, plug } from "../site/docs/card.js";
import { arranged } from "../site/docs/floor.js";
import { home } from "./docs.js";
import { face } from "./faces.js";
import { words } from "./markdown.js";

const raw = text => ({ raw: text });
const joined = parts => parts.flatMap((part, i) => [i && (i === parts.length - 1 ? " and " : ", "), part]).filter(Boolean);
const jack = (role, joint) => el("span", { class: "jack", "data-role": role, "aria-hidden": "true" }, joint && plug(true, [0]));

const defs = `<svg class="hidden" aria-hidden="true"><defs>
<linearGradient id="cap-rim" x2="0" y2="1"><stop stop-color="#182434"/><stop offset="1" stop-color="#0a101b"/></linearGradient>
<linearGradient id="cap-blue" x2="0" y2="1"><stop stop-color="#8bbaf7"/><stop offset="1" stop-color="#285caa"/></linearGradient>
<linearGradient id="cap-top" x2="0" y2="1"><stop stop-color="#7d8893"/><stop offset="1" stop-color="#1a2229"/></linearGradient>
</defs></svg>`;

const WIDE = 192, HIGH = 42, ROOM = 1344, HEAD = 58, EDGE = 22, GAP = 14, ACROSS = 58, DOWN = 11;
function laid({ title, id, pages }) {
  const names = pages.map(({ slug }) => slug), inner = pages.flatMap(({ page, slug }) => (page?.after ?? []).filter(name => names.includes(name)).map(from => ({ from: { node: from }, to: { node: slug } })));
  if (inner.length) return { title, id, names, ...arranged(names, inner, Object.fromEntries(names.map(name => [name, [WIDE, HIGH]])), { across: ACROSS, down: DOWN }) };
  const columns = names.length > 4 ? 3 : names.length > 2 ? 2 : 1, rows = Math.ceil(names.length / columns);
  const places = Object.fromEntries(names.map((name, i) => [name, [Math.floor(i / rows) * (WIDE + 24), i % rows * (HIGH + DOWN)]]));
  return { title, id, names, places, size: [columns * (WIDE + 24) - 24, rows * (HIGH + DOWN) - DOWN] };
}
export async function map(all) {
  const spots = {}, boards = [], rows = [];
  for (const board of all.groups.map(laid)) {
    const wide = board.size[0] + 2 * EDGE, row = rows.at(-1);
    if (row && row.wide + GAP + wide <= ROOM) {
      row.boards.push(board);
      row.wide += GAP + wide;
    } else rows.push({ boards: [board], wide });
  }
  let y = 0;
  for (const { boards: row, wide } of rows) {
    const high = Math.max(...row.map(({ size }) => size[1])), more = (ROOM - wide) / row.length;
    let x = 0;
    for (const { title, id, names, places, size } of row) {
      const room = size[0] + 2 * EDGE + more;
      for (const name of names) spots[name] = [Math.round(x + EDGE + places[name][0]), Math.round(y + HEAD + places[name][1])];
      boards.push({ title, id, names, at: [Math.round(x), y], style: `left:${Math.round(x)}px;top:${y}px;width:${Math.round(room)}px;height:${high + HEAD + EDGE}px` });
      x += room + GAP;
    }
    y += high + HEAD + EDGE + GAP;
  }
  const direct = new Map(all.order.map(({ slug, page }) => [slug, page.after.filter(name => spots[name])]));
  const under = (slug, seen = new Set()) => { for (const name of direct.get(slug) ?? []) if (!seen.has(name)) under(name, seen.add(name)); return seen; };
  const cables = all.order.flatMap(({ slug }) => direct.get(slug).filter(from => !direct.get(slug).some(other => other !== from && under(other).has(from))).map(from => [from, slug]));
  const ends = cables.map(([from, to]) => [[spots[from][0] + WIDE - 16, spots[from][1] + HIGH / 2], [spots[to][0] + 16, spots[to][1] + HIGH / 2]]);
  const leads = await face({ leads: cables.map(([from, to], i) => ({ from: ends[i][0], to: ends[i][1], cards: [[...spots[from], WIDE, HIGH], [...spots[to], WIDE, HIGH]] })) });
  const tip = (input, [x, y], angle) => html(plug(input, [angle])).replace("<svg ", `<svg x="${x - 50}" y="${y - 50}" width="100" height="100" `);
  const near = ([from, to]) => boards.some(({ names }) => names.includes(from) && names.includes(to));
  const drawn = !Array.isArray(leads) ? "" : leads.map(({ coats, outlet, plug: end }, i) => `<g class="${near(cables[i]) ? "cable" : "cable far"}" data-from="${cables[i][0]}" data-to="${cables[i][1]}">${coats.map(({ d, color, opacity }) => `<path d="${d}" fill="${color}" opacity="${opacity}"/>`).join("")}${tip(false, ends[i][0], outlet)}${tip(true, ends[i][1], end)}</g>`).join("");
  const stop = ([left, top], { slug, title, said, page }) => {
    const [x, y] = [spots[slug][0] - left, spots[slug][1] - top], on = cables.filter(([, to]) => to === slug).map(([from]) => all.pages.get(from)?.title).filter(Boolean), fed = on.length > 0, feeds = cables.some(([from]) => from === slug);
    return el("li", null, el(page ? "a" : "span", { class: page ? "stop" : "stop bare", href: page?.to, "data-page": slug, style: `left:${x}px;top:${y}px` }, el("i", { class: "lamp" }), el("b", null, title), el("span", null, said), on.length > 0 && el("em", null, "Builds on ", joined(on)), fed && jack("optional"), feeds && jack("output")));
  };
  return el("div", { class: "map", style: `width:${ROOM}px;height:${y - GAP}px` },
    boards.map(({ title, id, style, at }, i) => el("section", { class: "board", id: "board-" + id, style }, el("h2", null, title), el("ul", null, all.groups[i].pages.map(page => stop(at, page))))),
    raw(`<svg class="cables" width="${ROOM}" height="${y}" aria-hidden="true">${drawn}</svg>`));
}

const bar = (all, page, parts) => el("header", { class: "bar" },
  el("a", { class: "tab open", "aria-label": "Gemma", href: "../" + (home === "./" ? "" : home) }, el("img", { src: "../icon.svg", alt: "", width: 18, height: 18 }), el("span", null, "Gemma")),
  el("a", { class: "tab docs", href: home, "aria-current": page.slug === "index" ? "page" : undefined }, "Docs"),
  parts && el("button", { class: "tab section", type: "button", hidden: true, "aria-expanded": "false" }, el("span", null, "On this page"), raw(`<svg viewBox="0 0 12 12" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 4l4 4 4-4"/></svg>`)),
  el("button", { class: "find", type: "button", "aria-label": "Search", hidden: true }, raw(`<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="6.8" cy="6.8" r="4.6"/><path d="M10.4 10.4 14 14"/></svg>`), el("span", null, "Search"), el("kbd", null, "/")),
  el("button", { class: "tab atlas", type: "button", "aria-label": "Map", hidden: true }, raw(`<svg viewBox="0 0 18 18" width="18" height="18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><rect x="1.5" y="2" width="5.4" height="4.6" rx="1"/><rect x="11.1" y="11.4" width="5.4" height="4.6" rx="1"/><path d="M6.9 4.3h2.4c2.6 0-1 9.4 1.8 9.4"/></svg>`), el("span", null, "Map"), el("kbd", null, "M")));

export async function sheet(all, page) {
  const first = page.slug === "index", group = all.groups.find(({ pages }) => pages.some(({ slug }) => slug === page.slug));
  const flows = [[]];
  const lead = page.lead && el("p", { class: "lead" }, page.inline(page.lead.children, page.lead.line));
  const before = page.after.map(name => all.pages.get(name)).filter(Boolean).map(({ to, title }) => el("a", { href: to, "data-peek": "" }, title));
  const rows = first ? page.blocks.slice(0, page.blocks.findIndex(({ type }) => type === "heading")) : page.blocks;
  for (const part of (await page.all(rows)).flat(3)) {
    if (part?.floor) flows.push(part, []);
    else if (part) flows.at(-1).push(part);
  }
  const sections = page.blocks.filter(({ type, level }) => type === "heading" && level < 4);
  const at = all.order.findIndex(({ slug }) => slug === page.slug), next = first ? all.order[0] : at >= 0 && all.order[at + 1], builds = first ? [] : all.order.filter(other => other !== next && other.page.after.includes(page.slug));
  const card = ({ slug, title, said, page }, big) => el("a", { class: big ? "stop next" : "stop", href: page.to, "data-page": slug }, jack("optional", big), el("i", { class: "lamp" }), el("b", null, title), big && el("span", null, said));
  const papers = flows.map((flow, i) => flow.floor ?? ((flow.length || !i) && el("section", { class: "sheet" + (i ? "" : " first") },
    !i && el("header", null, group && el("a", { class: "clip", href: `${home}#board-${group.id}` }, el("span", null, group.title)), el("h1", null, page.title), lead,
      before.length > 0 && el("p", { class: "before" }, "This page builds on ", joined(before), ".")),
    flow, first && !i && el("p", { class: "resume" }, el("a", { href: next.page.to }, "Begin with ", el("b", null, next.title))))));
  return el("html", { lang: "en" },
    el("head", null, raw(`<meta charset="utf-8">\n<meta name="viewport" content="width=device-width, initial-scale=1">`),
      el("title", null, first ? "Docs of Gemma" : `${page.title}, docs of Gemma`), raw(html(el("meta", { name: "description", content: page.lead ? words(page.lead.children) : "" })).replace("></meta>", ">")),
      raw(`<link rel="icon" href="../icon.svg">\n<link rel="preload" as="font" href="../fonts/besley.woff2" type="font/woff2" crossorigin>\n<link rel="stylesheet" href="card.css">\n<link rel="stylesheet" href="docs.css">\n<script type="module" src="reader.js"></script>`)),
    el("body", { "data-page": page.slug, class: first ? "home" : undefined }, raw(defs), bar(all, page, !first && sections.length > 1),
      el("main", null,
        !first && sections.length > 1 && el("nav", { class: "ports", "aria-label": "On this page" }, el("ol", null, sections.map(({ id, said, name, level }) => el("li", { class: name ? "small" : level > 2 ? "small" : undefined }, el("a", { href: "#" + id }, el("span", null, name ?? said), jack("optional"))))), el("span", { class: "cord", "aria-hidden": "true" }, plug(false, [0]))),
        papers,
        (next || builds.length > 0) && !first && el("footer", { class: "onward" }, next && el("div", null, el("h2", null, "Next"), card(next, true)), builds.length > 0 && el("div", null, el("h2", null, "Also builds on this page"), el("div", { class: "stops" }, builds.map(other => card(other))))),
        !first && el("aside", { class: "table", "aria-label": "The example on the table", hidden: true })),
      first && el("section", { class: "maproom", id: "map" }, await map(all)),
      raw(`<script type="application/json" id="examples">${JSON.stringify(page.examples).replace(/</g, "\\u003c")}</script>`)));
}
