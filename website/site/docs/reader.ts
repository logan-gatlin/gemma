import "../leave.js";
import "./chapters.js";
import { finder } from "./finder.js";
import { hints } from "./hint.js";

const $ = <T extends HTMLElement = HTMLElement>(at: string, from: ParentNode = document) => from.querySelector<T>(at)!;
const $$ = <T extends HTMLElement = HTMLElement>(at: string, from: ParentNode = document) => [...from.querySelectorAll<T>(at)];
const root = document.documentElement, side = $(".side"), main = $("main"), slim = matchMedia("(max-width: 639px)");
const fold = $(".fold"), list = $(".list"), spine = $(".spine"), STOP = ".paper > *";
const read = (hash: string) => document.getElementById(decodeURIComponent(hash.slice(1))), top = (one: Element) => one.getBoundingClientRect().top, jump = (by: number) => scrollBy({ top: by, behavior: "instant" });

const idle = globalThis.requestIdleCallback ?? ((run: () => void) => window.setTimeout(run, 20)), anchored = CSS.supports("overflow-anchor", "auto"), sized = new WeakMap<HTMLElement, number>();
function size(topic?: Element | null) {
  const wide = main.clientWidth;
  if (!(topic instanceof HTMLElement) || !topic.matches(".topic") || sized.get(topic) === wide) return;
  const { bottom, height } = topic.getBoundingClientRect(), { style } = topic;
  style.contentVisibility = "visible";
  const real = topic.getBoundingClientRect().height;
  style.contentVisibility = "";
  style.containIntrinsicHeight = `${real - parseFloat(getComputedStyle(topic).paddingTop)}px`;
  sized.set(topic, wide);
  if (!anchored && bottom < 0) jump(real - height);
}
let sizing: number | undefined;
function sizes() {
  sizing ??= idle(() => {
    sizing = undefined;
    const left = $$(".topic").filter(topic => sized.get(topic) !== main.clientWidth), sheet = left[0]?.parentElement, same = () => left[0]?.parentElement === sheet, until = performance.now() + 5;
    while (left.length && same() && performance.now() < until) size(left.shift());
    if (!left.length) dispatchEvent(new Event("settled")); else if (same() || document.hidden) sizes(); else requestAnimationFrame(sizes);
  });
}

let veil: HTMLElement, now: HTMLElement | undefined;
function covered() {
  veil?.remove();
  const copy = $(".all", side).cloneNode(true);
  if (!(copy instanceof HTMLElement)) return;
  veil = copy;
  veil.className = "all veil";
  veil.inert = true;
  veil.ariaHidden = "true";
  $(".topics", side).append(veil);
}
function marker(slide = true) {
  const link = now && now.id !== "top" && $(`.all:not(.veil) a[href="#${now.id}"]`, side);
  if (!slide) veil.style.transition = "none";
  veil.classList.toggle("none", !link);
  if (link) {
    const box = link.getBoundingClientRect(), room = veil.getBoundingClientRect();
    veil.style.clipPath = `inset(${box.top - room.top}px ${room.right - box.right + 7}px ${room.bottom - box.bottom}px ${box.left - room.left + 7}px round 6px)`;
    veil.style.setProperty("--tab", now!.style.getPropertyValue("--tint"));
    if (link.offsetTop < side.scrollTop + 40 || link.offsetTop > side.scrollTop + side.clientHeight - 60) link.scrollIntoView({ block: "nearest" });
  }
  if (!slide) { void veil.offsetWidth; veil.style.transition = ""; }
}
const current = (line: number) => $$(STOP).findLast(one => top(one) <= line) ?? $(STOP);
const heading = (stop: HTMLElement) => stop.matches(".chapter + .topic") ? stop.previousElementSibling as HTMLElement : stop;
function spy(slide = true) {
  const next = heading(current(Math.min(innerHeight * 0.3, 260)));
  if (next === now) return;
  const first = !now;
  now = next;
  for (const link of $$<HTMLAnchorElement>(".all:not(.veil) a", side)) if (link.hash === "#" + now.id) link.setAttribute("aria-current", "true"); else link.removeAttribute("aria-current");
  $("b", spine).textContent = $("h1, h2, h3", now).textContent;
  spine.classList.toggle("start", now.id === "top");
  spine.style.setProperty("--tint", now!.style.getPropertyValue("--tint"));
  marker(slide && !first);
}

function spot() {
  const stop = current(8), one = $$(".entry[id]", stop).findLast(one => top(one) <= 8) ?? stop;
  return { id: one.id, by: -top(one) };
}
function keep() {
  if (!now) return;
  const stop = read(location.hash)?.closest<HTMLElement>(STOP), same = stop && heading(stop) === now;
  history.replaceState(spot(), "", same ? location.href : now.id === "top" ? location.pathname : "#" + now.id);
}
let soon: number, frame: number | undefined;
addEventListener("scroll", () => {
  frame ??= requestAnimationFrame(() => { frame = undefined; spy(); });
  clearTimeout(soon);
  soon = window.setTimeout(keep, 180);
}, { passive: true });
addEventListener("pagehide", () => { try { sessionStorage.setItem("gemma-docs-place", JSON.stringify(spot())); } catch {} });

function light(one: HTMLElement) {
  one.tabIndex = -1;
  one.focus({ preventScroll: true });
  if (one.matches(STOP)) return;
  const lit = one.matches("dfn") ? one.closest("p")! : one;
  lit.classList.remove("aimed");
  void lit.offsetWidth;
  lit.classList.add("aimed");
}
function show(one: HTMLElement) {
  const stop = one.closest(STOP)!;
  for (const near of [stop.previousElementSibling, stop, stop.nextElementSibling]) size(near);
  one.scrollIntoView({ behavior: "instant" });
  spy(false);
  light(one);
}
function follow(hash: string) {
  const one = read(hash);
  if (!one) return;
  shut();
  done();
  if (location.hash !== hash) {
    keep();
    history.pushState(null, "", hash === "#top" ? location.pathname : hash);
  }
  show(one);
}
const own = ({ target, defaultPrevented, button, ctrlKey, metaKey, shiftKey, altKey }: MouseEvent, at: string) => {
  const link = target instanceof Element ? target.closest<HTMLAnchorElement>(at) : null;
  return link?.hash && link.pathname === location.pathname && !defaultPrevented && !button && !ctrlKey && !metaKey && !shiftKey && !altKey ? link : undefined;
};
let mouse: boolean, pressed: HTMLAnchorElement | undefined;
document.addEventListener("pointerdown", ({ pointerType }) => { mouse = pointerType === "mouse"; }, { capture: true, passive: true });
document.addEventListener("mousedown", event => {
  pressed = mouse ? own(event, ".side a, .found a") : undefined;
  if (!pressed) return;
  event.preventDefault();
  follow(pressed.hash);
});
document.addEventListener("click", event => {
  const link = own(event, "a");
  if (!link) return;
  event.preventDefault();
  if (link !== pressed || !event.detail) follow(link.hash);
});
window.addEventListener("popstate", ({ state }) => {
  const one = read(location.hash);
  if (state && read("#" + state.id)) { jump(top(read("#" + state.id)!) + state.by); spy(false); } else if (one) show(one); else scrollTo({ top: 0, behavior: "instant" });
});

document.addEventListener("click", async ({ target }) => {
  const copy = target instanceof Element && target.closest(".copy");
  if (!copy) return;
  const code = $("pre", copy.parentElement!).cloneNode(true);
  if (!(code instanceof HTMLElement)) return;
  for (const note of $$(".note", code)) note.remove();
  try { await navigator.clipboard.writeText(code.textContent.trimEnd() + "\n"); copy.textContent = "Copied"; } catch { copy.textContent = "The browser didn't allow it"; }
  setTimeout(() => { copy.textContent = ""; }, 1200);
});

function steady(change: () => void) {
  const stop = current(8), shown = (one: Element) => one.getBoundingClientRect().bottom > 8, header = $("header", stop);
  const seen = !header || shown(header) ? stop : $$(".entry[id]", stop).find(shown) ?? $$(STOP).find(one => top(one) > 8) ?? stop, { id } = seen, before = top(seen);
  change();
  const again = seen.isConnected ? seen : document.getElementById(id);
  if (again) jump(top(again) - before);
}
const folded = () => root.dataset.contents === "folded";
function said() {
  const words = folded() ? "Show the contents" : "Hide the contents";
  Object.assign(fold, { title: words, ariaLabel: words, ariaExpanded: String(!folded()) });
}
function shut() {
  side.classList.remove("listed", "over");
  list.ariaExpanded = "false";
}
fold.addEventListener("click", () => {
  const over = side.classList.contains("over");
  shut();
  if (over) return;
  steady(() => { root.dataset.contents = folded() ? "open" : "folded"; });
  try { localStorage.setItem("gemma-contents", root.dataset.contents!); } catch {}
  said();
  marker(false);
});
list.addEventListener("click", () => { list.ariaExpanded = String(side.classList.toggle("listed")); marker(false); });

for (const [kind, on] of [["pointerover", true], ["pointerout", false]] as const) document.addEventListener(kind, ({ target }) => {
  if (!(target instanceof Element)) return;
  const entry = target.closest?.(".entry[id]"), word = target.closest<HTMLAnchorElement>(".show a.name");
  if (entry) for (const one of $$(`.show a[href="#${CSS.escape(entry.id)}"]`, entry.closest(".topic")!)) one.classList.toggle("lit", on);
  if (word) read(word.hash)?.closest(".entry")?.classList.toggle("lit", on);
}, { passive: true });

addEventListener("saved", event => {
  if (!(event instanceof CustomEvent)) return;
  steady(event.detail);
  covered();
  now = undefined;
  spy();
  sizes();
});

covered();
said();
spy();
new ResizeObserver(() => marker(false)).observe($(".topics", side));
const { done, ready } = finder({ opened: () => { if (folded() && !slim.matches) side.classList.add("over"); }, closed: () => side.classList.remove("over"), follow });
hints();
const entry = performance.getEntriesByType("navigation")[0], target = read(location.hash);
if (entry && "type" in entry && entry.type === "navigate" && target) light(target);
Promise.all([...document.fonts].map(face => face.load().catch(() => {}))).then(() => {
  new ResizeObserver(sizes).observe(main);
  idle(ready);
});
