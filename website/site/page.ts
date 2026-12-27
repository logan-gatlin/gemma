import type { Sample } from "./docs/bench.js";
import { news } from "./install.js";
import "./leave.js";
import "./look.js";
import { still } from "./still.js";
import { visit } from "./way.js";

const flat = new Set(document.querySelectorAll<HTMLElement>(".print"));
function raise() {
  for (const sheet of flat) if (sheet.offsetParent!.getBoundingClientRect().top + sheet.offsetTop + sheet.offsetHeight * 0.14 < innerHeight) { sheet.classList.add("up"); flat.delete(sheet); }
}
for (const name of ["scroll", "resize"]) addEventListener(name, raise, { passive: true });
raise();

document.addEventListener("click", event => {
  if (!(event.target instanceof Element)) return;
  const path = event.target.closest<HTMLAnchorElement>("a[href^='#']")?.hash?.slice?.(1), to = path && document.getElementById(path);
  if (!path || !to || event.defaultPrevented || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  visit(path);
  to.scrollIntoView({ behavior: still ? "instant" : "smooth" });
  to.tabIndex = -1; to.focus({ preventScroll: true });
});

const plays = document.querySelector(".plays")!;
new IntersectionObserver(async ([{ isIntersecting }], eye) => {
  if (!isIntersecting) return;
  eye.disconnect();
  const { floors } = await import("./docs/world.js"), example: Sample = JSON.parse(plays.querySelector("script")!.textContent);
  floors(new Map([[example.id, example]]));
}, { rootMargin: "900px 0px" }).observe(plays);

const idle = globalThis.requestIdleCallback ?? ((run: () => void) => window.setTimeout(run, 60));
const rest = () => { import("./nodes.js"); news(); };
if (location.hash) rest(); else if (document.readyState === "complete") idle(rest); else addEventListener("load", () => idle(rest), { once: true });
