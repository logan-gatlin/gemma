import { part, read } from "./roll.js";
import { still } from "./still.js";

interface Scene {
  goal(box: { top: number; height: number }): number;
  show?(): void; hide?(): void; ready?(): void;
}
const $ = <T extends HTMLElement = HTMLElement>(at: string) => document.querySelector<T>(at)!;
const scenes = new Map<string, Scene & { host: Element; canvas: HTMLCanvasElement }>(), waiting: [HTMLElement, () => void][] = [], { max, min } = Math;
let player: Worker, frame: number | undefined, said: string, moved = 0;

function lose() {
  player?.terminate();
  for (const canvas of document.querySelectorAll("main canvas, #sky")) canvas.classList.add("lost");
  scenes.clear(); waiting.length = 0;
}
function look() {
  frame = undefined;
  if (document.hidden) return;
  const seen: Record<string, { top: number; bottom: number; width: number; height: number; at: number }> = {};
  for (const [name, { host, goal, show }] of scenes) {
    const { top, width, height } = host.getBoundingClientRect(), from = max(-height - 50, min(innerHeight + 50, top));
    show?.();
    seen[name] = { top: from, bottom: from + height, width, height, at: goal({ top, height }) };
  }
  const words = JSON.stringify([seen, innerHeight, devicePixelRatio]);
  if (words !== said) player.postMessage({ seen, room: innerHeight, by: devicePixelRatio });
  said = words;
}
const soon = () => { frame ??= requestAnimationFrame(look); };
function open(name: string, canvas: HTMLCanvasElement, given: Scene) {
  const own = canvas.transferControlToOffscreen();
  scenes.set(name, { host: canvas, ...given, canvas });
  player.postMessage({ name, canvas: own }, [own]);
  new ResizeObserver(soon).observe(canvas);
  look();
}

function wired(host: HTMLElement) {
  const floor = host.querySelector<HTMLElement>(".floor")!, world = host.querySelector<HTMLElement>(".world")!, spots = new Map([...world.querySelectorAll<HTMLElement>(".spot")].map(spot => [spot.dataset.id!, spot])), cables: string[][] = JSON.parse(floor.dataset.cables!);
  const place = (spot: HTMLElement) => { const { style } = spot, { offsetWidth, offsetHeight } = spot.querySelector<HTMLElement>(":scope > *")!, [x, y] = ["--x", "--y"].map(name => parseFloat(style.getPropertyValue(name))); return [x, y, x + offsetWidth, y + offsetHeight]; };
  const nodes = new Map([...world.querySelectorAll<HTMLElement>(".node[data-node]")].map(node => [node.dataset.node!, node]));
  const owner = (id: string) => nodes.get(id)!.closest<HTMLElement>(".spot")!.dataset.id!;
  const ends = cables.map(([from, out, to, into]) => [[from, "output", out], [to, "input", into]].map(([id, side, port]) => nodes.get(id)!.querySelector(`:scope > .jack[data-side="${side}"][data-port="${port}"] .plug`)));
  const ropes = world.querySelectorAll<SVGGElement>(".cables [data-cable]");
  let shown: string | null = null, seen: string[] | null = null;
  floor.querySelector(".canvas")!.classList.add("entire");
  function look() {
    const boxes = seen!.map(id => place(spots.get(id)!)), [left, top, right, bottom] = [0, 1, 2, 3].map(i => Math[i < 2 ? "min" : "max"](...boxes.map(box => box[i]))), { clientWidth: wide, clientHeight: high } = floor, pad = min(wide, high) * 0.07;
    const scale = min(0.62, (wide - 2 * pad) / (right - left), (high - 2 * pad) / (bottom - top));
    world.style.transform = `translate(${(wide - scale * (left + right)) / 2}px, ${(high - scale * (top + bottom)) / 2}px) scale(${scale})`;
  }
  new ResizeObserver(() => { if (seen) look(); }).observe(floor);
  return (there: string[], view: string[]) => {
    const key = there + "|" + view;
    if (key === shown) return;
    shown = key; seen = view;
    for (const [id, spot] of spots) spot.classList.toggle("out", !there.includes(id));
    const live = cables.map(([from, , to]) => there.includes(owner(from)) && there.includes(owner(to))), plugged = new Set(ends.flatMap((pair, i) => live[i] ? pair : []));
    for (const rope of ropes) rope.classList.toggle("out", !live[Number(rope.dataset.cable)]);
    for (const plug of ends.flat()) plug?.classList.toggle("out", !plugged.has(plug));
    look();
  };
}
function wave() {
  const at = read([...document.querySelectorAll<HTMLElement>(".walk .step")], () => 0.62), show = wired($(".wiring"));
  const all = ["distribute", "map", "pose", "mesh", "instance", "oscillator", "interpolate"], views = ([[all, all], [1, ["distribute"]], [2, ["map"]], [3, ["pose"]], [5, ["mesh", "instance"]], [7, ["oscillator", "interpolate"]], [7, all]] satisfies [string[] | number, string[]][]).map(([there, view]): [string[], string[]] => [Array.isArray(there) ? there : all.slice(0, there), view]);
  open("wave", $("#wave"), { goal: () => max(0, at()), show: () => show(...views[max(0, min(views.length - 1, Math.floor(at() + 0.4)))]) });
}

function sky() {
  const canvas = $<HTMLCanvasElement>("#sky"), section = $("#standards");
  let armed = false, flies = false;
  const show = () => {
    const { top, bottom } = section.getBoundingClientRect();
    if (top > innerHeight || bottom < 0) armed ||= !flies;
    else if (armed && !flies && top < innerHeight * 0.45 && bottom > innerHeight * 0.5) {
      armed = false; flies = true; canvas.hidden = false;
      player.postMessage({ flies: scrollY });
    }
  };
  canvas.hidden = false;
  open("sky", canvas, {
    show: () => { if (canvas.classList.contains("ready")) show(); }, goal: () => flies ? scrollY : 0,
    hide() { flies = false; canvas.hidden = true; },
    ready() { const { top } = section.getBoundingClientRect(); armed = top > innerHeight * 0.45; canvas.hidden = true; soon(); },
  });
}
function prepare() {
  const now = performance.now(), calm = now - moved > 160, next = waiting.findIndex(([host]) => {
    const { top, bottom } = host.getBoundingClientRect(), far = max(top - innerHeight, -bottom) / innerHeight;
    return far < 0.4 || calm && (far < 1.5 || now > 5000 && innerWidth > 700);
  });
  if (next >= 0) waiting.splice(next, 1)[0][1]();
  if (waiting.length) setTimeout(prepare, 120);
}
function rest() {
  waiting.push([$("#tag"), () => open("tag", $("#tag"), { goal: ({ top, height }) => part(innerHeight - top, 0, innerHeight + height) })], [$("#wave"), wave]);
  if (!still) waiting.push([$("#standards"), sky]);
  prepare();
}

function start() {
  if (!HTMLCanvasElement.prototype.transferControlToOffscreen) return lose();
  player = new Worker(new URL("player.js", import.meta.url), { type: "module", name: still ? "still" : "" });
  player.onerror = lose;
  const begun = new Promise<void>(done => {
    player.onmessage = ({ data: { name, ready, lost, gone } }) => {
      const scene = scenes.get(name);
      if (ready || lost) scene?.canvas.classList.add(ready ? "ready" : "lost");
      if (ready) scene?.ready?.();
      if (gone) scene?.hide?.();
      done();
    };
  });
  fetch("art/fall.bin").then(answer => answer.arrayBuffer()).then(file => player.postMessage({ file }, [file]));
  open("drop", $("#drop"), { goal: ({ height }) => min(1, scrollY / (height * 0.95)), ready: () => setTimeout(() => $(".title img")?.remove(), 1000) });
  addEventListener("scroll", () => { moved = performance.now(); soon(); }, { passive: true });
  for (const [host, name] of [[globalThis, "resize"], [document, "visibilitychange"], [document, "prerenderingchange"]] as const) host.addEventListener(name, soon);
  const laid = new Promise<void>(done => { if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", () => done(), { once: true }); else done(); });
  Promise.all([laid, Promise.race([begun, new Promise<void>(done => setTimeout(done, 1500))])]).then(rest);
}
start();
