import { words } from "../../docs/markdown.js";
import { el, html } from "../site/docs/card.js";
import { plugs } from "./plugs.js";
import { logo } from "./kinds.js";

const raw = text => ({ raw: text }), TINTS = ["#8bd7f3", "#ff5638", "#ffc52e", "#b79bff"], HEAD = 1.75;
const icon = (inner, size = 16) => raw(`<svg viewBox="0 0 16 16" width="${size}" height="${size}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${inner}</svg>`);
const LENS = `<circle cx="6.8" cy="6.8" r="4.6"/><path d="M10.4 10.4 14 14"/>`, PANEL = `<rect x="1.500" y="2.500" width="13" height="11" rx="2.200"/><path d="M6 2.500v11"/><path class="way" d="M11.400 6 9.400 8l2 2"/>`, LIST = `<path d="M2 4h12M2 8h12M2 12h12"/>`;

const tall = groups => groups.reduce((sum, { links }) => sum + links.length + HEAD, 0);
const side = ({ groups }) => el("nav", { class: "side", "aria-label": "Contents", style: `--units:${tall(groups)};--half:${Math.max(tall(groups.slice(0, 2)), tall(groups.slice(2)))}` },
  el("div", { class: "top" },
    el("button", { class: "fold", type: "button", title: "Hide the contents", "aria-label": "Hide the contents", "aria-expanded": "true" }, icon(PANEL, 20), el("span", { class: "spine" }, el("span", null, "Contents"), el("b"))),
    el("button", { class: "list", type: "button", "aria-expanded": "false" }, icon(LIST), "Contents"),
    el("a", { class: "docs", href: "#top" }, "Docs"),
    el("a", { class: "home", href: "../", "aria-label": "Gemma" }, raw(logo()))),
  el("label", { class: "find" }, icon(LENS), el("input", { type: "search", placeholder: "Search", "aria-label": "Search the docs", autocomplete: "off", spellcheck: "false", enterkeyhint: "go" }), el("kbd", null, "/")),
  el("div", { class: "topics" }, el("div", { class: "all" }, groups.map(({ title, id, links }, i) => el("section", { style: `--tint:${TINTS[i]}` },
    el("a", { class: "group", href: "#" + id }, title),
    el("ul", null, links.map(({ slug, title, said }) => el("li", null, el("a", { href: "#" + slug, title: said }, el("b", null, title))))))))));

const heading = (tag, title) => el(tag, null, title.split(/(?<=[.]) /).flatMap((part, i) => [i > 0 && " ", el("span", null, part)]));
const paper = (...inner) => el("div", { class: "paper" }, inner);
async function topic(page, tint) {
  const plates = await page.several(page.plates), { opening, parts } = await page.told();
  return el("section", { class: "topic", id: page.slug, style: `--tint:${tint};--tall:${Math.round(160 + 0.76 * page.long)}px` },
    el("header", null, heading("h3", page.title), page.lead && el("p", { class: "lead" }, page.inline(page.lead.children))),
    plates.length > 0 && el("div", { class: "show" }, plates),
    opening,
    parts.length > 0 && el("div", { class: "rest" }, parts));
}

export async function sheet(all) {
  const { front, groups, pages } = all, told = words(front.lead.children);
  const { rings, defs, jack } = await plugs();
  all.files.set("docs/art/jack.svg", { text: jack });
  const papers = await Promise.all(groups.map(async ({ title, id, pages: listed }, i) => paper(
    el("section", { class: "chapter", id, style: `--tint:${TINTS[i]}` }, el("h2", null, title)),
    await Promise.all(listed.filter(({ slug }) => pages.has(slug)).map(({ slug }) => topic(pages.get(slug), TINTS[i]))),
  )));
  return el("html", { lang: "en" },
    el("head", null, raw(`<meta charset="utf-8">\n<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">`),
      el("title", null, "Gemma docs"), raw(html(el("meta", { name: "description", content: told })).replace("></meta>", ">")),
      raw(`<meta name="theme-color" content="#1a4470">\n<link rel="icon" href="../icon.svg">\n<link rel="preload" as="font" href="../fonts/besley.woff2" type="font/woff2" crossorigin>\n<link rel="preload" as="font" href="fonts/noto-regular.woff2" type="font/woff2" crossorigin>\n<link rel="preload" as="font" href="../fonts/cascadia.woff2" type="font/woff2" crossorigin>\n<link rel="stylesheet" href="docs.css"><link rel="stylesheet" href="card.css"><link rel="stylesheet" href="plate.css">${rings}\n<script src="fold.js"></script>\n<script type="module" src="reader.js"></script>`)),
    el("body", null, side(all),
      el("main", null,
        paper(el("section", { class: "intro", id: "top" },
          el("div", { class: "chapter cover", id: "book", style: "--tint:#2e1670" }, heading("h1", front.title)),
          el("header", null, el("p", { class: "lead" }, front.inline(front.lead.children))),
          el("div", { class: "show" }, await front.several(front.parts[0].ahead), await Promise.all(front.parts[0].rows.map(async ({ said, id, told, more }) => [el("h4", { id: id && front.to(id).slice(1) }, said), await front.several(told ? [told, ...more] : more)]))))),
        raw(defs),
        papers)));
}
