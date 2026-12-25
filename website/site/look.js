import { still } from "./films.js";
import { hold } from "./layer.js";
import { leave, listen, visit } from "./way.js";

const TILE = 512, CLOSEST = 3;
const $ = (at, from = document) => from.querySelector(at), host = $("#look");
const line = path => `<svg viewBox="0 0 18 18" aria-hidden="true"><path d="${path}"/></svg>`;
host.innerHTML = `<div class="plane" tabindex="0"></div><button type="button" class="off" aria-label="Close">${line("M4 4l10 10M14 4L4 14")}</button><div class="steps"><button type="button" data-by="1.7" aria-label="Closer">${line("M9 3v12M3 9h12")}</button><button type="button" data-by="0.59" aria-label="Farther">${line("M3 9h12")}</button></div>`;
const plane = $(".plane", host), fingers = new Map(), tiles = new Map();
let shown = null, view = { x: 0, y: 0, by: 1 }, speed = [0, 0], turn = 0, tap = null, last = null, from = null, back = null;

const least = () => Math.min(host.clientWidth / shown.wide, host.clientHeight / shown.high);
const settle = (at, size, room) => size <= room ? (room - size) / 2 : Math.max(room - size - 70, Math.min(70, at));
function place() {
  const { wide, high, name, sheet } = shown, { clientWidth: w, clientHeight: h } = host;
  view.x = settle(view.x, wide * view.by, w); view.y = settle(view.y, high * view.by, h);
  sheet.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.by})`;
  if (view.by * devicePixelRatio < 1.1) return;
  const span = (at, room, size) => [Math.max(0, Math.floor(-at / view.by / TILE)), Math.min(Math.ceil(size / TILE) - 1, Math.floor((room - at) / view.by / TILE))];
  const [left, right] = span(view.x, w, wide), [top, bottom] = span(view.y, h, high);
  for (let y = top; y <= bottom; y++) for (let x = left; x <= right; x++) {
    const key = `${y}-${x}`;
    if (tiles.has(key)) continue;
    const tile = new Image();
    tiles.set(key, tile);
    tile.alt = ""; tile.draggable = false; tile.style.cssText = `left:${x * TILE}px;top:${y * TILE}px;width:${Math.min(TILE, wide - x * TILE)}px;height:${Math.min(TILE, high - y * TILE)}px`;
    tile.src = `art/${name}/${key}.avif`;
    tile.decode().then(() => { if (tiles.get(key) === tile) sheet.append(tile); }, () => {});
  }
}
function zoom(by, x, y) {
  const next = Math.max(least(), Math.min(CLOSEST, view.by * by)), real = next / view.by;
  view = { x: x - (x - view.x) * real, y: y - (y - view.y) * real, by: next };
  place();
}
const stop = () => { cancelAnimationFrame(turn); turn = 0; };
function near(by, x = host.clientWidth / 2, y = host.clientHeight / 2) {
  stop();
  const all = Math.log(Math.max(least(), Math.min(CLOSEST, by)) / view.by), began = performance.now();
  let done = 0;
  const step = now => {
    const part = still ? 1 : Math.min(1, Math.max(0, now - began) / 240), eased = 1 - (1 - part) ** 3;
    zoom(Math.exp(all * (eased - done)), x, y); done = eased;
    turn = part < 1 ? requestAnimationFrame(step) : 0;
  };
  step(began);
}
function glide() {
  let before = performance.now();
  const step = now => {
    const time = Math.max(0, Math.min(40, now - before)); before = now;
    view.x += speed[0] * time; view.y += speed[1] * time;
    speed = speed.map(one => one * Math.exp(-time / 260));
    place();
    turn = Math.hypot(...speed) > 0.02 ? requestAnimationFrame(step) : 0;
  };
  if (!still && Math.hypot(...speed) > 0.12) turn = requestAnimationFrame(step);
}

const middle = () => { const [a, b = a] = [...fingers.values()]; return { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2, far: Math.hypot(a.x - b.x, a.y - b.y) }; };
plane.addEventListener("pointerdown", event => {
  if (event.button) return;
  stop(); speed = [0, 0];
  try { plane.setPointerCapture(event.pointerId); } catch { tap = null; }
  fingers.set(event.pointerId, { x: event.clientX, y: event.clientY, at: event.timeStamp });
  tap = fingers.size === 1 ? { x: event.clientX, y: event.clientY, at: event.timeStamp } : null;
  plane.classList.add("held");
});
plane.addEventListener("pointermove", event => {
  const finger = fingers.get(event.pointerId);
  if (!finger) return;
  const old = middle(), time = Math.max(1, event.timeStamp - finger.at);
  Object.assign(finger, { x: event.clientX, y: event.clientY, at: event.timeStamp });
  const now = middle(), step = [now.x - old.x, now.y - old.y];
  if (tap && Math.hypot(event.clientX - tap.x, event.clientY - tap.y) > 9) tap = null;
  view.x += step[0]; view.y += step[1];
  if (fingers.size > 1 && old.far) zoom(now.far / old.far, now.x, now.y); else place();
  speed = speed.map((one, i) => one * 0.6 + step[i] / time * 0.4);
});
function lift(event) {
  const finger = fingers.get(event.pointerId);
  if (!finger) return;
  fingers.delete(event.pointerId);
  if (fingers.size) { speed = [0, 0]; return; }
  plane.classList.remove("held");
  if (tap && event.type === "pointerup" && event.timeStamp - tap.at < 300) {
    const twice = last && tap.at - last.at < 380 && Math.hypot(tap.x - last.x, tap.y - last.y) < 36;
    if (twice) near(view.by < shown.close * 0.8 ? shown.close : least(), tap.x, tap.y);
    last = twice ? null : tap;
  } else if (event.type === "pointerup" && event.timeStamp - finger.at < 60) glide();
}
plane.addEventListener("pointerup", lift);
plane.addEventListener("pointercancel", lift);
plane.addEventListener("wheel", event => { event.preventDefault(); stop(); zoom(Math.exp(-event.deltaY * (event.deltaMode ? 30 : 1) * (event.ctrlKey ? 0.012 : 0.0016)), event.clientX, event.clientY); }, { passive: false });
$(".off", host).addEventListener("click", () => leave(""));
for (const button of host.querySelectorAll("[data-by]")) button.addEventListener("click", () => near(view.by * button.dataset.by));
host.addEventListener("keydown", event => {
  const way = { ArrowLeft: [1, 0], ArrowRight: [-1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[event.key], by = { "+": 1.4, "=": 1.4, "-": 0.71 }[event.key];
  if (event.key === "Escape") leave("");
  else if (by) near(view.by * by);
  else if (way) { stop(); view.x += way[0] * 120; view.y += way[1] * 120; place(); }
  else return;
  event.preventDefault();
});
new ResizeObserver(() => { if (shown) zoom(1, 0, 0); }).observe(host);

function open(name, quick) {
  const link = $(`[data-project="${name}"]`), { wide, high, at, close: near } = link.dataset, sheet = document.createElement("div"), [x, y] = from ?? at.split(" ").map(Number);
  shown = { name, wide: +wide, high: +high, close: +near, sheet };
  sheet.className = "whole"; sheet.style.cssText = `width:${wide}px;height:${high}px`;
  sheet.innerHTML = `<img src="art/${name}-nodes-large.avif" alt="${$("img", link).alt}" draggable="false">`;
  back = document.activeElement; from = null; tiles.clear();
  host.hidden = false; plane.replaceChildren(sheet); hold(true, true);
  const by = shown.close = Math.max(least(), shown.close);
  view = { x: host.clientWidth / 2 - x * wide * by, y: host.clientHeight / 2 - y * high * by, by };
  place();
  if (!still && !quick) host.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160 });
  plane.focus({ preventScroll: true });
}
function close(quick) {
  const gone = () => { if (!shown) { host.hidden = true; plane.replaceChildren(); } };
  stop(); fingers.clear(); tiles.clear(); shown = null; hold(false);
  if (still || quick) gone(); else host.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 140 }).finished.then(gone);
  back?.focus({ preventScroll: true });
}
function route(path, quick) {
  const [word, name] = path.split("/"), next = word === "project" && $(`[data-project="${CSS.escape(name ?? "")}"]`) ? name : null;
  if (shown?.name === (next ?? undefined)) return;
  if (shown) close(quick);
  if (next) open(next, quick);
}
document.addEventListener("click", event => {
  const link = event.target.closest("a[href^='#project/']");
  if (!link || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  if (event.detail) {
    const [left, top, right, bottom] = (link.dataset.part ?? "0 0 1 1").split(" ").map(Number), box = link.getBoundingClientRect();
    from = [left + (right - left) * (event.clientX - box.left) / box.width, top + (bottom - top) * (event.clientY - box.top) / box.height];
  }
  visit(link.hash.slice(1));
});
listen(route);
route(location.hash.slice(1), true);
