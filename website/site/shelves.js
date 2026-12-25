import { badge, flower, paper } from "./flower.js";
const $ = (at, from = document) => from.querySelector(at), still = matchMedia("(prefers-reduced-motion: reduce)").matches;
const looks = { graphics: ["yellow", "picture"], scene: ["green", "cube"], motion: ["pink", "pendulum"], sound: ["orange", "speaker"], devices: ["sky", "keys"], basics: ["red", "knob"], data: ["yellow", "folder"], math: ["green", "signs"], signals: ["pink", "pulse"] };
const section = $("#cards"), shelves = $("#shelves"), bed = $("#bed"), large = $("#large"), wide = matchMedia("(min-width: 1180px)");
const { families, cards } = await (await fetch("cards/cards.json")).json();
for (const family of families) { const [color, art] = looks[family.id]; Object.assign(family, { color, art, ids: family.groups.flatMap(([, ids]) => ids) }); }
const total = Object.keys(cards).length;

const petals = pick => [families.map(family => ({ id: family.id, word: family.name, more: String(family.ids.length), color: family.color, art: family.art, href: `#${family.id}`, says: `${family.name}, ${family.ids.length} cards`, pick: () => pick(family.id) })), { id: "all", word: "cards", more: String(total), color: "cream", href: "#all", says: `All ${total} cards`, pick: () => pick("all") }];
const big = flower(...petals(id => location.hash === `#${id}` ? go("cards") : go(id)), { still });
bed.replaceChildren(big.el);
new IntersectionObserver((seen, watch) => { if (seen.some(({ isIntersecting }) => isIntersecting)) { big.open(); watch.disconnect(); } }, { threshold: 0.35 }).observe(bed);
const bud = families.map(({ color }, i) => `<path d="M0 0C5 -5 7 -13 0 -18C-7 -13 -5 -5 0 0Z" fill="${paper[color]}" stroke="#14161b" stroke-width="1" transform="rotate(${40 * i})"/>`).join("") + `<circle r="5.500" fill="#f7edd8" stroke="#14161b"/>`;
$(".bud").innerHTML = bud;

const line = path => `<svg viewBox="0 0 18 18" aria-hidden="true"><path d="${path}"/></svg>`;
let shown = null, card = null, steps = 0, fresh = true;
const go = id => { if (`#${id}` !== location.hash) { steps++; history.pushState(null, "", `#${id}`); } route(true); };
function route(moves) {
  const [part, name] = location.hash.slice(1).split("/"), next = part === "all" || looks[part] ? part : null;
  if (!next && part && part !== "cards") return large.close();
  if (next !== shown || (moves && !name)) turn(next, moves && (next || part === "cards"));
  if (cards[name] && next) enlarge(name); else if (large.open) large.close();
}
addEventListener("popstate", () => route(false));
addEventListener("hashchange", () => route(true));

function turn(next, moves) {
  const from = bed.getBoundingClientRect(), was = shown;
  shown = next;
  section.classList.toggle("picked", !!next);
  big.pick(next);
  if (next !== was) { shelves.replaceChildren(...families.filter(({ id }) => next === "all" || id === next).map(stock)); lay(); hide(); }
  if (!moves) return;
  const anchor = next && !wide.matches ? shelves : section, top = anchor.getBoundingClientRect().top + scrollY - (next && !wide.matches ? 44 : 48);
  scrollTo({ top, behavior: still || fresh || (was && next && wide.matches) ? "instant" : "smooth" });
  if (next !== was && !still && !fresh) {
    const to = bed.getBoundingClientRect();
    if (Math.abs(to.width - from.width) > 2) bed.animate([{ transformOrigin: "0 0", transform: `translate(${from.left - to.left}px, ${from.top - to.top}px) scale(${from.width / to.width})` }, { transformOrigin: "0 0", transform: "none" }], { duration: 340, easing: "cubic-bezier(.3, .1, .2, 1)" });
    if (next) shelves.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 200, delay: was ? 0 : 90, fill: "backwards", easing: "ease-out" });
  }
}

function stock(family) {
  const part = document.createElement("section");
  part.className = "family"; part.family = family;
  part.innerHTML = `<header class="name"><button type="button" class="other" aria-label="Other shelves">${badge(family)}<svg class="bud" viewBox="-19 -19 38 38" aria-hidden="true">${bud}</svg></button><div><h3>${family.name}</h3><p>${family.does}.</p></div><p class="many">${family.ids.length} cards<button type="button" class="round" data-shut aria-label="Close the shelf">${line("M4 4l10 10M14 4L4 14")}</button></p></header><div class="board">${family.groups.map(([name]) => `<div class="group">${name ? `<h4>${name}</h4>` : ""}</div>`).join("")}</div>`;
  part.items = family.groups.map(([, ids]) => ids.map(id => {
    const { name, does, w, h } = cards[id], item = document.createElement("li");
    item.innerHTML = `<a href="#${family.id}/${id}"><img src="cards/${id}.avif" width="${w}" height="${h}" loading="lazy" decoding="async" alt=""><span><b>${name}</b>${does}</span></a>`;
    item.id = id;
    return item;
  }));
  return part;
}
let room = 0;
function lay() {
  const small = innerWidth <= 860, scale = small ? 0.42 : 0.44, gap = small ? 16 : 24, least = small ? Math.floor((shelves.clientWidth - gap) / 2) : 168;
  room = shelves.clientWidth;
  for (const part of shelves.children) part.items.forEach((items, i) => {
    const rows = [[]];
    let used = 0;
    for (const item of items) {
      const { w, h } = cards[item.id], full = Math.round(w * scale), broad = Math.min(room, small && full < least * 1.3 ? least : 1e4, full), space = Math.min(room, Math.max(least, broad)), img = $("img", item);
      img.style.width = broad + "px"; img.style.aspectRatio = `${w} / ${h}`; item.style.width = space + "px"; item.style.setProperty("--gap", gap + "px");
      if (used + space > room && rows.at(-1).length) { rows.push([]); used = 0; }
      rows.at(-1).push(item); used += space + gap;
    }
    const wide = item => parseFloat(item.style.width);
    if (rows.length > 1 && rows.at(-1).length === 1 && rows.at(-2).length > 2 && wide(rows.at(-2).at(-1)) + gap + wide(rows.at(-1)[0]) <= room) rows.at(-1).unshift(rows.at(-2).pop());
    const group = part.children[1].children[i];
    for (const old of group.querySelectorAll("ul")) old.remove();
    group.append(...rows.map(row => { const list = document.createElement("ul"); list.className = "shelf"; list.style.columnGap = gap + "px"; list.append(...row); return list; }));
  });
}
new ResizeObserver(() => { if (shown && shelves.clientWidth !== room) lay(); }).observe(shelves);
addEventListener("scroll", () => {
  if (shown !== "all") return;
  const near = [...shelves.children].findLast(part => part.getBoundingClientRect().top < innerHeight * 0.4);
  big.pick(near && near !== shelves.firstChild || scrollY > section.offsetTop + 60 ? (near ?? shelves.firstChild).family.id : "all");
}, { passive: true });

const show = (host, id, film = cards[id].film) => {
  host.innerHTML = `<img src="does/${id}.webp" alt="">` + (film ? `<video src="does/${id}.webm" muted playsinline loop preload="auto"${still ? " controls" : ""}></video>` : "");
  if (film && !still) $("video", host).play().catch(() => {});
};
const reel = document.createElement("div"); reel.id = "reel"; reel.innerHTML = `<div class="print"></div>`; document.body.append(reel);
let pointed = null, rest = "";
const hide = () => { pointed = null; reel.classList.remove("on"); $("video", reel)?.pause(); };
addEventListener("pointermove", event => {
  const moved = rest !== (rest = `${event.clientX} ${event.clientY}`);
  if (!moved || !shelves.contains(event.target)) return;
  const item = event.target.closest("li"), id = item?.id;
  if (event.pointerType !== "mouse" || id === pointed) return;
  if (!id || !cards[id].seen) return hide();
  pointed = id;
  const box = $("img", item).getBoundingClientRect(), right = box.right + 296 < document.documentElement.clientWidth;
  reel.style.left = scrollX + (right ? box.right - 10 : box.left - 290) + "px";
  reel.style.top = scrollY + Math.max(56, Math.min(innerHeight - 214, box.top + box.height / 2 - 105)) + "px";
  show(reel.firstChild, id); reel.classList.add("on");
});
shelves.addEventListener("pointerleave", hide);
shelves.addEventListener("click", event => {
  if (event.target.closest(".other")) { const { left, bottom } = event.target.closest(".other").getBoundingClientRect(); return bloom(left + scrollX, bottom + scrollY); }
  if (event.target.closest("[data-shut]")) return go("cards");
  const link = event.target.closest("li a");
  if (link && !event.ctrlKey && !event.metaKey && !event.shiftKey) { event.preventDefault(); hide(); go(link.hash.slice(1)); }
});

const listed = (title, ports) => ports.length ? `<div><h3>${title}</h3><dl class="${ports.length < 5 ? "few" : ""}">${ports.map(([name, says]) => `<div><dt>${name}</dt><dd>${says}</dd></div>`).join("")}</dl></div>` : "";
function enlarge(id) {
  const { name, does, W, H, seen, takes, gives, ready } = cards[id], family = families.find(({ ids }) => ids.includes(id));
  card = id;
  large.innerHTML = `<div class="turn"><button type="button" class="round" data-by="-1" aria-label="The card before">${line("M11 3L5 9l6 6")}</button><button type="button" class="round" data-by="1" aria-label="The next card">${line("M7 3l6 6-6 6")}</button><button type="button" class="round" data-shut aria-label="Close">${line("M4 4l10 10M14 4L4 14")}</button></div>
<div class="leaf"><div class="stand"><img src="cards/${id}-large.avif" width="${W}" height="${H}" alt="The card ${name}"></div><div class="told"><p class="from">${badge(family)}${family.name}</p><h2 id="large-name">${name}</h2><p>${does}.</p>${seen ? `<div class="print"></div>` : ""}</div>
<div class="ports">${listed("Goes in", takes)}${listed("Comes out", gives)}</div>${ready.length ? `<div class="ready"><h3>Ready-made</h3><p>The library also has these, already set up.</p><ul>${ready.map(([name, slug, film]) => `<li><div class="print"${film ? ` data-film="${slug}"` : ""}><img src="does/${slug}.webp" loading="lazy" alt=""></div>${name}</li>`).join("")}</ul></div>` : ""}</div>`;
  for (const film of large.querySelectorAll("[data-film]")) show(film, film.dataset.film, true);
  if (seen) show($(".print", large), id);
  large.scrollTop = 0;
  if (!large.open) large.showModal();
}
const shut = () => { if (steps > 0) { steps--; history.back(); } else { history.replaceState(null, "", `#${shown}`); route(false); } };
const step = by => { const list = shown === "all" ? families.flatMap(({ ids }) => ids) : families.find(({ id }) => id === shown).ids, next = list[(list.indexOf(card) + by + list.length) % list.length]; history.replaceState(null, "", `#${shown}/${next}`); enlarge(next); };
large.addEventListener("cancel", event => { event.preventDefault(); shut(); });
large.addEventListener("click", event => {
  const button = event.target.closest("button");
  if (event.target === large || button?.hasAttribute("data-shut")) shut();
  else if (button) { const by = button.dataset.by; step(+by); $(`[data-by="${by}"]`, large).focus(); }
});
large.addEventListener("keydown", event => { const by = { ArrowLeft: -1, ArrowRight: 1 }[event.key]; if (by) { event.preventDefault(); step(by); } });
large.addEventListener("close", () => { large.replaceChildren(); document.getElementById(card)?.querySelector("a").focus({ preventScroll: true }); });

const menu = document.createElement("div"); menu.id = "menu"; document.body.append(menu);
let open = null, back = null;
function fold() { const old = open; open = null; if (!old) return; if (menu.contains(document.activeElement)) back?.focus({ preventScroll: true }); old.close(); setTimeout(() => { if (!open) menu.replaceChildren(); }, still ? 0 : 260); }
function bloom(x, y) {
  const made = flower(...petals(id => { fold(); go(id); }), { still }), room = Math.min(made.reach, innerWidth / 2 - 4);
  menu.replaceChildren(made.el); menu.style.setProperty("--reach", room);
  menu.style.left = Math.max(room, Math.min(document.documentElement.clientWidth - room, x)) + "px"; menu.style.top = Math.max(scrollY + 48 + room, Math.min(scrollY + innerHeight - room, y)) + "px";
  open = made; if (shown) made.pick(shown); made.open();
}
addEventListener("contextmenu", event => {
  if (large.open || event.target.closest("a, code, pre")) return;
  event.preventDefault();
  if (open && menu.contains(event.target)) return fold();
  bloom(event.pageX, event.pageY);
  if (!event.pointerType) { back = document.activeElement; $("a", menu).focus({ preventScroll: true }); }
});
addEventListener("pointerdown", event => { if (open && !menu.contains(event.target)) fold(); }, true);
addEventListener("keydown", event => { if (event.key === "Escape") fold(); });
if (location.hash) route(true);
fresh = false;
