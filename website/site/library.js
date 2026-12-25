import { paper, wording } from "./flower.js";
import { play, rest, still } from "./films.js";
import { hold } from "./layer.js";
import { leave, level, visit } from "./way.js";

const $ = (at, from = document) => from.querySelector(at), $$ = (at, from = document) => [...from.querySelectorAll(at)];
export const { families, nodes } = await (await fetch("nodes.json")).json();
export const total = Object.keys(nodes).length;
const looks = { basics: ["cream", "knob"], data: ["sky", "folder"], math: ["yellow", "signs"], signals: ["pink", "pulse"], motion: ["violet", "pendulum"], devices: ["green", "keys"], graphics: ["orange", "picture"], scene: ["royal", "cube"], sound: ["red", "speaker"] };
for (const family of families) {
  [family.color, family.art] = looks[family.id];
  family.ids = family.groups.flatMap(([, ids]) => ids);
  for (const id of family.ids) nodes[id].family = family;
}
const starred = ["rigid-bodies", "force", "pose", "falloff", "oscillator", "instance"];
const roles = { "#e0661a": "has to be wired", "#14958a": "can also be set on the node", "#8b97a3": "can stay free" };

const root = document.documentElement, host = $("#library"), narrow = matchMedia("(max-width: 899px)");
const line = path => `<svg viewBox="0 0 18 18" aria-hidden="true"><path d="${path}"/></svg>`;
const signs = { shut: line("M4 4l10 10M14 4L4 14"), back: line("M11 3L5 9l6 6"), on: line("M7 3l6 6-6 6"), glass: `<svg viewBox="0 0 18 18" aria-hidden="true"><circle cx="7.500" cy="7.500" r="5"/><path d="M11.300 11.300L16 16"/></svg>` };
const tint = ({ color }) => `--tint:${paper[color]};--on:${wording(color)}`;
const square = family => `<i class="square${family.color === "cream" ? " pale" : ""}" style="${tint(family)}"></i>`;

host.innerHTML = `<div class="wall"><div class="rows" tabindex="-1"></div><div class="top"><button type="button" class="shut" aria-label="Close the library">${signs.shut}</button><label class="find">${signs.glass}<input type="search" placeholder="Search ${total} nodes" aria-label="Search ${total} nodes" enterkeyhint="search" autocomplete="off" autocapitalize="none" spellcheck="false"><button type="button" class="clear" aria-label="Clear the search" hidden>${signs.shut}</button></label></div>
<nav class="rail" aria-label="Families">${families.map(family => `<a href="#${family.id}" style="${tint(family)}">${square(family)}${family.name}</a>`).join("")}</nav></div><aside class="sheet" aria-label="About the node"></aside>`;
const rows = $(".rows", host), rail = $(".rail", host), sheet = $(".sheet", host), input = $("input", host), clear = $(".clear", host);

const tile = (id, slug) => {
  const node = nodes[id], one = slug ? node.ready.find(ready => ready.slug === slug) : node, file = slug ? `${id}-${slug}` : id;
  return `<li><a class="tile" href="#${node.family.id}/${id}${slug ? `/${slug}` : ""}"${one.film ? ` data-film="${file}"` : ""}><span class="shot"><img src="does/${file}.webp" width="1020" height="680" loading="lazy" decoding="async" alt=""></span><span class="called">${one.name}</span></a></li>`;
};
const grid = (items, kind = "") => `<ul class="grid ${kind}">${items.map(item => tile(...item.split("/"))).join("")}</ul>`;
const shelf = ({ id, name, about, groups }) => `<section class="family" data-id="${id}"><h2>${name}</h2>${about ? `<p>${about}</p>` : ""}${groups.map(([word, items]) => (word ? `<h3>${word}</h3>` : "") + grid(items)).join("")}</section>`;

let at = {}, standing = null, back = null, entered = 0;

function fill() {
  const words = input.value.toLowerCase().split(/\s+/).filter(Boolean), fits = (...said) => words.every(word => said.some(text => text.toLowerCase().includes(word)));
  const found = words.length ? families.map(family => {
    const items = family.ids.flatMap(id => [[id, nodes[id]], ...nodes[id].ready.map(one => [`${id}/${one.slug}`, one])]).filter(([, { name, about, tags }]) => fits(name, about, ...tags));
    const named = items.filter(([, { name }]) => fits(name));
    return { ...family, about: "", groups: [["", [...new Set([...named, ...items].map(([item]) => item))]]] };
  }).filter(({ groups: [[, items]] }) => items.length) : families;
  rows.innerHTML = found.map(shelf).join("") || `<section class="none"><h2>No node called “${input.value.trim().replace(/[<&]/g, "")}”</h2><p>Try a word for what it should do, like glow or random.</p></section>`;
  for (const entry of rail.children) entry.classList.toggle("away", !found.some(({ id }) => entry.hash === `#${id}`));
  clear.hidden = !words.length;
  if (words.length) rail.scrollLeft = 0;
  mark(); stand();
}
function stand() {
  const top = rows.scrollTop + (narrow.matches ? 20 : 84), all = $$(".family", rows), end = rows.scrollTop > 0 && rows.scrollTop >= rows.scrollHeight - rows.clientHeight - 4;
  const first = parseFloat(getComputedStyle(rows).paddingTop), next = input.value ? null : (end ? all.at(-1) : all.findLast(part => part.offsetTop - first <= top) ?? all[0])?.dataset.id;
  if (next === standing) return;
  standing = next;
  for (const entry of rail.children) {
    const on = entry.hash === `#${next}`;
    entry.classList.toggle("on", on); entry.toggleAttribute("aria-current", on);
    if (on) rail.scrollTo({ left: entry.offsetLeft - (rail.clientWidth - entry.offsetWidth) / 2, behavior: still ? "instant" : "smooth" });
  }
}
function jump(id, soft) {
  if (input.value) { input.value = ""; fill(); }
  const part = $(`.family[data-id="${id}"]`, rows), top = part ? part.offsetTop - parseFloat(getComputedStyle(rows).paddingTop) : 0, far = Math.abs(top - rows.scrollTop) > 3 * rows.clientHeight;
  rows.scrollTo({ top, behavior: soft && !far && !still ? "smooth" : "instant" });
  if (soft && far && !still) rows.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160 });
  stand();
}
const chosen = () => at.id && ($(`.tile[href="#${CSS.escape(at.path)}"]`, rows) ?? $(`.tile[href="#${at.family}/${at.id}"]`, rows));
function mark() {
  for (const old of $$(".tile.chosen", rows)) old.classList.remove("chosen");
  chosen()?.classList.add("chosen");
}
function reveal() {
  const spot = chosen()?.getBoundingClientRect(), room = rows.getBoundingClientRect();
  if (spot && (spot.top < room.top + 76 || spot.bottom > room.bottom - 30)) rows.scrollTop += spot.top - room.top - room.height * 0.35;
}

const jacks = ports => ports.map(({ name, color, kind, words }) => `<li style="--ring:${color}"><b>${name}</b>${kind ? ` <span>${kind}</span>` : ""}${words ? `<p>${words}</p>` : ""}</li>`).join("");
const side = (title, ports) => ports.length ? `<div class="side${ports.length > 4 ? " many" : ""}"><h3>${title}</h3><ul>${jacks(ports)}</ul></div>` : "";
const part = (title, inside) => `<section data-part="${title}"><h3>${title}</h3>${inside}</section>`;
function leaf({ id, slug, family }) {
  const made = document.createElement("article"), node = nodes[id], one = slug ? node.ready.find(ready => ready.slug === slug) : node, file = slug ? `${id}-${slug}` : id;
  const ready = node.ready.filter(other => other !== one).map(other => `${id}/${other.slug}`), known = Object.keys(roles).filter(color => node.inputs.some(port => port.color === color));
  made.className = "leaf"; made.tabIndex = -1;
  made.innerHTML = `<header><h2>${one.name}</h2>${slug ? `<a class="chip" href="#${family}/${id}">${square(node.family)}${node.name}</a>` : `<a class="chip" href="#${family}">${square(node.family)}${node.family.name}</a>`}</header><p class="says">${one.about}</p>
<div class="shot hero"><img src="does/${file}.webp" width="1020" height="680" alt="">${one.film ? `<video src="does/${file}.webm" muted playsinline loop preload="none"></video>` : ""}</div>`
    + (slug ? "" : `<div class="ports" data-part="Ports">${side("Input", node.inputs)}${side("Output", node.outputs)}</div>${known.length ? `<ul class="legend">${known.map(color => `<li style="--ring:${color}">${roles[color]}</li>`).join("")}</ul>` : ""}${part("On the canvas", `<img class="face" src="cards/${id}-large.avif" width="${node.w}" height="${node.h}" loading="lazy" alt="The node ${node.name} as it stands on the canvas">`)}`)
    + (ready.length ? part("Ready-made", grid(ready, "small")) : "") + (node.similar.length && !slug ? part("Similar", grid(node.similar, "small")) : "");
  return made;
}
const cover = () => {
  const made = document.createElement("article");
  made.className = "leaf cover";
  made.innerHTML = `<h2>${total} nodes</h2><p class="mouse">Point at a picture to see it move.</p><p class="mouse">Click it to read about it here.</p><p class="touch">Tap a picture to read about it here.</p><p>In Gemma, drag it onto the canvas to place it.</p><h3>In the films on this page</h3>${grid(starred, "small")}`;
  return made;
};
const neighbor = by => {
  if (at.slug) { const all = nodes[at.id].ready, next = all[all.findIndex(({ slug }) => slug === at.slug) + by]; return next && `${at.family}/${at.id}/${next.slug}`; }
  const seen = $$(".tile", rows).map(({ hash }) => hash.slice(1)), all = seen.includes(at.path) ? seen : families.flatMap(({ id, ids }) => ids.map(node => `${id}/${node}`));
  return all[all.indexOf(at.path) + by];
};
const named = path => { const [, id, slug] = path.split("/"); return slug ? nodes[id].ready.find(ready => ready.slug === slug).name : nodes[id].name; };

function turn(made = at.id ? leaf(at) : cover()) {
  const next = at.id && neighbor(1), parts = $$("[data-part]", made).map(({ dataset }) => dataset.part), film = $(".hero video", made);
  sheet.replaceChildren(made);
  if (at.id) sheet.insertAdjacentHTML("beforeend", `<div class="slim" aria-hidden="true"><b>${named(at.path)}</b></div><footer><button type="button" class="pill back"><i>${signs.back}</i>Back</button><nav aria-label="On this page">${parts.map(name => `<button type="button" data-to="${name}">${name === "On the canvas" ? "Canvas" : name}</button>`).join("")}</nav>${next ? `<a class="next" href="#${next}" data-instead>${named(next)}${signs.on}</a>` : ""}</footer>`);
  $(".slim", sheet)?.append($(".chip", made).cloneNode(true));
  made.addEventListener("scroll", () => follow(made), { passive: true });
  follow(made);
  if (film && !still) play(film);
}
function follow(made) {
  const slim = $(".slim", sheet), top = made.scrollTop, all = $$("[data-part]", made);
  if (!slim) return;
  slim.style.opacity = Math.max(0, Math.min(1, (top - 40) / 16));
  slim.inert = top < 48;
  const on = top <= 40 ? null : top >= made.scrollHeight - made.clientHeight - 4 ? all.at(-1) : all.findLast(one => one.offsetTop <= top + 200);
  for (const button of $$("[data-to]", sheet)) button.classList.toggle("on", button.dataset.to === on?.dataset.part);
}

const reel = Object.assign(document.createElement("video"), { muted: true, playsInline: true, preload: "auto" });
let rolling = null, waits = 0;
function roll(next, loop = true) {
  if (next === rolling) return;
  clearTimeout(waits);
  rest(reel); reel.remove(); rolling = null;
  if (!next?.dataset.film || still) return;
  rolling = next; reel.loop = loop; reel.src = `does/${next.dataset.film}.webm`;
  $(".shot", next).append(reel);
  play(reel);
}
const seen = tile => { const { top, bottom } = tile.getBoundingClientRect(); return tile.isConnected && top > 100 && bottom < innerHeight; };
function wander() {
  if (host.hidden || root.dataset.hand !== "touch" || at.id && narrow.matches) return;
  const all = $$(".tile[data-film]", rows).filter(seen);
  roll(all[(all.indexOf(rolling) + 1) % all.length], false);
}
reel.addEventListener("ended", () => { const was = rolling; if (was && !reel.loop) { roll(null); rolling = was; waits = setTimeout(wander, 500); } });
rows.addEventListener("scroll", () => {
  stand();
  if (root.dataset.hand !== "touch" || rolling && seen(rolling)) return;
  clearTimeout(waits); waits = setTimeout(() => { roll(null); wander(); }, 350);
}, { passive: true });
host.addEventListener("pointerover", ({ target, pointerType }) => {
  if (pointerType !== "mouse" || root.dataset.hand !== "mouse") return;
  const over = target.closest(".tile");
  clearTimeout(waits);
  if (over !== rolling) waits = setTimeout(() => roll(over), over ? 70 : 0);
});
host.addEventListener("pointerleave", () => { if (root.dataset.hand === "mouse") roll(null); });

const known = path => {
  const [family, id, slug] = path.split("/"), node = nodes[id], one = node?.ready.find(ready => ready.slug === slug);
  if (node) return { path: [node.family.id, id, one?.slug].filter(Boolean).join("/"), family: node.family.id, id, slug: one?.slug };
  return (family === "all" || looks[family]) && { path, family };
};
export function route(path, shown) {
  const next = known(path), was = at, open = !host.hidden;
  if (!next) return open && close(shown);
  at = next;
  if (!open) {
    back = document.activeElement; entered = level() - 1;
    hold(true, narrow.matches); host.hidden = false;
    if (!rows.firstChild) { columns(); fill(); }
    jump(next.family);
    if (!still && !shown) host.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160, easing: "ease-out" });
    if (root.dataset.hand === "mouse") input.focus({ preventScroll: true });
  } else if (!next.id && !was.id && next.family !== was.family) jump(next.family, true);
  sheet.classList.toggle("quick", !open || shown || still);
  host.classList.toggle("paged", !!next.id);
  $(".wall", host).inert = narrow.matches && !!next.id;
  mark();
  if (next.id) { if (!open || !narrow.matches) reveal(); roll(null); }
  if (!open || next.path !== was.path && (next.id || !narrow.matches)) {
    turn();
    if (open && was.id && !still) sheet.firstChild.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 140 });
  }
  if (!next.id) { const film = $(".hero video", sheet); if (film) rest(film); clearTimeout(waits); waits = setTimeout(wander, 600); }
  if (narrow.matches && next.id) sheet.firstChild.focus({ preventScroll: true });
}
function close(shown) {
  const gone = () => { host.hidden = true; sheet.replaceChildren(); };
  roll(null); at = {};
  hold(false);
  host.classList.remove("paged");
  if (still || shown) gone(); else host.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 140 }).finished.then(() => { if (!at.path) gone(); });
  back?.focus({ preventScroll: true });
}
const shut = () => leave("nodes", entered);
export const open = () => !host.hidden && !!at.path;
export function go(id) {
  if (!open()) return visit(id);
  jump(id, true);
  if (!at.id) visit(id, { instead: true });
}

function columns() {
  const pad = getComputedStyle(rows), room = rows.clientWidth - parseFloat(pad.paddingLeft) - parseFloat(pad.paddingRight), wish = innerWidth >= 1900 ? 236 : narrow.matches ? 158 : 124;
  rows.style.setProperty("--columns", Math.max(2, Math.round((room + 16) / (wish + 16))));
  const wide = sheet.clientWidth - (innerWidth < 1200 ? 40 : 64);
  sheet.style.setProperty("--columns", Math.max(3, Math.round((wide + 16) / ((innerWidth >= 1900 ? 130 : 104) + 16))));
}
new ResizeObserver(() => { if (!host.hidden) { columns(); stand(); } }).observe(host);

host.addEventListener("click", event => {
  const to = event.target.closest("a, button");
  if (!to || event.ctrlKey || event.metaKey || event.shiftKey) return;
  if (to.matches(".shut")) return shut();
  if (to.matches(".clear")) { input.value = ""; fill(); return input.focus(); }
  if (to.matches(".back")) return leave(at.slug ? `${at.family}/${at.id}` : at.family);
  if (to.dataset.to) { const made = sheet.firstChild, part = $(`[data-part="${to.dataset.to}"]`, made); return made.scrollTo({ top: part.offsetTop - 80, behavior: still ? "instant" : "smooth" }); }
  if (!to.hash) return;
  event.preventDefault();
  const path = to.hash.slice(1);
  if (to.closest(".rail")) return go(path);
  if (to.matches(".chip") && !path.includes("/")) { if (narrow.matches) leave(path, entered + 1); return jump(path, !narrow.matches); }
  visit(path, { instead: to.hasAttribute("data-instead") || at.id && rows.contains(to) });
});
input.addEventListener("input", () => { fill(); rows.scrollTop = 0; });
host.addEventListener("keydown", event => {
  const { key, target } = event, step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: "up", ArrowDown: "down" }[key];
  if (key === "Escape") { event.preventDefault(); if (input.value && !(narrow.matches && at.id)) { input.value = ""; fill(); } else if (narrow.matches && at.id) $(".back", sheet).click(); else shut(); return; }
  if (key === "Enter" && target === input) return $(".tile", rows)?.click();
  if (!step || !rows.contains(target) && target !== input || target === input && step !== "down") return;
  const all = $$(".tile", rows), now = all.indexOf(target);
  let next = all[now < 0 ? 0 : now + step];
  if (now >= 0 && typeof step === "string") {
    const from = target.getBoundingClientRect(), ahead = (step === "down" ? all.slice(now + 1) : all.slice(0, now).reverse()).filter(one => Math.abs(one.getBoundingClientRect().top - from.top) > 9), line = ahead[0]?.getBoundingClientRect().top;
    next = ahead.filter(one => Math.abs(one.getBoundingClientRect().top - line) < 9).sort((a, b) => Math.abs(a.getBoundingClientRect().left - from.left) - Math.abs(b.getBoundingClientRect().left - from.left))[0];
  }
  if (!next) return;
  event.preventDefault(); next.focus({ preventScroll: true });
  const spot = next.getBoundingClientRect(), room = rows.getBoundingClientRect();
  if (spot.top < room.top + 90 || spot.bottom > room.bottom - 40) rows.scrollBy({ top: spot.top - room.top - room.height * 0.35, behavior: "instant" });
});

let drag = null;
sheet.addEventListener("pointerdown", ({ pointerType, isPrimary, clientX, clientY, pointerId, timeStamp }) => {
  if (pointerType !== "touch" || !isPrimary || !narrow.matches || !at.id || clientX < 24 || clientX > innerWidth - 24) return;
  drag = { x: clientX, y: clientY, id: pointerId, from: timeStamp, by: 0, other: null };
});
sheet.addEventListener("pointermove", ({ pointerId, clientX, clientY }) => {
  if (drag?.id !== pointerId) return;
  const x = clientX - drag.x, y = clientY - drag.y;
  if (!drag.held) {
    if (Math.abs(x) < 10) { if (Math.abs(y) > 14) drag = null; return; }
    if (Math.abs(y) > Math.abs(x)) return drag = null;
    drag.held = true; drag.leaf = sheet.firstChild; sheet.setPointerCapture(pointerId); sheet.classList.add("dragged");
  }
  const by = x < 0 ? 1 : -1;
  if (by !== drag.by) {
    drag.other?.remove(); drag.by = by; drag.path = neighbor(by);
    drag.other = drag.path ? leaf(known(drag.path)) : null;
    if (drag.other) drag.leaf.after(drag.other);
  }
  drag.at = drag.other ? x : x * 0.25;
  drag.leaf.style.transform = `translateX(${drag.at}px)`;
  if (drag.other) drag.other.style.transform = `translateX(${drag.at + by * innerWidth}px)`;
});
function drop(event) {
  if (drag?.id !== event.pointerId) return;
  const { held, leaf: old, other, at: x, by, path, from } = drag;
  drag = null;
  if (!held) return;
  const goes = event.type === "pointerup" && other && (Math.abs(x) > innerWidth * 0.28 || Math.abs(x) / (event.timeStamp - from) > 0.45), end = goes ? -by * innerWidth : 0, time = still ? 0 : 200;
  const slide = (one, a, b) => one.animate([{ transform: `translateX(${a}px)` }, { transform: `translateX(${b}px)` }], { duration: time, easing: "cubic-bezier(.2, .7, .3, 1)", fill: "forwards" });
  if (other) slide(other, x + by * innerWidth, end + by * innerWidth);
  const stop = click => { click.preventDefault(); click.stopPropagation(); };
  sheet.addEventListener("click", stop, { capture: true, once: true }); setTimeout(() => sheet.removeEventListener("click", stop, true), 60);
  slide(old, x, end).finished.then(() => {
    sheet.classList.remove("dragged");
    if (goes) { visit(path, { instead: true }); return; }
    other?.remove(); old.style.transform = ""; for (const done of old.getAnimations()) done.cancel();
  });
}
sheet.addEventListener("pointerup", drop);
sheet.addEventListener("pointercancel", drop);
