import type { Entry } from "./rank.js";
import { entries } from "./finder.js";

const WAIT = 260, EDGE = 12;
const card = Object.assign(document.createElement("div"), { className: "hint", id: "hint", hidden: true });
card.setAttribute("role", "tooltip");
let known: Map<string, Entry> | undefined, soon: number, over: HTMLAnchorElement | undefined, left = -WAIT;

function away() {
  clearTimeout(soon);
  if (!card.hidden) left = performance.now();
  over?.removeAttribute("aria-describedby");
  over = undefined;
  card.hidden = true;
}
async function told(link: HTMLAnchorElement) {
  known ??= new Map((await entries() ?? []).map(entry => [entry.to, entry]));
  if (!known.size) known = undefined;
  const entry = known?.get(decodeURIComponent(link.hash));
  if (over !== link || !entry || !link.isConnected) return;
  const sign = Object.assign(document.createElement(entry.kind === "name" ? "code" : "b"), { textContent: entry.title });
  card.replaceChildren(sign, ...entry.said ? [Object.assign(document.createElement("p"), { textContent: entry.said })] : []);
  card.hidden = false;
  link.setAttribute("aria-describedby", card.id);
  const [box] = link.getClientRects(), { offsetWidth: wide, offsetHeight: high } = card, under = box.bottom + 10;
  card.style.left = Math.max(EDGE, Math.min(box.left - 13, document.documentElement.clientWidth - wide - EDGE)) + "px";
  card.style.top = (under + high > innerHeight - EDGE ? Math.max(EDGE, box.top - high - 7) : under) + "px";
}

export function hints() {
  document.body.append(card);
  const near = ({ target, pointerType }: Event & { pointerType?: string }) => {
    const link = target instanceof Element ? target.closest<HTMLAnchorElement>("main a:not(.word a)") : null;
    if (link === over || pointerType && pointerType !== "mouse") return;
    away();
    if (!link?.hash || link.pathname !== location.pathname || !pointerType && !link.matches(":focus-visible")) return;
    over = link;
    soon = window.setTimeout(() => told(link), performance.now() - left < WAIT ? 0 : WAIT);
  };
  document.addEventListener("pointerover", near, { passive: true });
  document.addEventListener("focusin", near);
  addEventListener("saved", () => { known = undefined; });
  for (const kind of ["scroll", "pointerdown", "keydown", "saved", "blur"]) addEventListener(kind, away, { passive: true, capture: true });
}
