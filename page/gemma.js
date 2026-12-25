const engine = new URL("$engine", import.meta.url), scenes = new Map(), idle = 5000;
const look = new CSSStyleSheet();
look.replaceSync(`:host { display: block; position: relative; }
canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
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

const near = new IntersectionObserver(all => { for (const { target, isIntersecting } of all) target.look(isIntersecting); }, { rootMargin: "20%" });
const sized = new ResizeObserver(all => {
  for (const { target, devicePixelContentBoxSize: [real] = [], contentBoxSize: [box] } of all)
    target.host.resize(real ? [real.inlineSize, real.blockSize] : [box.inlineSize, box.blockSize].map(n => Math.round(n * devicePixelRatio)));
});

class GemmaScene extends HTMLElement {
  #canvas;
  #id;
  #size;
  #near = false;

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
    near.observe(this);
  }

  disconnectedCallback() {
    if (!this.#canvas) return;
    near.unobserve(this);
    sized.unobserve(this.#canvas);
    this.#canvas.remove();
    this.#canvas = this.#size = undefined;
    this.#near = false;
    this.#end();
  }

  #end() {
    if (!this.#id) return;
    tell(["close", this.#id]);
    scenes.delete(this.#id);
    this.#id = undefined;
    if (!scenes.size) ending = setTimeout(() => {
      worker?.terminate();
      worker = undefined;
    }, idle);
  }

  #begin() {
    if (this.#id || !this.#near || !this.#size || this.failed) return;
    const canvas = this.#canvas.transferControlToOffscreen();
    scenes.set(this.#id = ++count, this);
    tell(["open", this.#id, new URL(this.getAttribute("src"), document.baseURI).href, canvas, this.#size], [canvas]);
    tell(["look", this.#id, true]);
  }

  look(seen) {
    this.#near = seen;
    if (this.#id) tell(["look", this.#id, seen]);
    this.#begin();
  }

  resize(size) {
    if (!size.every(n => n > 0)) return;
    this.#size = size;
    if (this.#id) tell(["resize", this.#id, size]);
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
