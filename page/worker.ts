import type { Table } from "../libraries/core/index.ts";
import type { Canvas } from "../src/types.ts";
import { warm, webgpu, type Told } from "./gpu.ts";
import { hash, type Entry } from "./shims.ts";
import { worlds, type Decode, type Kit, type Scene as Shown, type World } from "./world.ts";

interface Plan extends Shown { readonly engine: string; readonly nodes: string; readonly assets: Table<string>; readonly folders: Table<readonly Entry[]>; readonly recorded: Table<string>; readonly shaders: Told }
interface Pack { readonly nodes: Kit["nodes"]; readonly helpers: Kit["helpers"]; readonly woven: Table<Function | undefined> }
export type News = Table<readonly unknown[]>;
export type Order = readonly ["open", id: number, url: string, canvas: OffscreenCanvas, given: News] | readonly ["touch", id: number, news: News] | readonly ["look", id: number, near: number] | readonly ["state" | "restart" | "close", id: number];
export interface State { readonly frames?: readonly (readonly [passed: number, took: number])[]; readonly time?: number; readonly still?: boolean; readonly lit?: boolean; readonly faults?: Table<string>; readonly memory?: number }
export type Said = readonly [id: number, name: "watches", controls: readonly string[]] | readonly [id: number, name: "value", value: { readonly name: string; readonly value: unknown }] | readonly [id: number, name: "trouble" | "fault", said: string]
  | readonly [id: number, name: "live"] | readonly [id: number, name: "state", state: State];

const files = new Map<string, ArrayBuffer>(), loads = new Map<string, Promise<unknown>>(), scenes = new Map<number, Scene>(), longest = 1 / 15, patience = 12, away = 3000, often = 1000, [FAR, NEAR, SEEN] = [0, 1, 2];
const wall = performance.now.bind(performance), say = (said: Said) => postMessage(said), open = worlds(path => files.get(path) ?? null, decode, webgpu), own = location.pathname.split("/").at(-1);
const spread = async (bytes: ArrayBuffer) => new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).arrayBuffer());
let looping = false;

async function decode(...[bytes, most]: Parameters<Decode>) {
  const picture = await createImageBitmap(new Blob([bytes])).catch(() => { throw { code: "ERR_IMAGE_UNKNOWN_FORMAT" }; }), { width, height } = picture;
  if (width * height > most) throw { code: "ERR_IMAGE_TOO_MANY_PIXELS" };
  const pen = new OffscreenCanvas(width, height).getContext("2d", { willReadFrequently: true }) as OffscreenCanvasRenderingContext2D;
  pen.drawImage(picture, 0, 0);
  picture.close();
  return { width, height, data: new Uint8Array(pen.getImageData(0, 0, width, height).data.buffer) };
}

function load(url: string, kind: "json" | "arrayBuffer") {
  let known = loads.get(url);
  if (!known) loads.set(url, known = fetch(url).then((answer): Promise<unknown> => {
    if (!answer.ok) throw new Error(`${url} could not be loaded: ${answer.status}`);
    return answer[kind]();
  }));
  return known;
}

class Scene {
  readonly id: number;
  readonly onto: Canvas & { readonly context: GPUCanvasContext };
  readonly frames: (readonly [passed: number, took: number])[] = [];
  readonly given = new Map<string, readonly unknown[]>();
  readonly out = new Map<string, string>();
  readonly troubles = new Map<string, string>();
  near = FAR;
  busy = false;
  still = false;
  lit = false;
  shown = false;
  closed = false;
  touched = false;
  rests = false;
  ahead = false;
  last: number | null = null;
  checked = 0;
  first = 0;
  time = 0;
  world?: World;
  leaving?: ReturnType<typeof setTimeout>;

  constructor(id: number, canvas: OffscreenCanvas) {
    this.id = id;
    this.onto = { context: canvas.getContext("webgpu") as GPUCanvasContext, format: navigator.gpu.getPreferredCanvasFormat() };
  }

  async open(url: string) {
    const { engine, nodes: kinds, assets, folders, recorded, shaders, ...plan } = structuredClone(await load(url, "json") as Plan), inside = new Map<string, ArrayBuffer | readonly Entry[]>(Object.entries(folders)), takes: Record<string, Uint8Array> = {};
    const at = (file: string) => new URL(file, url).href, get = (file: string) => load(at(file), "arrayBuffer") as Promise<ArrayBuffer>;
    if (engine !== own) throw "This scene and gemma.js come from different versions of Gemma, so this scene is a still picture.";
    warm(shaders);
    const [{ nodes, helpers, woven }] = await Promise.all([
      import(at(kinds)) as Promise<Pack>,
      ...Object.entries(assets).map(async ([path, file]) => (path.startsWith("/made/") ? files : inside).set(path, await get(file))),
      ...Object.entries(recorded).map(async ([id, file]) => { takes[id] = await spread(await get(file)); }),
    ]);
    if (this.closed) return;
    const parts: Kit = { nodes, helpers, weave: <F extends Function>(_: readonly string[], text: string) => woven[String(hash(text))] as F | undefined }, world = open(plan, { parts, asset: path => inside.get(path) ?? null, recorded: takes, heard: controls => say([this.id, "watches", controls]), drives: (name, value) => this.drives(name, value) });
    for (const [control, value] of this.given) world.touch(control, value);
    await world.listen();
    if (this.closed) return world.close();
    this.world = world;
    this.time = this.first = 0.5 / world.hz;
    wake();
  }

  touch(news: News) {
    for (const [control, value] of Object.entries(news)) {
      this.given.set(control, value);
      this.world?.touch(control, value);
    }
    this.stir();
  }

  drives(name: string, value: unknown) {
    const now = JSON.stringify(value);
    if (this.out.get(name) === now) return;
    this.out.set(name, now);
    say([this.id, "value", { name, value }]);
  }

  check(now: number) {
    this.checked = now;
    for (const [node, said] of Object.entries(this.world?.faults ?? {})) {
      const [first] = said.split("\n    at ");
      if (this.troubles.get(node) === first) continue;
      this.troubles.set(node, first);
      say([this.id, "trouble", `${node}: ${first}`]);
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

  look(near: number) {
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
    this.world?.rest();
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

  went({ hz }: World, passed: number) {
    const ticks = passed * hz, whole = Math.round(ticks);
    if (!whole || Math.abs(ticks - whole) > 0.1) return this.time + Math.min(longest, passed);
    return (Math.floor(this.time * hz) + Math.min(whole, longest * hz)) / hz + this.first;
  }

  async frame(world: World, now: number) {
    const start = wall(), behind = world.hanging, passed = this.last === null ? 0 : (now - this.last) / 1000;
    if (!this.still && !(behind && this.ahead)) {
      this.last = this.near === SEEN ? now : null;
      this.touched = false;
      this.ahead = behind;
      this.time = this.went(world, passed);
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
    say([this.id, "live"]);
  }

  get active() { return !this.busy && !!this.world && !this.still && (this.near === SEEN || this.near === NEAR && !this.lit); }

  async tend(now: number) {
    if (!this.active || !this.world) return;
    this.busy = true;
    try {
      await this.frame(this.world, now);
    } catch (error) {
      this.fail(error);
    } finally { this.busy = false; }
  }

  fail(error: unknown) {
    const { stack, message } = Object(error) as Partial<Error>;
    say([this.id, "fault", String(stack ?? message ?? error)]);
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

function loop(now: number) {
  looping = [...scenes.values()].some(scene => scene.busy || scene.active);
  if (looping) requestAnimationFrame(loop);
  for (const scene of scenes.values()) scene.tend(now);
}
function wake() {
  if (!looping) requestAnimationFrame(loop);
  looping = true;
}

function begin(id: number, url: string, canvas: OffscreenCanvas, given: News) {
  const scene = new Scene(id, canvas);
  scenes.set(id, scene);
  scene.touch(given);
  scene.open(url).catch(error => scene.fail(error));
}
function state(id: number): State {
  const { frames, time, still, lit, world } = scenes.get(id) ?? {};
  return { frames, time, still, lit, faults: world?.faults, memory: world?.held };
}
addEventListener("lost", () => {
  for (const scene of scenes.values()) scene.dark();
  wake();
});
onmessage = ({ data: order }: MessageEvent<Order>) => {
  const [name, id, given] = order, scene = scenes.get(id);
  if (name === "open") begin(id, given, order[3], order[4]);
  else if (name === "touch") scene?.touch(given);
  else if (name === "look") scene?.look(given);
  else if (name === "state") say([id, "state", state(id)]);
  else scene?.[name]();
  wake();
};
