const engine = new URL("$engine", import.meta.url), scenes = new Map(), idle = 5000;
const look = new CSSStyleSheet();
look.replaceSync(`:host { display: block; position: relative; object-fit: cover; }
canvas, img, ::slotted(img) { display: block; width: 100%; height: 100%; }
slot, canvas, img, ::slotted(img) { object-fit: inherit; object-position: inherit; }
canvas { position: absolute; inset: 0; }
canvas:not(.live), canvas.live ~ slot { visibility: hidden; }`);
const night = matchMedia("(prefers-color-scheme: dark)"), calm = matchMedia("(prefers-reduced-motion: reduce)"), none = "This browser has no WebGPU, so this scene is a still picture.";
const valued = name => `Page value ${name}`;
let worker, count = 0, ending, hand;

function tell(message, moved) {
  clearTimeout(ending);
  if (!worker) {
    worker = new Worker(engine, { type: "module" });
    worker.onmessage = ({ data: [id, name, ...given] }) => scenes.get(id)?.hear(name, ...given);
  }
  worker.postMessage(message, moved);
}

const place = (scene, { left, top, width, height }, size) => {
  const real = devicePixelRatio, { clientWidth: wide } = document.documentElement;
  return [...size, real * (left + width / 2 - wide / 2), real * (innerHeight / 2 - top - height / 2), real * wide, real * innerHeight];
};

function scrolled(scene, own) {
  const root = document.scrollingElement ?? document.documentElement, at = root.scrollTop;
  let stuck = scene;
  while (stuck && getComputedStyle(stuck).position !== "sticky") stuck = stuck.parentElement;
  const section = (stuck ? stuck.parentElement : scene.closest("section") ?? scene.parentElement ?? scene).getBoundingClientRect();
  const held = stuck ? [parseFloat(getComputedStyle(stuck).top) || 0, stuck.offsetHeight] : [0, 0];
  return [at, root.scrollHeight - innerHeight, innerHeight, at + section.top, section.height, at + own.top, own.height, ...held].map(n => n * devicePixelRatio);
}
function wishes(scene) {
  const { colorScheme } = getComputedStyle(scene), dark = colorScheme.includes("dark");
  return [dark === colorScheme.includes("light") ? night.matches : dark, calm.matches];
}
function pointed(scene, { left, top, width, height }, size) {
  if (!hand) return null;
  const real = devicePixelRatio;
  return [real * (hand.x - left - width / 2), real * (top + height / 2 - hand.y), hand.on === scene, ...size];
}
const facts = { Scroll: scrolled, "Page area": place, Pointer: pointed, Preferences: wishes };

const [FAR, NEAR, SEEN] = [0, 1, 2];
const margins = [[NEAR, "100%"], [SEEN, "20%"]].map(([near, rootMargin]) =>
  new IntersectionObserver(all => { for (const { target, isIntersecting } of all) target.look(near, isIntersecting); }, { rootMargin }));
const sized = new ResizeObserver(all => {
  for (const { target, devicePixelContentBoxSize: [real] = [], contentBoxSize: [box] } of all)
    target.host.resize(real ? [real.inlineSize, real.blockSize] : [box.inlineSize, box.blockSize].map(n => Math.round(n * devicePixelRatio)));
});

const watching = new Set();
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

const holds = ({ left, right, top, bottom }, { x, y }) => x >= left && x <= right && y >= top && y <= bottom;
function point(event) {
  if (!event.isPrimary) return;
  const { type, clientX: x, clientY: y, button } = event, at = { x, y };
  let on = hand?.on ?? null;
  if (type === "pointerdown" && !button) on = [...watching].filter(scene => holds(scene.getBoundingClientRect(), at)).at(-1) ?? null;
  if (type === "pointerup" && !button || type === "pointercancel") on = null;
  hand = { ...at, on };
  moved();
}
for (const type of ["pointermove", "pointerdown", "pointerup", "pointercancel"]) addEventListener(type, point, { capture: true, passive: true });

class GemmaScene extends HTMLElement {
  #canvas;
  #still;
  #watches;
  #told;
  #id;
  #size;
  #within = new Set();
  #given = new Map();
  #taken = new Map();
  live = false;
  failed = null;

  constructor() {
    super();
    this.attachShadow({ mode: "open" }).adoptedStyleSheets = [look];
    this.shadowRoot.append(document.createElement("slot"));
    this.shadowRoot.lastChild.append(this.#still = Object.assign(new Image(), { loading: "lazy", alt: "" }));
  }

  connectedCallback() {
    for (const part of [document.documentElement, document.body]) styled.observe(part, { attributes: true });
    laid.observe(document.body);
    this.#still.src = this.getAttribute("src").replace(/\.json$/, ".svg");
    if (!navigator.gpu) {
      if (!this.failed) setTimeout(() => this.#fail(none));
      this.failed = none;
      return;
    }
    this.#canvas = document.createElement("canvas");
    this.#canvas.host = this;
    this.shadowRoot.prepend(this.#canvas);
    try { sized.observe(this.#canvas, { box: "device-pixel-content-box" }); } catch { sized.observe(this.#canvas); }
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
    if (!scenes.size) ending = setTimeout(() => {
      worker?.terminate();
      worker = undefined;
    }, idle);
  }

  #begin() {
    if (this.#id || !this.#within.size || !this.#size || this.failed) return;
    const canvas = this.#canvas.transferControlToOffscreen();
    this.#watches = Object.keys(facts);
    this.#told = {};
    scenes.set(this.#id = ++count, this);
    tell(["open", this.#id, new URL(this.getAttribute("src"), document.baseURI).href, canvas, { ...this.#news(), ...Object.fromEntries(this.#given) }], [canvas]);
    this.#look();
  }

  #look() {
    const near = Math.max(FAR, ...this.#within);
    if (near === SEEN) watching.add(this); else watching.delete(this);
    if (near) this.tell();
    tell(["look", this.#id, near]);
  }

  #news() {
    const own = this.getBoundingClientRect(), news = {};
    for (const name of this.#watches) {
      const value = facts[name]?.(this, own, this.#size), old = this.#told[name];
      if (value && !value.every((n, i) => n === old?.[i])) news[name] = this.#told[name] = value;
    }
    return news;
  }

  tell() {
    const news = this.#news();
    if (Object.keys(news).length) tell(["touch", this.#id, news]);
  }

  look(near, within) {
    if (within) this.#within.add(near); else this.#within.delete(near);
    if (this.#id) this.#look(); else this.#begin();
  }

  resize(size) {
    if (!size.every(n => n > 0)) return;
    this.#size = size;
    if (this.#id) this.tell();
    this.#begin();
  }

  set(name, value = null) {
    const control = valued(name), given = [value], said = JSON.stringify(given);
    if (said === JSON.stringify(this.#given.get(control) ?? [null])) return;
    this.#given.set(control, structuredClone(given));
    if (this.#id) tell(["touch", this.#id, { [control]: given }]);
  }

  get(name) { return this.#taken.get(name) ?? null; }

  state() {
    if (!this.#id) return null;
    tell(["state", this.#id]);
    return new Promise(done => this.addEventListener("state", ({ detail }) => done(detail), { once: true }));
  }

  restart() {
    if (this.#id) tell(["restart", this.#id]);
  }

  hear(name, given) {
    if (name === "watches") this.#watches = given;
    if (name === "value") this.#taken.set(given.name, given.value);
    if (name === "live") {
      this.live = true;
      this.#canvas.className = "live";
    }
    if (name === "fault") {
      this.#canvas.className = "";
      this.#end();
      return this.#fail(given);
    }
    if (name === "trouble") return console.error(`${this.getAttribute("src")}: ${given}`);
    this.dispatchEvent(new CustomEvent(name, { detail: given }));
  }

  #fail(said) {
    this.live = false;
    this.failed = said;
    console.error(`${this.getAttribute("src")}: ${said}`);
    this.dispatchEvent(new CustomEvent("fault", { detail: said }));
  }
}
if (!customElements.get("gemma-scene")) customElements.define("gemma-scene", GemmaScene);
