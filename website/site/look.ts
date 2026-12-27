import { still } from "./still.js";
import { hold } from "./layer.js";
import { leave, listen, visit } from "./way.js";

const TILE = 512, CLOSEST = 3, EDGE = 26, CLEAR = "#1a447000", BLUE = "#1a4470";
interface Finger { x: number; y: number; at: number }
interface Project {
  name: string; link: HTMLElement; wide: number; high: number; tall: number; close: number; hair: number; sheet: HTMLElement;
}
const $ = <T extends HTMLElement = HTMLElement>(at: string, from: ParentNode = document) => from.querySelector<T>(at)!, host = $("#look");
const line = (path: string) => `<svg viewBox="0 0 18 18" aria-hidden="true"><path d="${path}"/></svg>`;
host.innerHTML = `<div class="plane" tabindex="0"></div><button type="button" class="off" aria-label="Close">${line("M4 4l10 10M14 4L4 14")}</button><div class="steps"><button type="button" data-by="1.7" aria-label="Closer">${line("M9 3v12M3 9h12")}</button><button type="button" data-by="0.59" aria-label="Farther">${line("M3 9h12")}</button></div>`;
const plane = $(".plane", host), fingers = new Map<number, Finger>(), tiles = new Map<string, HTMLImageElement>();
let shown: Project | null = null, view = { x: 0, y: 0, by: 1 }, speed = [0, 0], turn = 0, tap: Finger | null = null, last: Finger | null = null, from: number[] | null = null, back: Element | null = null;

const least = () => Math.min((host.clientWidth - 2 * EDGE) / shown!.wide, (host.clientHeight - 2 * EDGE) / shown!.tall);
const settle = (at: number, size: number, room: number) => size <= room ? (room - size) / 2 : Math.max(room - size - 70, Math.min(70, at));
function place() {
  const { wide, high, tall, name, hair, sheet } = shown!, { clientWidth: w, clientHeight: h } = host;
  view.x = settle(view.x, wide * view.by, w); view.y = settle(view.y, tall * view.by, h);
  sheet.style.transform = `translate(${view.x}px, ${view.y}px) scale(${view.by})`;
  sheet.style.setProperty("--hair", `${Math.min(hair, 1.8 / view.by).toFixed(2)}px`);
  if (view.by * devicePixelRatio < 0.55) return;
  const span = (at: number, room: number, size: number) => [Math.max(0, Math.floor(-at / view.by / TILE)), Math.min(Math.ceil(size / TILE) - 1, Math.floor((room - at) / view.by / TILE))];
  const [left, right] = span(view.x, w, wide), [top, bottom] = span(view.y, h, high);
  for (let y = top; y <= bottom; y++) for (let x = left; x <= right; x++) {
    const key = `${y}-${x}`;
    if (tiles.has(key)) continue;
    const tile = new Image();
    tiles.set(key, tile);
    tile.className = "tile"; tile.alt = ""; tile.draggable = false; tile.style.cssText = `--from:${-x * TILE}px ${-y * TILE}px;left:${x * TILE}px;top:${y * TILE}px;width:${Math.min(TILE + 1, wide - x * TILE)}px;height:${Math.min(TILE + 1, high - y * TILE)}px`;
    tile.src = `art/${name}/${key}.avif`;
    tile.decode().then(() => { if (tiles.get(key) === tile) sheet.append(tile); }, () => {});
  }
}
function zoom(by: number, x: number, y: number) {
  const next = Math.max(least(), Math.min(CLOSEST, view.by * by)), real = next / view.by;
  view = { x: x - (x - view.x) * real, y: y - (y - view.y) * real, by: next };
  place();
}
const stop = () => { cancelAnimationFrame(turn); turn = 0; };
function near(by: number, x = host.clientWidth / 2, y = host.clientHeight / 2) {
  stop();
  const all = Math.log(Math.max(least(), Math.min(CLOSEST, by)) / view.by), began = performance.now();
  let done = 0;
  const step = (now: number) => {
    const part = still ? 1 : Math.min(1, Math.max(0, now - began) / 240), eased = 1 - (1 - part) ** 3;
    zoom(Math.exp(all * (eased - done)), x, y); done = eased;
    turn = part < 1 ? requestAnimationFrame(step) : 0;
  };
  step(began);
}
function glide() {
  let before = performance.now();
  const step = (now: number) => {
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
function lift(event: PointerEvent) {
  const finger = fingers.get(event.pointerId);
  if (!finger) return;
  fingers.delete(event.pointerId);
  if (fingers.size) { speed = [0, 0]; return; }
  plane.classList.remove("held");
  if (tap && event.type === "pointerup" && event.timeStamp - tap.at < 300) {
    const twice = last && tap.at - last.at < 380 && Math.hypot(tap.x - last.x, tap.y - last.y) < 36;
    if (twice && shown) near(view.by < shown.close * 0.8 ? shown.close : least(), tap.x, tap.y);
    last = twice ? null : tap;
  } else if (event.type === "pointerup" && event.timeStamp - finger.at < 60) glide();
}
plane.addEventListener("pointerup", lift);
plane.addEventListener("pointercancel", lift);
plane.addEventListener("wheel", event => { event.preventDefault(); stop(); zoom(Math.exp(-event.deltaY * (event.deltaMode ? 30 : 1) * (event.ctrlKey ? 0.012 : 0.0016)), event.clientX, event.clientY); }, { passive: false });
$(".off", host).addEventListener("click", () => leave(""));
for (const button of host.querySelectorAll<HTMLElement>("[data-by]")) button.addEventListener("click", () => near(view.by * Number(button.dataset.by)));
host.addEventListener("keydown", event => {
  const way = { ArrowLeft: [1, 0], ArrowRight: [-1, 0], ArrowUp: [0, 1], ArrowDown: [0, -1] }[event.key], by = { "+": 1.4, "=": 1.4, "-": 0.71 }[event.key];
  if (event.key === "Escape") leave("");
  else if (by) near(view.by * by);
  else if (way) { stop(); view.x += way[0] * 120; view.y += way[1] * 120; place(); }
  else return;
  event.preventDefault();
});
new ResizeObserver(() => { if (shown) zoom(1, 0, 0); }).observe(host);

function lying(link: Element, wide: number) {
  const { left, top, width } = $("img", link).getBoundingClientRect();
  return { x: left, y: top, by: width / wide };
}
function carry({ sheet, wide, tall }: Project, a: typeof view, b: typeof view, duration: number) {
  const middle = ({ x, y, by }: typeof view) => [x + wide * by / 2, y + tall * by / 2], [from, to] = [middle(a), middle(b)], steps = 30;
  const frames = Array.from({ length: steps + 1 }, (_, i) => {
    const part = i / steps, eased = part < 0.5 ? 4 * part ** 3 : 1 - (2 - 2 * part) ** 3 / 2, up = Math.sin(Math.PI * eased);
    const by = a.by * (b.by / a.by) ** eased * (1 + 0.05 * up), [x, y] = from.map((n, way) => n + (to[way] - n) * eased);
    return { transform: `translate(${x}px, ${y - 14 * up}px) scale(${by}) rotateX(${9 * up}deg) translate(${-wide / 2}px, ${-tall / 2}px)` };
  });
  host.classList.add("carries");
  const flight = sheet.animate(frames, { duration });
  return flight.finished.then(() => host.classList.remove("carries"), () => {});
}
const dim = (from: string, to: string, duration: number) => {
  host.animate([{ backgroundColor: from }, { backgroundColor: to }], { duration, fill: "forwards", easing: "ease-in-out" });
  for (const button of host.querySelectorAll("button")) button.animate([{ opacity: from === CLEAR ? 0 : 1 }, { opacity: from === CLEAR ? 1 : 0 }], { duration, fill: "forwards", easing: from === CLEAR ? "ease-in" : "ease-out" });
};
function open(name: string, quick: boolean) {
  const link = $(`[data-project="${name}"]`), { wide: w, high: h, at, close: near } = link.dataset, wide = Number(w), high = Number(h), sheet = document.createElement("div"), [x, y] = from ?? at!.split(" ").map(Number);
  const start = lying(link, wide), strip = $(".plate", link), foot = strip.cloneNode(true), across = strip.clientWidth, tall = high + strip.offsetHeight * wide / across;
  shown = { name, link, wide, high, tall, close: Number(near), hair: 1 / start.by, sheet };
  sheet.className = "whole"; sheet.style.cssText = `width:${wide}px;height:${tall}px;--cell:${parseFloat(getComputedStyle($(".field", link)).getPropertyValue("--cell")) / start.by}px;--rim:${parseFloat(getComputedStyle(link).paddingLeft) / start.by}px;--rule:${2 / start.by}px`;
  sheet.innerHTML = `<img src="${$<HTMLImageElement>("img", link).src}" alt="${$<HTMLImageElement>("img", link).alt}" draggable="false" style="height:${high}px">`;
  if (!(foot instanceof HTMLElement)) return;
  $(".opens", foot).remove();
  foot.style.cssText = `top:${high}px;width:${across}px;transform:scale(${wide / across})`;
  sheet.append(foot);
  back = document.activeElement; from = null; tiles.clear();
  host.hidden = host.inert = false; plane.replaceChildren(sheet); hold(true, true);
  shown.close = Math.max(least(), shown.close);
  const by = host.clientWidth < host.clientHeight ? Math.max(least(), host.clientHeight * 0.7 / tall) : least();
  view = { x: host.clientWidth / 2 - x * wide * by, y: host.clientHeight / 2 - y * high * by, by };
  place();
  link.style.visibility = "hidden";
  const time = still || quick ? 0 : 560;
  dim(CLEAR, BLUE, time);
  if (time) carry(shown, start, view, time);
  plane.focus({ preventScroll: true });
}
function close(quick: boolean) {
  const old = shown!, { link } = old, time = still || quick ? 0 : 440;
  const gone = () => {
    if (shown?.link !== link) link.style.visibility = "";
    if (!shown) { host.hidden = true; plane.replaceChildren(); }
  };
  stop(); fingers.clear(); tiles.clear(); shown = null; hold(false); host.inert = true;
  if (time) { dim(BLUE, CLEAR, time); carry(old, view, lying(link, old.wide), time).then(gone); } else gone();
  if (back instanceof HTMLElement || back instanceof SVGElement) back.focus({ preventScroll: true });
}
function route(path: string, quick: boolean) {
  const [word, name] = path.split("/"), next = word === "project" && $(`[data-project="${CSS.escape(name ?? "")}"]`) ? name : null;
  if (shown?.name === (next ?? undefined)) return;
  if (shown) close(quick);
  if (next) open(next, quick);
}
document.addEventListener("click", event => {
  const link = event.target instanceof Element && event.target.closest<HTMLAnchorElement>("a[href^='#project/']");
  if (!link || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  if (event.detail) {
    const box = $("img", link).getBoundingClientRect(), share = (n: number) => Math.max(0, Math.min(1, n));
    from = [share((event.clientX - box.left) / box.width), share((event.clientY - box.top) / box.height)];
  }
  visit(link.hash.slice(1));
});
listen(route);
route(location.hash.slice(1), true);
