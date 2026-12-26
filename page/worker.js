import { warm, webgpu } from "./gpu.js";
import { hash } from "./shims.js";
import { worlds } from "./world.js";

const files = new Map(), loads = new Map(), scenes = new Map(), longest = 1 / 15, patience = 12, away = 3000, often = 1000, [FAR, NEAR, SEEN] = [0, 1, 2];
const wall = performance.now.bind(performance), open = worlds(path => files.get(path) ?? null, decode, webgpu), own = location.pathname.split("/").at(-1);
const spread = async bytes => new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).arrayBuffer());
let looping = false;

async function decode(bytes, most) {
  const picture = await createImageBitmap(new Blob([bytes])).catch(() => { throw { code: "ERR_IMAGE_UNKNOWN_FORMAT" }; }), { width, height } = picture;
  if (width * height > most) throw { code: "ERR_IMAGE_TOO_MANY_PIXELS" };
  const pen = new OffscreenCanvas(width, height).getContext("2d", { willReadFrequently: true });
  pen.drawImage(picture, 0, 0);
  picture.close();
  return { width, height, data: new Uint8Array(pen.getImageData(0, 0, width, height).data.buffer) };
}

function load(url, kind) {
  if (!loads.has(url)) loads.set(url, fetch(url).then(answer => {
    if (!answer.ok) throw new Error(`${url} could not be loaded: ${answer.status}`);
    return answer[kind]();
  }));
  return loads.get(url);
}

class Scene {
  constructor(id, canvas) {
    Object.assign(this, { id, near: FAR, busy: false, still: false, lit: false, last: null, checked: 0, frames: [], given: new Map(), out: new Map(), troubles: new Map() });
    this.onto = { context: canvas.getContext("webgpu"), format: navigator.gpu.getPreferredCanvasFormat() };
  }

  async open(url) {
    const { engine, nodes: kinds, assets, folders, recorded, shaders, ...plan } = structuredClone(await load(url, "json")), inside = new Map(Object.entries(folders)), at = file => new URL(file, url).href, get = file => load(at(file), "arrayBuffer");
    if (engine !== own) throw "This scene and gemma.js come from different versions of Gemma, so this scene is a still picture.";
    warm(shaders);
    const [{ nodes, helpers, woven }] = await Promise.all([
      import(at(kinds)),
      ...Object.entries(assets).map(async ([path, file]) => (path.startsWith("/made/") ? files : inside).set(path, await get(file))),
      ...Object.entries(recorded).map(async ([id, file]) => { recorded[id] = await spread(await get(file)); }),
    ]);
    if (this.closed) return;
    const parts = { nodes, helpers, weave: (_, text) => woven[hash(text)] }, world = open(plan, { parts, asset: path => inside.get(path) ?? null, recorded, heard: controls => postMessage([this.id, "watches", controls]), drives: (name, value) => this.drives(name, value) });
    for (const [control, value] of this.given) world.touch(control, value);
    await world.listen();
    if (this.closed) return world.close();
    this.world = world;
    this.time = this.first = 0.5 / world.hz;
    wake();
  }

  touch(news) {
    for (const [control, value] of Object.entries(news)) {
      this.given.set(control, value);
      this.world?.touch(control, value);
    }
    this.stir();
  }

  drives(name, value) {
    const now = JSON.stringify(value);
    if (this.out.get(name) === now) return;
    this.out.set(name, now);
    postMessage([this.id, "value", { name, value }]);
  }

  check(now) {
    this.checked = now;
    for (const [node, said] of Object.entries(this.world.faults)) {
      const [first] = said.split("\n    at ");
      if (this.troubles.get(node) === first) continue;
      this.troubles.set(node, first);
      postMessage([this.id, "trouble", `${node}: ${first}`]);
    }
  }

  stir() {
    this.touched = true;
    this.still = false;
    this.wait();
  }

  restart() {
    this.stir();
    this.last = null;
    this.time = this.first;
    this.world?.restart();
  }

  look(near) {
    this.near = near;
    this.last = null;
    this.wait();
  }

  wait() {
    clearTimeout(this.leaving);
    if (this.near === FAR || this.still) this.leaving = setTimeout(() => this.rest(), away);
  }

  rest() {
    if (this.busy) return this.wait();
    if (!this.lit) return;
    this.world.rest();
    if (this.near !== FAR) return;
    this.dark();
    this.onto.context.unconfigure();
    this.onto.context.canvas.width = this.onto.context.canvas.height = 1;
    this.onto.device = undefined;
  }

  dark() {
    this.world?.dim();
    this.lit = this.still = false;
  }

  went(passed) {
    const { hz } = this.world, ticks = passed * hz, whole = Math.round(ticks);
    if (!whole || Math.abs(ticks - whole) > 0.1) return this.time + Math.min(longest, passed);
    return (Math.floor(this.time * hz) + Math.min(whole, longest * hz)) / hz + this.first;
  }

  async frame(now) {
    const { world } = this, start = wall(), behind = world.hanging, passed = this.last === null ? 0 : (now - this.last) / 1000;
    if (!this.still && !(behind && this.ahead)) {
      this.last = this.near === SEEN ? now : null;
      this.touched = false;
      this.ahead = behind;
      this.time = this.went(passed);
      const went = await world.advance(this.time, this.shown ? patience : undefined);
      if (this.closed) return;
      if (!went.reached) this.time = Math.min(this.time, went.time + this.first);
      this.rests = went.next === null && !went.running;
    }
    if (world.hang(this.onto) && this.rests && !this.touched) {
      this.still = true;
      this.last = null;
      this.wait();
    }
    if (this.still || now - this.checked > often) this.check(now);
    if (this.frames.push([passed * 1000, wall() - start]) > 1200) this.frames.shift();
    this.lit = world.lit;
    if (this.shown || !this.lit) return;
    this.shown = true;
    postMessage([this.id, "live"]);
  }

  get active() { return !this.busy && !!this.world && !this.still && (this.near === SEEN || this.near === NEAR && !this.lit); }

  async tend(now) {
    if (!this.active) return;
    this.busy = true;
    try {
      await this.frame(now);
    } catch (error) {
      this.fail(error);
    } finally { this.busy = false; }
  }

  fail(error) {
    postMessage([this.id, "fault", String(error?.stack ?? error?.message ?? error)]);
    this.close();
  }

  close() {
    this.closed = true;
    clearTimeout(this.leaving);
    this.world?.close();
    this.onto.context.unconfigure();
    scenes.delete(this.id);
  }
}

function loop(now) {
  looping = [...scenes.values()].some(scene => scene.busy || scene.active);
  if (looping) requestAnimationFrame(loop);
  for (const scene of scenes.values()) scene.tend(now);
}
function wake() {
  if (!looping) requestAnimationFrame(loop);
  looping = true;
}

const orders = {
  open(id, url, canvas, given) {
    const scene = new Scene(id, canvas);
    scenes.set(id, scene);
    scene.touch(given);
    scene.open(url).catch(error => scene.fail(error));
  },
  state(id) {
    const { frames, time, still, lit, world } = scenes.get(id) ?? {};
    postMessage([id, "state", { frames, time, still, lit, faults: world?.faults, memory: world?.held }]);
  },
};
addEventListener("lost", () => {
  for (const scene of scenes.values()) scene.dark();
  wake();
});
onmessage = ({ data: [name, id, ...given] }) => {
  if (orders[name]) orders[name](id, ...given); else scenes.get(id)?.[name](...given);
  wake();
};
