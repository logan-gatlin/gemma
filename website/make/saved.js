const KEY = "gemma-place", docs = location.pathname.startsWith("/docs"), here = () => location.pathname.replace(/(index)?\.html$/, "").replace(/^\/index$/, "/");
const get = async () => {
  const page = new DOMParser().parseFromString(await (await fetch(location.pathname)).text(), "text/html");
  page.querySelector('meta[name="turn"]')?.remove();
  return page;
};
const films = () => [...document.querySelectorAll("main video")], folds = () => [...document.querySelectorAll("main details")], rolls = () => [...document.querySelectorAll(".library, .library *")].filter(({ scrollTop, scrollLeft }) => scrollTop || scrollLeft);
const way = one => {
  const steps = [];
  for (; one !== document.body; one = one.parentElement) steps.unshift([...one.parentElement.children].indexOf(one) + 1);
  return "body" + steps.map(n => ` > :nth-child(${n})`).join("");
};
function again() {
  if (docs) return location.reload();
  const state = { page: here(), y: scrollY, films: films().map(({ currentTime }) => currentTime), folds: folds().map(({ open }) => open), rolls: rolls().map(one => [way(one), one.scrollLeft, one.scrollTop]) };
  try { sessionStorage.setItem(KEY, JSON.stringify(state)); } catch {}
  location.reload();
}
function restored({ y, films: times, folds: opened, rolls }) {
  for (const [i, film] of films().entries()) if (times[i]) {
    const seek = () => { film.currentTime = times[i]; };
    if (film.readyState) seek(); else film.addEventListener("loadedmetadata", seek, { once: true });
  }
  for (const [i, fold] of folds().entries()) if (opened[i]) fold.open = true;
  history.scrollRestoration = "manual";
  let moved = false;
  for (const kind of ["wheel", "touchstart", "keydown", "pointerdown"]) addEventListener(kind, () => { moved = true; }, { once: true, passive: true });
  for (const wait of [0, 60, 300]) setTimeout(() => {
    if (moved) return;
    for (const [at, left, top] of rolls) document.querySelector(at)?.scrollTo({ left, top, behavior: "instant" });
    if (!document.documentElement.classList.contains("held")) scrollTo({ top: y, behavior: "instant" });
  }, wait);
}

const wired = "script, link, style, video, button, svg, [id], [data-project], [data-install]";
const inside = (node, test) => node.nodeType === 1 && (node.matches(test) || !!node.querySelector(test));
function morphed(old, now) {
  const work = [];
  const walk = (was, is, live) => {
    if (was.isEqualNode(is)) return true;
    if (!live || was.nodeType !== is.nodeType || was.nodeName !== live.nodeName || was.nodeName !== is.nodeName) return false;
    if (was.nodeType !== 1) { work.push(() => { live.data = is.data; }); return true; }
    if (was.matches("script, link, video, source")) return false;
    for (const { name } of [...was.attributes, ...is.attributes]) if (was.getAttribute(name) !== is.getAttribute(name)) {
      if (name === "id" || name.startsWith("data-")) return false;
      const value = is.getAttribute(name);
      work.push(() => value === null ? live.removeAttribute(name) : live.setAttribute(name, value));
    }
    const [a, b, c] = [was, is, live].map(one => [...one.childNodes]), more = c.splice(a.length);
    if (a.length > c.length || a.some((one, i) => one.nodeName !== c[i].nodeName)) return a.length === b.length && a.every((one, i) => one.isEqualNode(b[i]));
    if (a.length === b.length && a.every((one, i) => one.nodeName === b[i].nodeName)) return a.every((one, i) => walk(one, b[i], c[i]));
    const kept = new Map(), like = one => one.nodeType === 1 && `${one.nodeName}#${one.id}.${one.className}`;
    let from = 0;
    for (const one of b) {
      let at = a.findIndex((old, i) => i >= from && old.isEqualNode(one));
      if (at < 0 || one.nodeType !== 1 && a.slice(from, at).some(old => old.nodeType === 1)) at = like(one) ? a.findIndex((old, i) => i >= from && like(old) === like(one) && !b.some(other => other.isEqualNode(old))) : -1;
      if (at < 0) continue;
      if (!walk(a[at], one, c[at])) return false;
      kept.set(one, c[at]);
      from = at + 1;
    }
    const left = new Set(kept.values());
    if (b.some(one => !kept.has(one) && inside(one, wired)) || a.some((one, i) => !left.has(c[i]) && inside(one, wired))) return false;
    work.push(() => live.replaceChildren(...b.map(one => kept.get(one) ?? document.importNode(one, true)), ...more));
    return true;
  };
  if (!walk(old.documentElement, now.documentElement, document.documentElement)) return false;
  for (const step of work) step();
  return true;
}

function relaid(old, next) {
  const $$ = (at, from) => [...from.querySelectorAll(at)], parts = ".entry, .show > *, header", [was, live] = [old, document].map(from => new Map($$(".paper > *", from).map(one => [one.id, one]))), fresh = [];
  const made = one => {
    const before = was.get(one.id);
    if (before?.isEqualNode(one)) return live.get(one.id);
    const made = document.importNode(one, true), known = new Set(before ? $$(parts, before).map(({ textContent }) => textContent) : []);
    fresh.push(...$$(parts, made).filter(({ textContent }) => !known.has(textContent)));
    return made;
  };
  dispatchEvent(new CustomEvent("saved", { detail() {
    const papers = $$(".paper", document), sheets = $$(".paper", next);
    for (const extra of papers.splice(sheets.length)) extra.remove();
    for (const [i, sheet] of sheets.entries()) {
      if (!papers[i]) papers[i - 1].after(papers[i] = document.importNode(sheet));
      papers[i].replaceChildren(...[...sheet.children].map(made));
    }
    const [before, now, side] = [old, next, document].map(from => from.querySelector(".side"));
    if (before.isEqualNode(now)) return;
    side.style.cssText = now.style.cssText;
    side.querySelector(".all").replaceWith(document.importNode(now.querySelector(".all"), true));
  } }));
  for (const one of fresh) one.animate({ backgroundColor: ["#ffc52e90", "#ffc52e00"] }, { duration: 700, easing: "ease-in" });
}

const rooted = (css, from) => css.replace(/url\("?([^")]+)"?\)/g, (all, to) => /^(data:|#)/.test(to) ? all : `url("${new URL(to, from)}")`);
const FACES = /@font-face\s*\{[^}]*\}/g, faces = document.createElement("style"), swapped = new Map();
const linked = () => [...document.querySelectorAll('link[rel="stylesheet"]')];
for (const { sheet } of linked()) for (const rule of sheet?.cssRules ?? []) if (rule instanceof CSSFontFaceRule) faces.textContent += rooted(rule.cssText, sheet.href) + "\n";
document.head.append(faces);
function dressed(path, body) {
  const link = linked().find(({ href }) => new URL(href).pathname === path);
  if (!link) return;
  let own = swapped.get(path);
  if (!own) {
    swapped.set(path, own = document.createElement("style"));
    link.after(own);
  }
  own.textContent = rooted(body.replace(FACES, ""), link.href);
  link.disabled = true;
}

let before = new Promise(done => addEventListener("load", () => setTimeout(() => done(get()), 500))), turn = document.querySelector('meta[name="turn"]')?.content, note, queue = Promise.resolve();
try {
  const kept = JSON.parse(sessionStorage.getItem(KEY));
  sessionStorage.removeItem(KEY);
  if (kept?.page === here()) addEventListener("DOMContentLoaded", () => restored(kept), { once: true });
} catch {}

function fault(said) {
  note?.remove();
  note = said && Object.assign(document.createElement("p"), { className: "wrong", textContent: said });
  if (!note) return;
  note.style.cssText = "position:fixed;z-index:99;left:16px;right:16px;bottom:16px;max-width:none;margin:0;padding:12px 16px;background:#b3261e;color:#fff;font:14px/1.4 monospace";
  document.body.append(note);
}

async function hear({ hello, again: whole, css, body, html, file, calm, fault: wrong, turn: now }) {
  if (whole || hello && now !== turn) return again();
  if (hello) return;
  turn = now;
  if (wrong) fault(wrong);
  else if (calm) fault();
  else if (css) dressed(css, body);
  else if (html === here()) {
    const [old, next] = [await before, await get()];
    if (docs) relaid(old, next); else if (!morphed(old, next)) return again();
    before = Promise.resolve(next);
  } else if (file && (!docs || /^\/(docs|engine|fonts)\/|^\/(icon|stage|shapes|roll|flower|still|art\/chapters)/.test(file))) {
    if (/\.woff2$/.test(file)) await fetch(file, { cache: "reload" });
    again();
  }
}

let news;
function connect() {
  news?.close();
  news = new EventSource("/saved");
  news.onmessage = ({ data }) => { queue = queue.then(() => hear(JSON.parse(data))).catch(again); };
}
if (!document.hidden) connect();
document.addEventListener("visibilitychange", () => { if (document.hidden) news?.close(); else connect(); });
