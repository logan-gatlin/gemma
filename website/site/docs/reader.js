import "../leave.js";
import "./chapters.js";
import { finder } from "./finder.js";
import { hints } from "./hint.js";

const $ = (at, from = document) => from.querySelector(at), $$ = (at, from = document) => [...from.querySelectorAll(at)];
const root = document.documentElement, side = $(".side"), main = $("main"), slim = matchMedia("(max-width: 639px)");
const fold = $(".fold"), list = $(".list"), spine = $(".spine"), STOP = ".paper > *";
const read = hash => document.getElementById(decodeURIComponent(hash.slice(1))), top = one => one.getBoundingClientRect().top, jump = by => scrollBy({ top: by, behavior: "instant" });

const idle = globalThis.requestIdleCallback ?? (run => setTimeout(run, 20)), anchored = CSS.supports("overflow-anchor", "auto"), sized = new WeakMap();
function size(topic) {
  const wide = main.clientWidth;
  if (!topic?.matches(".topic") || sized.get(topic) === wide) return;
  const { bottom, height } = topic.getBoundingClientRect(), { style } = topic;
  style.contentVisibility = "visible";
  const real = topic.getBoundingClientRect().height;
  style.contentVisibility = "";
  style.containIntrinsicHeight = `${real - parseFloat(getComputedStyle(topic).paddingTop)}px`;
  sized.set(topic, wide);
  if (!anchored && bottom < 0) jump(real - height);
}
let sizing;
function sizes() {
  sizing ??= idle(() => {
    sizing = undefined;
    const left = $$(".topic").filter(topic => sized.get(topic) !== main.clientWidth), sheet = left[0]?.parentElement, same = () => left[0]?.parentElement === sheet, until = performance.now() + 5;
    while (left.length && same() && performance.now() < until) size(left.shift());
    if (!left.length) dispatchEvent(new Event("settled")); else if (same() || document.hidden) sizes(); else requestAnimationFrame(sizes);
  });
}

let veil, now;
function covered() {
  veil?.remove();
  veil = $(".all", side).cloneNode(true);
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
    veil.style.setProperty("--tab", now.style.getPropertyValue("--tint"));
    if (link.offsetTop < side.scrollTop + 40 || link.offsetTop > side.scrollTop + side.clientHeight - 60) link.scrollIntoView({ block: "nearest" });
  }
  if (!slide) { void veil.offsetWidth; veil.style.transition = ""; }
}
const current = line => $$(STOP).findLast(one => top(one) <= line) ?? $(STOP);
function spy(slide = true) {
  const next = current(Math.min(innerHeight * 0.3, 260));
  if (next === now) return;
  const first = !now;
  now = next;
  for (const link of $$(".all:not(.veil) a", side)) if (link.hash === "#" + now.id) link.setAttribute("aria-current", "true"); else link.removeAttribute("aria-current");
  $("b", spine).textContent = $("h1, h2, h3", now).textContent;
  spine.classList.toggle("start", now.id === "top");
  spine.style.setProperty("--tint", now.style.getPropertyValue("--tint"));
  marker(slide && !first);
}

function spot() {
  const stop = current(8), one = $$(".entry[id]", stop).findLast(one => top(one) <= 8) ?? stop;
  return { id: one.id, by: -top(one) };
}
function keep() {
  const same = read(location.hash)?.closest(STOP) === now;
  history.replaceState(spot(), "", same ? location.href : now.id === "top" ? location.pathname : "#" + now.id);
}
let soon, frame;
addEventListener("scroll", () => {
  frame ??= requestAnimationFrame(() => { frame = undefined; spy(); });
  clearTimeout(soon);
  soon = setTimeout(keep, 180);
}, { passive: true });
addEventListener("pagehide", () => { try { sessionStorage.setItem("gemma-docs-place", JSON.stringify(spot())); } catch {} });

function light(one) {
  one.tabIndex = -1;
  one.focus({ preventScroll: true });
  if (one.matches(STOP)) return;
  const lit = one.matches("dfn") ? one.closest("p") : one;
  lit.classList.remove("aimed");
  void lit.offsetWidth;
  lit.classList.add("aimed");
}
function show(one) {
  const stop = one.closest(STOP);
  for (const near of [stop.previousElementSibling, stop, stop.nextElementSibling]) size(near);
  one.scrollIntoView({ behavior: "instant" });
  spy(false);
  light(one);
}
function follow(hash) {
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
const own = ({ target, defaultPrevented, button, ctrlKey, metaKey, shiftKey, altKey }, at) => {
  const link = target.closest?.(at);
  return link?.hash && link.pathname === location.pathname && !defaultPrevented && !button && !ctrlKey && !metaKey && !shiftKey && !altKey ? link : undefined;
};
let mouse, pressed;
document.addEventListener("pointerdown", ({ pointerType }) => { mouse = pointerType === "mouse"; }, { capture: true, passive: true });
document.addEventListener("mousedown", event => {
  pressed = mouse && own(event, ".side a, .found a");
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
addEventListener("popstate", ({ state }) => {
  const one = read(location.hash);
  if (state && read("#" + state.id)) { jump(top(read("#" + state.id)) + state.by); spy(false); } else if (one) show(one); else scrollTo({ top: 0, behavior: "instant" });
});

document.addEventListener("click", async ({ target }) => {
  const copy = target.closest?.(".copy");
  if (!copy) return;
  const code = $("pre", copy.parentElement).cloneNode(true);
  for (const note of $$(".note", code)) note.remove();
  try { await navigator.clipboard.writeText(code.textContent.trimEnd() + "\n"); copy.textContent = "Copied"; } catch { copy.textContent = "The browser didn't allow it"; }
  setTimeout(() => { copy.textContent = ""; }, 1200);
});

function steady(change) {
  const stop = current(8), shown = one => one.getBoundingClientRect().bottom > 8, header = $("header", stop);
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
  try { localStorage.setItem("gemma-contents", root.dataset.contents); } catch {}
  said();
  marker(false);
});
list.addEventListener("click", () => { list.ariaExpanded = String(side.classList.toggle("listed")); marker(false); });

for (const [kind, on] of [["pointerover", true], ["pointerout", false]]) document.addEventListener(kind, ({ target }) => {
  const entry = target.closest?.(".entry[id]"), word = target.closest?.(".show a.name");
  if (entry) for (const one of $$(`.show a[href="#${CSS.escape(entry.id)}"]`, entry.closest(".topic"))) one.classList.toggle("lit", on);
  if (word) read(word.hash)?.closest(".entry")?.classList.toggle("lit", on);
}, { passive: true });

addEventListener("saved", ({ detail }) => {
  steady(detail);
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
if (performance.getEntriesByType("navigation")[0]?.type === "navigate" && read(location.hash)) light(read(location.hash));
Promise.all([...document.fonts].map(face => face.load().catch(() => {}))).then(() => {
  new ResizeObserver(sizes).observe(main);
  idle(ready);
});
