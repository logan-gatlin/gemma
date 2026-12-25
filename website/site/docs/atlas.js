import { still } from "./pane.js";

const $ = (at, from = document) => from.querySelector(at), $$ = (at, from = document) => [...from.querySelectorAll(at)];
const listed = matchMedia("(max-width: 1100px), (hover: none)"), KEY = "gemma-docs", page = document.body.dataset.page;

export const memory = {
  held: (() => { try { return JSON.parse(localStorage.getItem(KEY)) ?? {}; } catch { return {}; } })(),
  read(slug) { return !!this.held.read?.includes(slug); },
  keep(change) {
    Object.assign(this.held, change);
    try { localStorage.setItem(KEY, JSON.stringify(this.held)); } catch {}
    lamps();
  },
  forget() {
    this.held = {};
    try { localStorage.removeItem(KEY); } catch {}
    lamps();
  },
};

function lamps(root = document) {
  for (const stop of $$("[data-page].stop", root)) {
    const read = memory.read(stop.dataset.page);
    stop.classList.toggle("read", read);
    stop.classList.toggle("here", stop.dataset.page === page);
    if (read) stop.setAttribute("aria-description", "Read"); else stop.removeAttribute("aria-description");
  }
  for (const tally of $$(".tally", root)) {
    const all = $$(".map a.stop", root).length, read = $$(".map a.stop.read", root).length;
    tally.hidden = !read;
    tally.firstChild.data = `${read} of ${all} read. This browser remembers it, nobody else. `;
  }
}

function pointing(map) {
  const cables = $$(".cable", map), stops = new Map($$(".stop", map).map(stop => [stop.dataset.page, stop]));
  const clear = () => {
    map.classList.remove("pointed");
    for (const one of $$(".near, .on", map)) one.classList.remove("near", "on");
  };
  const point = stop => {
    clear();
    const { page } = stop.dataset, near = new Set([page]);
    const before = slug => { for (const { dataset: { from, to } } of cables) if (to === slug && !near.has(from)) { near.add(from); before(from); } };
    before(page);
    const above = new Set(near);
    for (const cable of cables) {
      const { from, to } = cable.dataset, on = above.has(from) && above.has(to) || from === page;
      cable.classList.toggle("on", on);
      if (on) near.add(to);
    }
    for (const slug of near) stops.get(slug)?.classList.add("near");
    map.classList.add("pointed");
  };
  map.addEventListener("pointerover", ({ target, pointerType }) => {
    if (pointerType === "touch") return;
    const stop = target.closest(".stop");
    if (stop) point(stop); else clear();
  });
  map.addEventListener("pointerleave", clear);
  map.addEventListener("focusin", ({ target }) => { if (target.matches(".stop:focus-visible")) point(target); });
  map.addEventListener("focusout", clear);
}

function tallied(map) {
  const line = document.createElement("p"), button = document.createElement("button");
  line.className = "tally";
  Object.assign(button, { type: "button", textContent: "Forget it" });
  button.addEventListener("click", () => memory.forget());
  line.append("", button);
  line.hidden = true;
  map.after(line);
}

let room, coming;
function hung(told) {
  room.replaceChildren(document.importNode($(".map", new DOMParser().parseFromString(told, "text/html")), true));
  const map = $(".map", room);
  pointing(map);
  tallied(map);
  if (room.open) shown();
}
function load() {
  if (!room) {
    room = document.createElement("dialog");
    room.className = "room";
    room.setAttribute("aria-label", "Map of the docs");
    document.body.append(room);
    room.addEventListener("click", ({ target }) => { if (!target.closest(".stop, .tally")) room.close(); });
    room.addEventListener("close", () => $(".atlas").setAttribute("aria-expanded", "false"));
  }
  const say = textContent => room.replaceChildren(Object.assign(document.createElement("p"), { className: "soon", textContent }));
  if (!coming) {
    say("The map is on its way.");
    coming = fetch(new URL("index.html", import.meta.url)).then(answer => answer.text()).then(hung).catch(() => {
      coming = undefined;
      say("The map didn't arrive. Close this and open it again to try once more.");
    });
  }
}
function open() {
  load();
  if (room.open) return room.close();
  room.showModal();
  $(".atlas").setAttribute("aria-expanded", "true");
  if (!still.matches) room.animate({ opacity: [0, 1], transform: ["scale(1.02)", "none"] }, { duration: 170, easing: "ease-out" });
  if ($(".map", room)) shown();
}
function shown() {
  const map = $(".map", room);
  lamps(room);
  map.style.zoom = "";
  if (!listed.matches) map.style.zoom = Math.min(1, (innerWidth - 48) / map.offsetWidth, (innerHeight - 110) / map.offsetHeight);
  ($(".here", room) ?? $("a.stop", room)).focus({ focusVisible: false });
}

export function atlas() {
  const button = $(".bar .atlas"), home = $(".maproom .map");
  if (home) {
    pointing(home);
    tallied(home);
    const { last } = memory.held, on = last && $(`a.stop[data-page="${last.page}"]`, home);
    if (on && !memory.read(last.page)) {
      const link = $(".resume a");
      link.href = on.getAttribute("href") + (last.at ? "#" + last.at : "");
      link.replaceChildren("Go on: ", Object.assign(document.createElement("b"), { textContent: last.said ?? last.title }));
    }
  } else {
    button.hidden = false;
    button.setAttribute("aria-expanded", "false");
    button.addEventListener("click", open);
    for (const near of ["pointerenter", "pointerdown", "focus"]) button.addEventListener(near, load);
    addEventListener("keydown", event => {
      if (event.key.toLowerCase() !== "m" || event.ctrlKey || event.metaKey || event.altKey || event.target.closest?.("input, textarea, select")) return;
      event.preventDefault();
      open();
    });
    const end = $(".onward") ?? $(".sheet:last-of-type");
    new IntersectionObserver(([{ isIntersecting }], watch) => {
      if (!isIntersecting) return;
      watch.disconnect();
      memory.keep({ read: [...new Set([...memory.held.read ?? [], page])] });
    }, { rootMargin: "0px 0px -80px 0px" }).observe(end);
  }
  lamps();
  return home ? () => {} : load;
}

export function reached(heading) {
  memory.keep({ last: { page, title: $("h1").textContent, at: heading?.id, said: heading?.textContent } });
}
