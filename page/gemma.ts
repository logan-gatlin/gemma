import { follow } from "./facts.ts";
import type { playback } from "./playback.ts";
import type { Order, Plan, Said, State } from "./worker.ts";

interface Screen extends HTMLCanvasElement { host?: GemmaScene }
const engines = new Map<string, Engine>(), idle = 5000;
const look = new CSSStyleSheet();
look.replaceSync(`:host { display: block; position: relative; object-fit: cover; }
canvas, img, ::slotted(img) { display: block; width: 100%; height: 100%; }
slot, canvas, img, ::slotted(img) { object-fit: inherit; object-position: inherit; }
canvas { position: absolute; inset: 0; }
canvas:not(.live), canvas.live ~ slot { visibility: hidden; }`);
const none = "This browser can't draw in the background, so this scene is a still picture.";
const valued = (name: string) => `page:${name}`;
let count = 0;

class Engine {
  readonly url: string;
  readonly worker: Worker;
  readonly scenes = new Map<number, GemmaScene>();
  ending?: ReturnType<typeof setTimeout>;

  constructor(url: string) {
    this.url = url;
    const worker = this.worker = new Worker(url, { type: "module" });
    const fails = (why = "") => {
      this.stop();
      for (const scene of this.scenes.values()) scene.hear([0, "fault", `The engine could not be started, so this scene is a still picture. ${why}`.trim()]);
    };
    worker.onmessage = ({ data }: MessageEvent<Said>) => {
      worker.onerror = worker.onmessageerror = null;
      this.scenes.get(data[0])?.hear(data);
    };
    worker.onerror = ({ message }) => fails(message);
    worker.onmessageerror = () => fails();
    engines.set(url, this);
  }

  tell(message: Order, moved: Transferable[] = []) {
    clearTimeout(this.ending);
    this.worker.postMessage(message, moved);
    if (message[0] === "close" && this.scenes.delete(message[1]) && !this.scenes.size && engines.get(this.url) === this)
      this.ending = setTimeout(() => this.stop(), idle);
  }

  stop() {
    if (engines.get(this.url) === this) engines.delete(this.url);
    this.worker.terminate();
  }
}

const [FAR, NEAR, SEEN] = [0, 1, 2];
document.addEventListener("visibilitychange", () => {
  for (const engine of engines.values()) for (const scene of engine.scenes.values()) scene.visibility();
});
const margins = ([[NEAR, "100%"], [SEEN, "20%"]] as const).map(([near, rootMargin]) =>
  new IntersectionObserver(all => { for (const { target, isIntersecting } of all) (target as GemmaScene).look(near, isIntersecting); }, { rootMargin }));
const sized = new ResizeObserver(all => {
  for (const { target, devicePixelContentBoxSize: [real] = [], contentBoxSize: [box] } of all)
    (target as Screen).host?.resize(real ? [real.inlineSize, real.blockSize] : [box.inlineSize, box.blockSize].map(n => Math.round(n * devicePixelRatio)));
});

const watching = new Set<GemmaScene>();
const { facts, listen, moved, news } = follow(watching, scene => scene);
const styled = new MutationObserver(moved), laid = new ResizeObserver(moved);

class GemmaScene extends HTMLElement {
  readonly #root = this.attachShadow({ mode: "open" });
  readonly #still = Object.assign(new Image(), { loading: "lazy" as const, alt: "" });
  #canvas?: Screen;
  #watches: readonly string[] = [];
  #told: Record<string, readonly unknown[]> = {};
  #id?: number;
  #engine?: Engine;
  #audio?: ReturnType<typeof playback>;
  #listen?: () => void;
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
    this.#audio?.close();
    this.#listen = this.#audio = undefined;
    this.#engine?.tell(["close", this.#id]);
    watching.delete(this);
    this.#engine = this.#id = undefined;
    for (const answer of this.#asked.splice(0)) answer(this.#why);
  }

  async #begin() {
    if (this.#id || !this.#canvas || !this.#within.size || !this.#size || this.failed) return;
    const id = this.#id = ++count;
    try {
      const url = new URL(this.#src, document.baseURI).href, answer = await fetch(url);
      if (!answer.ok) throw new Error(`${url} could not be loaded: ${answer.status}`);
      const plan: Plan = await answer.json(), base = answer.url || url;
      if (this.#id !== id) return;
      const file = new URL(plan.engine, base).href, engine = this.#engine = engines.get(file) ?? new Engine(file);
      engine.scenes.set(id, this);
      const canvas = this.#canvas.transferControlToOffscreen();
      this.#watches = Object.keys(facts);
      this.#told = {};
      engine.tell(["open", id, base, plan, canvas, { ...this.#news(), ...Object.fromEntries(this.#given) }], [canvas]);
      const { audio } = plan;
      if (audio) {
        this.#listen = () => {
          this.#listen = undefined;
          (import(new URL(audio.player, base).href) as Promise<typeof import("./playback.ts")>).then(({ playback }) => {
            if (this.#id !== id) return;
            this.#audio = playback(this, new URL(audio.worklet, base).href, plan.live[2], port => engine.tell(["listen", id, port], port ? [port] : []));
            this.#audio.show(this.live);
          }).catch(error => console.error(error));
        };
        if (!audio.deferred) this.#listen();
      }
      this.visibility();
      this.#asked.forEach(() => engine.tell(["state", id]));
    } catch (error) {
      if (this.#id === id) this.hear([id, "fault", String(error)]);
    }
  }

  visibility() {
    const id = this.#id;
    if (!id) return;
    const near = document.hidden ? FAR : Math.max(FAR, ...this.#within);
    if (near === SEEN) watching.add(this); else watching.delete(this);
    if (near) this.tell();
    this.#engine?.tell(["look", id, near]);
  }

  #news(wheel = 0) {
    return news(this, this.#size ?? [], this.#watches, this.#told, wheel);
  }

  tell(wheel = 0) {
    const news = this.#news(wheel);
    if (this.#id && Object.keys(news).length) this.#engine?.tell(["touch", this.#id, news]);
  }

  look(near: number, within: boolean) {
    if (within) this.#within.add(near); else this.#within.delete(near);
    if (this.#id) this.visibility(); else this.#begin();
  }

  resize(size: readonly number[]) {
    if (!size.every(n => n > 0)) return;
    this.#size = size;
    if (this.#id) this.tell();
    this.#begin();
  }

  set(name: string, value: unknown = null) {
    if (Object.hasOwn(facts, valued(name))) return;
    const control = valued(name), given = [value], said = JSON.stringify(given);
    if (said === JSON.stringify(this.#given.get(control) ?? [null])) return;
    this.#given.set(control, structuredClone(given));
    if (this.#id) this.#engine?.tell(["touch", this.#id, { [control]: given }]);
  }

  get(name: string) { return this.#taken.get(name) ?? null; }

  async state() {
    if (!this.#id) return this.#why;
    this.#engine?.tell(["state", this.#id]);
    return new Promise<State | null>(done => this.#asked.push(done));
  }

  restart() {
    if (this.#id) this.#engine?.tell(["restart", this.#id]);
    this.#audio?.restart();
  }

  hear([, name, given]: Said) {
    if (name === "audible") return this.#listen?.();
    if (name === "watches") listen(this.#watches = given);
    if (name === "value") this.#taken.set(given.name, given.value);
    if (name === "live" || name === "dark") {
      this.live = name === "live";
      this.#audio?.show(this.live);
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
