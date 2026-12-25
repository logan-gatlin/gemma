import { Bench } from "./bench.js";
import { known, still } from "./pane.js";
import { atlas, reached } from "./atlas.js";
import { Cable } from "./cables.js";
import { ready } from "./gemma.js";
import { finder } from "./finder.js";
import { fits } from "./fits.js";
import { mends } from "./mend.js";
import { reels } from "./reel.js";
import { floors } from "./world.js";
import { peeks } from "./peeks.js";
import { tokens } from "./engine/script.js";

const $ = (at, from = document) => from.querySelector(at), $$ = (at, from = document) => [...from.querySelectorAll(at)];
const roomy = matchMedia("(min-width: 1180px)"), html = document.documentElement;
const examples = JSON.parse($("#examples").textContent), byId = new Map(examples.map(example => [example.id, example]));
const figures = $$(".example"), table = $(".table");

const wordsOf = new Map();
for (const example of examples) if (example.source) wordsOf.set(example.id, new Set(tokens(example.source).map(({ type, text }) => type === "string" ? text.slice(1, -1) : text)));
function speaks(example, said) {
  if (/^"?[\w$]+"?$/.test(said)) return wordsOf.get(example.id).has(said.replace(/"/g, ""));
  if (example.source.includes(said)) return true;
  const name = said.replace(/\(.*$/s, "");
  return /^[\w$]+(\.[\w$]+)*$/.test(name) && example.source.includes(name + "(");
}

const starts = new Map(figures.map(figure => {
  let from = figure;
  while (from.previousElementSibling?.matches(".example, .news, .wrong, .mend")) from = from.previousElementSibling;
  const said = from.previousElementSibling;
  return [figure, said?.matches("[data-ahead]") ? said.previousElementSibling ?? said : from];
}));
let desk, current;
const inline = new Map();
const near = new IntersectionObserver(seen => {
  if (html.classList.contains("wide")) return;
  for (const { target, isIntersecting } of seen) {
    if (isIntersecting && !inline.has(target)) {
      const bench = new Bench(target);
      inline.set(target, bench);
      bench.load(byId.get(target.id));
    }
    inline.get(target)?.shown(isIntersecting);
  }
}, { rootMargin: "300px 0px" });
for (const figure of figures) near.observe(figure);

function shape() {
  const wide = roomy.matches && figures.length > 0;
  html.classList.toggle("wide", wide);
  if (!table) return;
  table.hidden = !wide;
  for (const bench of inline.values()) bench.shown(!wide && bench.root.getBoundingClientRect().bottom > 0);
  if (wide) {
    if (!desk) {
      desk = new Bench(table);
      desk.painted = follow;
    }
    settle();
  } else desk?.shown(false);
}

function settle() {
  if (!html.classList.contains("wide")) return;
  const line = innerHeight * 0.46, top = figure => starts.get(figure).getBoundingClientRect().top, passed = figures.findLast(figure => top(figure) < line) ?? (top(figures[0]) < innerHeight * 1.7 ? figures[0] : undefined);
  table.hidden = !passed;
  desk.shown(!!passed);
  if (!passed || passed === current) return;
  current = passed;
  for (const figure of figures) figure.classList.toggle("on", figure === current);
  for (const strip of $$(".news")) strip.classList.toggle("on", strip.dataset.for === current.id);
  desk.load(byId.get(current.id));
}

function exampleOf(node) {
  const ahead = node.closest("[data-ahead]"), next = ahead && figures.find(figure => ahead.compareDocumentPosition(figure) & Node.DOCUMENT_POSITION_FOLLOWING);
  if (next) return next;
  const mended = node.closest(".mend"), before = mended ? document.getElementById(mended.dataset.for) : figures.findLast(figure => figure.compareDocumentPosition(node) & Node.DOCUMENT_POSITION_FOLLOWING);
  if (before || !figures.length) return before;
  let block = node.closest(".sheet > *");
  while (block && block !== starts.get(figures[0]) && !block.nextElementSibling?.matches("h2, h3")) block = block.nextElementSibling;
  return block === starts.get(figures[0]) ? figures[0] : undefined;
}
function wire() {
  for (const word of $$(".sheet [data-word]:not(.wired)")) if (!word.closest(".example")) {
    const figure = exampleOf(word);
    if (!figure || !byId.get(figure.id).source || !speaks(byId.get(figure.id), word.dataset.word)) continue;
    word.classList.add("wired");
    word.$figure = figure;
  }
}
wire();
document.addEventListener("saved", wire);

const over = document.createElementNS("http://www.w3.org/2000/svg", "svg");
over.setAttribute("class", "over");
over.setAttribute("aria-hidden", "true");
document.body.append(over);
const line = document.createElementNS("http://www.w3.org/2000/svg", "path");
line.setAttribute("class", "underline");
let pointed, lead;

function benchOf(word) {
  return html.classList.contains("wide") ? desk : inline.get(word.$figure);
}
async function point(word) {
  if (pointed === word) return;
  if (pointed) leave();
  const bench = benchOf(word);
  if (!bench?.desk) return;
  pointed = word;
  word.classList.add("lit");
  if (bench === desk && word.$figure !== current && !word.closest(".news")) {
    current = word.$figure;
    table.hidden = false;
    for (const figure of figures) figure.classList.toggle("on", figure === current);
    await bench.load(byId.get(current.id));
    if (pointed !== word) return;
  }
  bench.pinned = word;
  const { parts, lines } = bench.point(word.dataset.word);
  word.$aim = parts[0] ? { part: parts[0] } : lines.size ? { line: Math.min(...lines) } : null;
  follow();
}
function leave() {
  if (!pointed) return;
  const bench = benchOf(pointed);
  pointed.classList.remove("lit");
  pointed = undefined;
  if (bench) {
    bench.pinned = undefined;
    bench.light();
  }
  lead?.remove();
  lead = undefined;
  line.remove();
}
function follow() {
  if (!pointed?.$aim || !html.classList.contains("wide") || !desk) return;
  const { part, line: number } = pointed.$aim, sheet = pointed.closest(".sheet").getBoundingClientRect(), word = [...pointed.getClientRects()].at(-1);
  let to;
  if (part?.isConnected) {
    const box = part.getBoundingClientRect(), round = part.classList.contains("jack");
    to = round ? [box.left + box.width / 2, box.top + box.height / 2] : [box.left + 1, box.top + box.height / 2];
  } else if (part) {
    pointed.$aim = { part: desk.targets(pointed.dataset.word)[0] };
    return pointed.$aim.part && follow();
  } else {
    const row = desk.pane.text.children[number - 1]?.getBoundingClientRect(), box = desk.pane.scroller.getBoundingClientRect();
    if (!row) return;
    to = [box.left + 6, Math.max(box.top + 10, Math.min(box.bottom - 10, row.top + row.height / 2))];
  }
  const from = [sheet.right - 1, word.bottom - 1];
  line.setAttribute("d", `M${word.left} ${from[1]}H${from[0]}`);
  if (!line.isConnected) over.append(line);
  lead ??= new Cable(over);
  lead.lay(from, to);
}
document.addEventListener("pointerover", event => {
  if (event.pointerType === "touch") return;
  const word = event.target.closest?.(".wired");
  if (word) point(word); else if (pointed && document.activeElement !== pointed) leave();
});
document.addEventListener("focusin", ({ target }) => { if (target.matches(".wired")) point(target); });
document.addEventListener("focusout", ({ target }) => { if (target === pointed) leave(); });
document.addEventListener("click", event => {
  const word = event.target.closest(".wired");
  if (html.classList.contains("wide")) return word && !word.matches("a") && point(word);
  if (!word || word.closest(".example")) return !event.target.closest(".drawer") && shut();
  event.preventDefault();
  if (word === held?.word) return shut();
  pull(word);
}, true);
addEventListener("keydown", ({ key }) => { if (key === "Escape") shut(); });

let held;
function shut() {
  if (!held) return;
  const { bench, box, hole, word } = held;
  held = undefined;
  hole.replaceWith(bench.bed);
  bench.most = undefined;
  bench.pinned = undefined;
  bench.light();
  bench.shown(bench.root.getBoundingClientRect().bottom > 0);
  word.classList.remove("lit");
  box.remove();
}
async function pull(word) {
  shut();
  const { $figure: figure } = word;
  if (!inline.has(figure)) {
    const bench = new Bench(figure);
    inline.set(figure, bench);
    await bench.load(byId.get(figure.id));
  }
  const bench = inline.get(figure), box = document.createElement("div"), hole = document.createElement("div"), told = known[word.dataset.name];
  hole.style.height = bench.bed.offsetHeight + "px";
  box.className = "drawer";
  bench.bed.replaceWith(hole);
  bench.most = innerHeight * 0.34;
  box.append(bench.bed);
  held = { bench, box, hole, word };
  word.classList.add("lit");
  document.body.append(box);
  bench.shown(true);
  bench.fitted();
  bench.pinned = word;
  const { lines } = bench.point(word.dataset.word), rows = [...bench.pane.rows].filter((_, i) => lines.has(i + 1)).slice(0, 4);
  if (rows.length) {
    const glass = document.createElement("pre");
    glass.className = "glass";
    glass.append(...rows.map(row => row.cloneNode(true)));
    box.append(glass);
  }
  if (told) {
    const about = document.createElement("p"), more = document.createElement("a");
    Object.assign(more, { href: told.to, textContent: told.on });
    about.append(told.said + " ", more);
    box.append(about);
  }
  await new Promise(requestAnimationFrame);
  if (held?.box !== box) return;
  const { top, bottom } = word.getBoundingClientRect(), high = top - 64, low = bottom + 14 - (innerHeight - box.offsetHeight);
  if (high < 0 || low > 0) scrollBy({ top: high < 0 ? high : Math.min(high, low), behavior: still.matches ? "instant" : "smooth" });
}

const nav = $(".ports"), stops = nav ? $$("a", nav).map(link => ({ link, heading: document.getElementById(decodeURIComponent(link.hash.slice(1))) })) : [];
let here;
const section = $(".section");
function reading() {
  if (!stops.length) return;
  const line = innerHeight * 0.32, now = stops.findLast(({ heading }) => heading.getBoundingClientRect().top < line);
  if (now === here) return;
  here?.link.removeAttribute("aria-current");
  now?.link.setAttribute("aria-current", "true");
  here = now;
  if (section) section.firstChild.textContent = now ? now.link.textContent : "On this page";
  reached(now?.heading);
  const cord = $(".cord", nav), jack = now && $(".jack", now.link);
  cord.classList.toggle("in", !!now);
  if (jack) cord.style.translate = `0 ${jack.getBoundingClientRect().top - nav.getBoundingClientRect().top}px`;
}

if (section) {
  const opened = on => {
    nav.classList.toggle("open", on);
    section.setAttribute("aria-expanded", on);
    if (on) (here?.link ?? stops[0].link).scrollIntoView({ block: "center" });
  };
  section.hidden = false;
  section.addEventListener("click", () => opened(!nav.classList.contains("open")));
  document.addEventListener("click", ({ target }) => { if (target.closest(".ports a") || !target.closest(".ports, .section")) opened(false); });
  addEventListener("keydown", ({ key }) => { if (key === "Escape") opened(false); });
}
if (/iPhone|iPad|iPod/.test(navigator.userAgent) || navigator.platform === "MacIntel" && navigator.maxTouchPoints > 1) $("meta[name=viewport]").content += ", maximum-scale=1";

let asked = false;
function moved() {
  if (asked) return;
  asked = true;
  requestAnimationFrame(() => {
    asked = false;
    settle();
    reading();
    follow();
  });
}
addEventListener("scroll", moved, { passive: true });
addEventListener("resize", moved);
roomy.addEventListener("change", () => { shut(); leave(); shape(); moved(); });

shape();
moved();
ready().then(moved).catch(() => {});
const loads = [finder(), atlas()];
const early = () => setTimeout(() => { for (const load of loads) load(); }, 600);
if (document.readyState === "complete") early(); else addEventListener("load", early);
peeks();
floors(byId);
reels(byId);
mends(byId);
fits();
