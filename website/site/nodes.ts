import { flower, type Petal } from "./flower.js";
import { still } from "./still.js";
import { families, go, open as reading, route, total } from "./library.js";
import { listen } from "./way.js";

const $ = <T extends HTMLElement = HTMLElement>(at: string, from: ParentNode = document) => from.querySelector<T>(at)!, bed = $("#bed"), menu = $("#menu"), root = document.documentElement;
const start = -Math.PI / 2 - 2 * Math.PI * families.findIndex(({ id }) => id === "graphics") / families.length;
const petals = (pick: (id: string) => void): [Petal[], Petal] => [families.map(({ id, name, color, art, ids }) => ({ id, word: name, more: String(ids.length), color, art, href: `#${id}`, says: `${name}, ${ids.length} nodes`, pick: () => pick(id) })), { id: "all", word: "nodes", more: String(total), color: "cream", href: "#all", says: `All ${total} nodes`, pick: () => pick("all") }];
const big = flower(...petals(go), { still, start });
bed.replaceChildren(big.el);
let seen = false;
const stands = () => { if (seen && !reading()) big.open(); else big.close(); };
new IntersectionObserver((all, watch) => { if (all.some(({ isIntersecting }) => isIntersecting)) { seen = true; stands(); watch.disconnect(); } }, { threshold: 0.45 }).observe(bed);
listen((path, shown) => { route(path, shown); stands(); });
if (location.hash) { route(location.hash.slice(1), true); stands(); }

let open: ReturnType<typeof flower> | null = null, back: Element | null = null;
function fold() { const old = open; open = null; if (!old) return; if (menu.contains(document.activeElement) && (back instanceof HTMLElement || back instanceof SVGElement)) back.focus({ preventScroll: true }); old.close(); setTimeout(() => { if (!open) menu.replaceChildren(); }, still ? 0 : 260); }
function bloom(x: number, y: number) {
  const made = flower(...petals(id => { fold(); go(id); }), { still, start }), { clientWidth: wide, clientHeight: high } = root, room = Math.min(made.reach, wide / 2 - 4);
  menu.replaceChildren(made.el); menu.style.setProperty("--reach", `${room}px`);
  menu.style.left = `${Math.max(room, Math.min(wide - room, x))}px`; menu.style.top = `${Math.max(48 + room, Math.min(high - room, y))}px`;
  open = made; made.open();
}
window.addEventListener("contextmenu", event => {
  if (!(event.target instanceof Element) || root.dataset.hand === "touch" || event.target.closest("a:not(#menu a), code, pre, input, .look")) return;
  event.preventDefault();
  if (open && menu.contains(event.target)) return fold();
  bloom(event.clientX, event.clientY);
  if (!("pointerType" in event && event.pointerType)) { back = document.activeElement; $("a", menu).focus({ preventScroll: true }); }
});
window.addEventListener("pointerdown", event => { if (open && event.target instanceof Node && !menu.contains(event.target)) fold(); }, true);
window.addEventListener("scroll", fold, { passive: true });
window.addEventListener("keydown", event => { if (event.key === "Escape" && open) { event.stopPropagation(); fold(); } }, true);
