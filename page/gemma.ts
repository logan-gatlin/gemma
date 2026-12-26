import type { Order, Said, State } from "./worker.ts";

interface Screen extends HTMLCanvasElement { host?: GemmaScene }
type Watch = (scene: GemmaScene, own: DOMRect, size: readonly number[]) => readonly unknown[] | null;
const engine = new URL("$engine", import.meta.url), scenes = new Map<number, GemmaScene>(), idle = 5000;
const look = new CSSStyleSheet();
look.replaceSync(`:host { display: block; position: relative; object-fit: cover; }
canvas, img, ::slotted(img) { display: block; width: 100%; height: 100%; }
slot, canvas, img, ::slotted(img) { object-fit: inherit; object-position: inherit; }
canvas { position: absolute; inset: 0; }
canvas:not(.live), canvas.live ~ slot { visibility: hidden; }`);
const night = matchMedia("(prefers-color-scheme: dark)"), calm = matchMedia("(prefers-reduced-motion: reduce)"), none = "This browser can't draw in the background, so this scene is a still picture.";
const valued = (name: string) => `Page value ${name}`;
let worker: Worker | undefined, ready = false, count = 0, ending: ReturnType<typeof setTimeout> | undefined, hand: { readonly x: number; readonly y: number; readonly on: GemmaScene | null } | undefined;

function broken(why: string) {
  worker?.terminate();
  worker = undefined;
  for (const scene of [...scenes.values()]) scene.hear([0, "fault", `The engine could not be started, so this scene is a still picture. ${why}`.trim()]);
}
function begun() {
  ready = false;
  try {
    const own = new Worker(engine, { type: "module" }), fails = (why = "") => { if (worker === own && !ready) broken(why); };
    own.onmessage = ({ data }: MessageEvent<Said>) => {
      ready = true;
      scenes.get(data[0])?.hear(data);
    };
    own.onerror = ({ message }) => fails(message);
    own.onmessageerror = () => fails();
    return own;
  } catch (error) {
    setTimeout(() => broken(String(error)));
  }
}
function tell(message: Order, moved: Transferable[] = []) {
  clearTimeout(ending);
  if (message[0] === "open") worker ??= begun();
  worker?.postMessage(message, moved);
}

const place: Watch = (_, { left, top, width, height }, size) => {
  const real = devicePixelRatio, { clientWidth: wide } = document.documentElement;
  return [...size, real * (left + width / 2 - wide / 2), real * (innerHeight / 2 - top - height / 2), real * wide, real * innerHeight, real];
};

function scrolled(scene: HTMLElement, own: DOMRect) {
  const root = document.scrollingElement ?? document.documentElement, at = root.scrollTop;
  let stuck: HTMLElement | null = scene;
  while (stuck && getComputedStyle(stuck).position !== "sticky") stuck = stuck.parentElement;
  const section = ((stuck ? stuck.parentElement : scene.closest<HTMLElement>("section") ?? scene.parentElement) ?? scene).getBoundingClientRect();
  const held = stuck ? [parseFloat(getComputedStyle(stuck).top) || 0, stuck.offsetHeight] : [0, 0];
  return [at, root.scrollHeight - innerHeight, innerHeight, at + section.top, section.height, at + own.top, own.height, ...held].map(n => n * devicePixelRatio);
}
function wishes(scene: HTMLElement) {
  const { colorScheme } = getComputedStyle(scene), dark = colorScheme.includes("dark");
  return [dark === colorScheme.includes("light") ? night.matches : dark, calm.matches];
}
function pointed(scene: GemmaScene, { left, top, width, height }: DOMRect, size: readonly number[]) {
  if (!hand) return null;
  const real = devicePixelRatio;
  return [real * (hand.x - left - width / 2), real * (top + height / 2 - hand.y), hand.on === scene, ...size];
}
const facts: Readonly<Record<string, Watch | undefined>> = { Scroll: scrolled, "Page area": place, Pointer: pointed, Preferences: wishes };

const [FAR, NEAR, SEEN] = [0, 1, 2];
const margins = ([[NEAR, "100%"], [SEEN, "20%"]] as const).map(([near, rootMargin]) =>
  new IntersectionObserver(all => { for (const { target, isIntersecting } of all) (target as GemmaScene).look(near, isIntersecting); }, { rootMargin }));
const sized = new ResizeObserver(all => {
  for (const { target, devicePixelContentBoxSize: [real] = [], contentBoxSize: [box] } of all)
    (target as Screen).host?.resize(real ? [real.inlineSize, real.blockSize] : [box.inlineSize, box.blockSize].map(n => Math.round(n * devicePixelRatio)));
});

const watching = new Set<GemmaScene>();
let soon = false;
function moved() {
  if (soon || !watching.size) return;
  soon = true;
  requestAnimationFrame(() => {
    soon = false;
    for (const scene of watching) scene.tell();
  });
}
addEventListener("scroll", moved, { capture: true, passive: true });
addEventListener("resize", moved);
for (const wish of [night, calm]) wish.addEventListener("change", moved);
const styled = new MutationObserver(moved), laid = new ResizeObserver(moved);

const holds = ({ left, right, top, bottom }: DOMRect, { x, y }: { readonly x: number; readonly y: number }) => x >= left && x <= right && y >= top && y <= bottom;
function point(event: PointerEvent) {
  if (!event.isPrimary) return;
  const { type, clientX: x, clientY: y, button } = event, at = { x, y };
  let on = hand?.on ?? null;
  if (type === "pointerdown" && !button) on = [...watching].filter(scene => holds(scene.getBoundingClientRect(), at)).at(-1) ?? null;
  if (type === "pointerup" && !button || type === "pointercancel") on = null;
  hand = { ...at, on };
  moved();
}
for (const type of ["pointermove", "pointerdown", "pointerup", "pointercancel"] as const) addEventListener(type, point, { capture: true, passive: true });

class GemmaScene extends HTMLElement {
  readonly #root = this.attachShadow({ mode: "open" });
  readonly #still = Object.assign(new Image(), { loading: "lazy" as const, alt: "" });
  #canvas?: Screen;
  #watches: readonly string[] = [];
  #told: Record<string, readonly unknown[]> = {};
  #id?: number;
  #size?: readonly number[];
  readonly #within = new Set<number>();
  readonly #given = new Map<string, readonly unknown[]>();
  readonly #taken = new Map<string, unknown>();
  readonly #asked: ((state: State | null) => void)[] = [];
  live = false;
  failed: string | null = null;

  constructor() {
    super();
    const slot = document.createElement("slot");
    slot.append(this.#still);
    this.#root.adoptedStyleSheets = [look];
    this.#root.append(slot);
  }

  get #why(): State | null { return this.failed === null ? null : { failed: this.failed }; }

  get #src() { return this.getAttribute("src") ?? ""; }

  connectedCallback() {
    for (const part of [document.documentElement, document.body]) styled.observe(part, { attributes: true });
    laid.observe(document.body);
    this.#still.src = this.#src.replace(/\.json$/, ".svg");
    if (!HTMLCanvasElement.prototype.transferControlToOffscreen) {
      if (!this.failed) setTimeout(() => this.#fail(none));
      this.failed = none;
      return;
    }
    const canvas: Screen = this.#canvas = document.createElement("canvas");
    canvas.host = this;
    this.#root.prepend(canvas);
    try { sized.observe(canvas, { box: "device-pixel-content-box" }); } catch { sized.observe(canvas); }
    for (const margin of margins) margin.observe(this);
  }

  disconnectedCallback() {
    if (!this.#canvas) return;
    for (const margin of margins) margin.unobserve(this);
    sized.unobserve(this.#canvas);
    this.#canvas.remove();
    this.#canvas = this.#size = undefined;
    this.live = false;
    this.#within.clear();
    this.#end();
  }

  #end() {
    if (!this.#id) return;
    tell(["close", this.#id]);
    watching.delete(this);
    scenes.delete(this.#id);
    this.#id = undefined;
    for (const answer of this.#asked.splice(0)) answer(this.#why);
    if (!scenes.size) ending = setTimeout(() => {
      worker?.terminate();
      worker = undefined;
    }, idle);
  }

  #begin() {
    if (this.#id || !this.#canvas || !this.#within.size || !this.#size || this.failed) return;
    const canvas = this.#canvas.transferControlToOffscreen();
    this.#watches = Object.keys(facts);
    this.#told = {};
    const id = this.#id = ++count;
    scenes.set(id, this);
    tell(["open", id, new URL(this.#src, document.baseURI).href, canvas, { ...this.#news(), ...Object.fromEntries(this.#given) }], [canvas]);
    this.#look(id);
  }

  #look(id: number) {
    const near = Math.max(FAR, ...this.#within);
    if (near === SEEN) watching.add(this); else watching.delete(this);
    if (near) this.tell();
    tell(["look", id, near]);
  }

  #news() {
    const own = this.getBoundingClientRect(), news: Record<string, readonly unknown[]> = {};
    for (const name of this.#watches) {
      const value = facts[name]?.(this, own, this.#size ?? []), old = this.#told[name];
      if (value && !value.every((n, i) => n === old?.[i])) news[name] = this.#told[name] = value;
    }
    return news;
  }

  tell() {
    const news = this.#news();
    if (this.#id && Object.keys(news).length) tell(["touch", this.#id, news]);
  }

  look(near: number, within: boolean) {
    if (within) this.#within.add(near); else this.#within.delete(near);
    if (this.#id) this.#look(this.#id); else this.#begin();
  }

  resize(size: readonly number[]) {
    if (!size.every(n => n > 0)) return;
    this.#size = size;
    if (this.#id) this.tell();
    this.#begin();
  }

  set(name: string, value: unknown = null) {
    const control = valued(name), given = [value], said = JSON.stringify(given);
    if (said === JSON.stringify(this.#given.get(control) ?? [null])) return;
    this.#given.set(control, structuredClone(given));
    if (this.#id) tell(["touch", this.#id, { [control]: given }]);
  }

  get(name: string) { return this.#taken.get(name) ?? null; }

  async state() {
    if (!this.#id) return this.#why;
    tell(["state", this.#id]);
    return new Promise<State | null>(done => this.#asked.push(done));
  }

  restart() {
    if (this.#id) tell(["restart", this.#id]);
  }

  hear([, name, given]: Said) {
    if (name === "watches") this.#watches = given;
    if (name === "value") this.#taken.set(given.name, given.value);
    if (name === "live" || name === "dark") {
      this.live = name === "live";
      if (this.#canvas) this.#canvas.className = this.live ? "live" : "";
    }
    if (name === "fault") {
      this.failed = given;
      if (this.#canvas) this.#canvas.className = "";
      this.#end();
      return this.#fail(given);
    }
    if (name === "state") return this.#asked.shift()?.(given);
    if (name === "trouble") return console.error(`${this.#src}: ${given}`);
    this.dispatchEvent(new CustomEvent(name, { detail: given }));
  }

  #fail(said: string) {
    this.live = false;
    this.failed = said;
    console.error(`${this.#src}: ${said}`);
    this.dispatchEvent(new CustomEvent("fault", { detail: said }));
  }
}
if (!customElements.get("gemma-scene")) customElements.define("gemma-scene", GemmaScene);
