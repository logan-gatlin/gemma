import { woven } from "gemma:parts";
import { hash } from "./shims.js";
import { worlds } from "./world.js";

const files = new Map(), loads = new Map(), scenes = new Map(), longest = 1 / 15, patience = 12;
const wall = performance.now.bind(performance), open = worlds(path => files.get(path) ?? null, (_, text) => woven[hash(text)]);
let looping = false;

function load(url, kind) {
  if (!loads.has(url)) loads.set(url, fetch(url).then(answer => {
    if (!answer.ok) throw new Error(`${url} could not be loaded: ${answer.status}`);
    return answer[kind]();
  }));
  return loads.get(url);
}

class Scene {
  constructor(id, canvas, size) {
    Object.assign(this, { id, size, seen: false, busy: false, still: false, last: null, frames: [] });
    this.onto = { context: canvas.getContext("webgpu"), format: navigator.gpu.getPreferredCanvasFormat() };
  }

  async open(url) {
    const { assets, ...plan } = structuredClone(await load(url, "json"));
    await Promise.all(Object.entries(assets).map(async ([path, file]) => files.set(path, await load(new URL(file, url).href, "arrayBuffer"))));
    if (this.closed) return;
    this.world = open(plan, this.size);
    this.time = this.first = 0.5 / this.world.hz;
  }

  resize(size) {
    this.size = size;
    this.still = false;
    this.world?.resize(size);
  }

  restart() {
    this.still = false;
    this.last = null;
    this.time = this.first;
    this.world?.restart();
  }

  look(seen) {
    this.seen = seen;
    this.last = null;
  }

  async frame(now) {
    const { world } = this, passed = this.last === null ? 0 : (now - this.last) / 1000, start = wall();
    this.last = now;
    if (!this.still) {
      this.time += Math.min(longest, passed);
      const went = await world.advance(this.time, this.shown ? patience : undefined);
      if (this.closed) return;
      if (!went.reached) this.time = Math.min(this.time, went.time + this.first);
      this.rests = went.next === null && !went.running;
    }
    if (world.hang(this.onto) && this.rests) this.still = true;
    if (this.frames.push([passed * 1000, wall() - start]) > 1200) this.frames.shift();
    if (this.shown || !world.hung) return;
    this.shown = true;
    postMessage([this.id, "live"]);
  }

  async tend(now) {
    if (this.busy || !this.world || !this.seen) return;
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
    this.world?.close();
    this.onto.context.unconfigure();
    scenes.delete(this.id);
  }
}

function loop(now) {
  looping = scenes.size > 0;
  if (looping) requestAnimationFrame(loop);
  for (const scene of scenes.values()) scene.tend(now);
}

const orders = {
  open(id, url, canvas, size) {
    const scene = new Scene(id, canvas, size);
    scenes.set(id, scene);
    scene.open(url).catch(error => scene.fail(error));
    if (!looping) requestAnimationFrame(loop);
    looping = true;
  },
  state(id) {
    const { frames, time, still, world } = scenes.get(id) ?? {};
    postMessage([id, "state", { frames, time, still, faults: world?.faults }]);
  },
};
onmessage = ({ data: [name, id, ...given] }) => orders[name] ? orders[name](id, ...given) : scenes.get(id)?.[name](...given);
