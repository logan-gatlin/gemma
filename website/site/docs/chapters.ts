import { still } from "../still.js";

const root = document.documentElement, sections = [...document.querySelectorAll<HTMLElement>(".chapter")], idle = globalThis.requestIdleCallback ?? ((run: () => void) => setTimeout(run, 60));
const far = ({ top, bottom }: DOMRect) => Math.max(top - innerHeight, -bottom), within = (one: HTMLElement) => one.getBoundingClientRect();
let worker: Worker | undefined, canvas: HTMLCanvasElement, home: HTMLElement | undefined, said: string | undefined;
let frame: number | undefined, size: string, next: string, calm: number, lost = 0;

function shut() {
  worker!.terminate();
  canvas.remove();
  worker = home = said = undefined;
  lost++;
  root.classList.remove("scenes");
}
function open() {
  canvas = document.createElement("canvas");
  worker = new Worker(new URL("painter.js", import.meta.url), { type: "module" });
  worker.onerror = shut;
  worker.onmessage = ({ data: { drawn, lost } }) => {
    if (lost) shut();
    if (drawn !== home?.id) return;
    canvas.classList.add("ready");
    root.classList.add("scenes");
  };
  const own = canvas.transferControlToOffscreen();
  worker.postMessage({ canvas: own, still }, [own]);
}
function put(section: HTMLElement, top: number, { width, height }: DOMRect, seen: boolean) {
  const now = [width, height, devicePixelRatio].join();
  if (section !== home) {
    canvas.classList.remove("ready");
    section.prepend(canvas);
    home = section;
    size = next = now;
    said = undefined;
  } else if (now !== size) {
    if (now === next) return;
    next = now;
    clearTimeout(calm);
    calm = window.setTimeout(() => { size = now; soon(); }, 160);
    return;
  }
  const view = { id: section.id, top, bottom: top + height, width, height, seen, room: innerHeight, by: devicePixelRatio }, words = JSON.stringify(view);
  if (words !== said) worker!.postMessage({ ...view, asks: !canvas.classList.contains("ready") });
  said = words;
}
function look() {
  frame = undefined;
  if (lost > 2) return;
  if (!worker) open();
  const [[section, box]] = sections.map(one => [one, within(one)] as const).sort(([, a], [, b]) => far(a) - far(b));
  put(section, Math.max(-box.height, Math.min(innerHeight, box.top)), box, far(box) < 0);
}
function soon() { frame ??= requestAnimationFrame(look); }

function start() {
  if (!HTMLCanvasElement.prototype.transferControlToOffscreen) return;
  soon();
  addEventListener("scroll", soon, { passive: true });
  for (const section of sections) new ResizeObserver(soon).observe(section);
  document.addEventListener("pointerover", ({ target }) => {
    const hash = target instanceof Element && target.closest<HTMLAnchorElement>(".side a")?.hash, section = hash && sections.find(({ id }) => hash === "#" + id);
    if (section && home && far(within(home)) >= 0) put(section, parseFloat(getComputedStyle(section).scrollMarginTop), within(section), false);
  }, { passive: true });
}
const wait = () => idle(start);
if ("prerendering" in document && document.prerendering) document.addEventListener("prerenderingchange", wait, { once: true });
else if (document.readyState === "complete") wait();
else addEventListener("load", wait, { once: true });
