const engine = new URL("$engine", import.meta.url), scenes = new Map(), idle = 5000;
const look = new CSSStyleSheet();
look.replaceSync(`:host { display: block; position: relative; object-fit: contain; }
canvas { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: inherit; object-position: inherit; }
canvas:not(.live), canvas.live ~ slot { visibility: hidden; }`);
let worker, count = 0, ending;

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
const facts = { Scroll: scrolled, "Page area": place };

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

class GemmaScene extends HTMLElement {
  #canvas;
  #watches;
  #told;
  #id;
  #size;
  #within = new Set();

  constructor() {
    super();
    this.attachShadow({ mode: "open" }).adoptedStyleSheets = [look];
    this.shadowRoot.append(document.createElement("slot"));
  }

  connectedCallback() {
    if (!navigator.gpu) return;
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
    tell(["open", this.#id, new URL(this.getAttribute("src"), document.baseURI).href, canvas, this.#news()], [canvas]);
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
    if (name === "live") this.#canvas.className = "live";
    if (name === "fault") {
      this.failed = true;
      this.#canvas.className = "";
      this.#end();
      console.error(given);
    }
    this.dispatchEvent(new CustomEvent(name, { detail: given }));
  }
}
customElements.define("gemma-scene", GemmaScene);
