import { standard } from "../libraries/core/blocks.ts";
import type { Table } from "../libraries/core/index.ts";
import type { Playback } from "./playback.ts";
import type { Library, library } from "./reader.ts";
import type { Stream } from "../src/audio.ts";
import type { Canvas } from "../src/types.ts";
import { none, warm, webgpu, type Told } from "./gpu.ts";
import { hash, type Asset, type Entry } from "./shims.ts";
import type { webgl, Words } from "./webgl.ts";
import { worlds, type Decode, type Kit, type Scene as Shown, type World } from "./world.ts";

interface Spare { readonly engine: string; readonly words: string | null }
export interface Plan extends Shown { readonly audio?: Playback; readonly sounds?: Library; readonly engine: string; readonly nodes: string; readonly assets: Table<string>; readonly folders: Table<readonly Entry[]>; readonly recorded: Table<string>; readonly shaders: Told; readonly gl: Spare }
interface Pack { readonly nodes: Kit["nodes"]; readonly helpers: Kit["helpers"]; readonly woven: Table<Function | undefined> }
export type News = Table<readonly unknown[]>;
export type Order = readonly ["listen", id: number, port: MessagePort | null] | readonly ["open", id: number, url: string, plan: Plan, canvas: OffscreenCanvas, given: News] | readonly ["touch", id: number, news: News] | readonly ["look", id: number, near: number] | readonly ["state" | "restart" | "close", id: number];
export interface State { readonly frames?: readonly (readonly [passed: number, took: number])[]; readonly time?: number; readonly still?: boolean; readonly lit?: boolean; readonly faults?: Table<string>; readonly limits?: readonly string[]; readonly memory?: number; readonly failed?: string }
export type Said = readonly [id: number, name: "watches", controls: readonly string[]] | readonly [id: number, name: "value", value: { readonly name: string; readonly value: unknown }] | readonly [id: number, name: "trouble" | "fault", said: string]
  | readonly [id: number, name: "ready" | "live" | "dark" | "audible"] | readonly [id: number, name: "state", state: State];

const files = new Map<string, ArrayBuffer>(), loads = new Map<string, Promise<unknown>>(), scenes = new Map<number, Scene>(), away = 3000, often = 1000, soon = 10_000, fewest = 4, [FAR, NEAR, SEEN] = [0, 1, 2];
const wall = performance.now.bind(performance), say = (said: Said) => postMessage(said), shared: Asset = path => files.get(path) ?? null, open = worlds(shared, decode, webgpu, "page");
const spread = async (bytes: ArrayBuffer) => new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).arrayBuffer());
let looping = false, seats = 16;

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
  if (!known) {
    loads.set(url, known = fetch(url).then((answer): Promise<unknown> => {
      if (!answer.ok) throw new Error(`${url} could not be loaded: ${answer.status}`);
      return answer[kind]();
    }));
    known.catch(() => loads.delete(url));
  }
  return known;
}

class Scene {
  readonly id: number;
  readonly canvas: OffscreenCanvas;
  readonly frames: (readonly [passed: number, took: number])[] = [];
  readonly given = new Map<string, readonly unknown[]>();
  readonly out = new Map<string, string>();
  readonly troubles = new Map<string, string>();
  readonly limits = new Map<string, string>();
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
  began = false;
  carried = 0;
  time = 0;
  next = 0;
  world?: World;
  library?: ReturnType<typeof library>;
  speaker?: MessagePort;
  queued = 0;
  announced = false;
  alarm?: ReturnType<typeof setTimeout>;
  onto?: Canvas & { readonly context: GPUCanvasContext };
  card?: ReturnType<typeof webgl> | null;
  leaving?: ReturnType<typeof setTimeout>;
  plain = false;
  seated = false;
  fell = -Infinity;
  begins?: () => void;
  ready?: Promise<unknown>;

  constructor(id: number, canvas: OffscreenCanvas) {
    this.id = id;
    this.canvas = canvas;
  }

  async means(shaders: Told, gl: Spare, at: (file: string) => string) {
    const warmed = await warm(shaders);
    if (warmed) {
      this.ready = warmed.ready;
      this.onto = { context: this.canvas.getContext("webgpu") as GPUCanvasContext, format: navigator.gpu.getPreferredCanvasFormat() };
      return open;
    }
    if (!gl.words) throw "This scene needs WebGPU and this browser has none, so it is a still picture.";
    const [{ webgl }, words] = await Promise.all([import(at(gl.engine)) as Promise<typeof import("./webgl.ts")>, load(at(gl.words), "json") as Promise<Words>]);
    this.plain = true;
    await new Promise<void>(done => {
      this.begins = done;
      seat();
    });
    if (this.closed) return open;
    this.card = webgl(this.canvas, words, {
      lost: wanted => {
        this.dark();
        if (!wanted) return;
        const now = wall();
        setTimeout(crowded, now - this.fell < 10000 ? away : 50);
        this.fell = now;
      },
      fails: error => setTimeout(() => this.fail(error)),
      less: (kind, said) => this.less(kind, said),
    });
    if (!this.card) throw none;
    if (!this.seated) this.card.leave();
    this.onto = this.card.onto;
    return worlds(shared, decode, this.card.webgpu, "page");
  }

  async open(url: string, manifest: Plan) {
    const { nodes: kinds, assets, folders, recorded, shaders, gl, sounds, ...plan } = manifest, inside = new Map<string, ArrayBuffer | readonly Entry[]>(Object.entries(folders)), takes: Record<string, Uint8Array> = {};
    const at = (file: string) => new URL(file, url).href, get = (file: string) => load(at(encodeURIComponent(file)), "arrayBuffer") as Promise<ArrayBuffer>;
    const [make, { nodes, helpers, woven }] = await Promise.all([
      this.means(shaders, gl, at),
      import(at(kinds)) as Promise<Pack>,
      ...Object.entries(assets).map(async ([path, file]) => (path.startsWith("/made/") ? files : inside).set(path, await get(file))),
      ...Object.entries(recorded).map(async ([id, file]) => { takes[id] = await spread(await get(file)); }),
    ]);
    if (this.closed) return;
    if (sounds) {
      const { library } = await import(at(sounds.reader)) as typeof import("./reader.ts");
      if (this.closed) return;
      this.library = library(sounds, url);
    }
    const parts: Kit = { nodes, helpers, weave: <F extends Function>(_: readonly string[], text: string) => woven[String(hash(text))] as F | undefined }, world = make(plan, { parts, play: (streams, blocks) => this.play(streams, blocks), sound: this.library?.sound, asset: path => inside.get(path) ?? null, recorded: takes, heard: controls => say([this.id, "watches", controls]), publish: (name, value) => this.publish(name, value), less: (kind, said) => this.less(kind, said) });
    await world.awake();
    if (this.closed) return world.close();
    await Promise.race([this.ready, new Promise(done => setTimeout(done, soon))]);
    if (this.closed) return world.close();
    for (const [control, value] of this.given) world.touch(control, value);
    this.world = world;
    this.wait();
    wake();
  }

  listen(port: MessagePort | null) {
    this.speaker?.close();
    this.speaker = port ?? undefined;
    this.queued = 0;
    if (port) port.onmessage = ({ data }: MessageEvent<number>) => { if (this.speaker === port) this.queued -= data; };
    this.schedule();
  }

  play(streams: readonly Stream[], blocks: readonly Float32Array[]) {
    if (!this.announced) {
      this.announced = true;
      say([this.id, "audible"]);
    }
    if (!this.speaker) return;
    if (this.queued > standard * 8) return this.less("sound", "More sound arrived than the browser could play.");
    this.limits.delete("sound");
    for (const block of blocks) this.queued += block.length;
    this.speaker.postMessage({ streams, blocks }, blocks.map(block => block.buffer));
  }

  schedule() {
    clearTimeout(this.alarm);
    if (!this.speaker || this.near !== SEEN || !this.active || !this.shown || this.last === null || this.closed) return;
    const due = this.last + (this.next - this.time - this.carried) * 1000;
    this.alarm = setTimeout(() => this.tend(wall(), true), Math.max(0, Math.ceil(due - wall())));
  }

  touch(news: News) {
    for (const [control, value] of Object.entries(news)) {
      this.given.set(control, value);
      this.world?.touch(control, value);
    }
    this.stir();
  }

  publish(name: string, value: unknown) {
    const now = JSON.stringify(value);
    if (this.out.get(name) === now) return;
    this.out.set(name, now);
    say([this.id, "value", { name, value }]);
  }

  less(kind: string, said: string) {
    this.limits.set(kind, said);
    if (this.troubles.get(" " + kind) === said) return;
    this.troubles.set(" " + kind, said);
    say([this.id, "trouble", said]);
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
    this.began = false;
    this.time = this.carried = 0;
    this.world?.restart();
    this.library?.restart();
  }

  look(near: number) {
    if (this.near === near) return;
    if (this.last !== null) this.carried += (wall() - this.last) / 1000;
    this.near = near;
    this.last = this.began && near === SEEN ? wall() : null;
    this.wait();
    seat();
  }

  sit() {
    this.seated = true;
    this.limits.delete("seats");
    if (this.began && this.near === SEEN) this.last = wall();
    this.begins?.();
    this.card?.enter();
  }

  stand() {
    this.seated = false;
    this.dark();
    this.card?.leave();
  }

  wait() {
    clearTimeout(this.leaving);
    if (this.near === FAR || this.still) this.leaving = setTimeout(() => this.rest(), away);
  }

  rest() {
    if (this.busy) return this.wait();
    if (!this.world) return;
    this.world.rest();
    const { onto } = this;
    if (this.near !== FAR || !onto) return;
    this.dark();
    onto.context.unconfigure();
    this.canvas.width = this.canvas.height = 1;
    onto.device = undefined;
    this.leave();
  }

  leave() {
    this.leaving = setTimeout(() => this.world?.held ? this.leave() : this.stand(), away);
  }

  dark() {
    this.world?.dim();
    this.lit = this.still = false;
    if (this.shown) say([this.id, "dark"]);
    this.shown = false;
  }

  async frame(world: World, onto: Canvas, now: number, extra: boolean) {
    const start = wall(), behind = world.hanging, passed = this.carried + (this.last === null ? 0 : (start - this.last) / 1000);
    if (!this.still && (this.speaker || !behind || !this.ahead) && (!this.began || this.time + passed >= this.next || this.touched)) {
      this.last = this.near === SEEN ? start : null;
      this.carried = 0;
      this.touched = false;
      this.ahead = behind;
      const went = await world.advance(this.time + passed, !this.shown);
      if (this.closed || !went) return;
      this.time = went.separate && this.began ? this.time + passed : went.time;
      this.next = went.next ?? this.time + 1 / world.hz;
      if (!this.began && went.reached) {
        this.began = true;
        this.last = this.near === SEEN ? wall() : null;
        this.carried = 0;
      }
      this.rests = went.reached && went.next === null && !went.running;
    }
    if (extra) return;
    if (world.hang(onto) && this.rests && !this.touched) {
      this.still = true;
      this.wait();
    }
    if (this.still || now - this.checked > often) this.check(now);
    if (this.frames.push([passed * 1000, wall() - start]) > 1200) this.frames.shift();
    this.lit = world.lit;
    if (this.shown || !this.lit) return;
    this.shown = true;
    say([this.id, "live"]);
  }

  get active() { return !this.busy && (this.seated || !this.plain) && !!this.world && !this.still && (this.near === SEEN || this.near === NEAR && !this.lit); }

  async tend(now: number, extra = false) {
    if (!this.active || !this.world || !this.onto) return;
    this.busy = true;
    try {
      await this.frame(this.world, this.onto, now, extra);
    } catch (error) {
      this.fail(error);
    } finally { this.busy = false; this.schedule(); }
  }

  fail(error: unknown) {
    const { stack, message } = Object(error) as Partial<Error>;
    say([this.id, "fault", String(stack ?? message ?? error)]);
    this.close();
  }

  close() {
    this.closed = true;
    this.listen(null);
    clearTimeout(this.leaving);
    void Promise.resolve(this.world?.close()).catch(error => console.error(error)).finally(() => {
      this.library?.close();
      this.onto?.context.unconfigure();
      this.begins?.();
      this.card?.close();
    });
    scenes.delete(this.id);
    seat();
  }
}

function seat() {
  const all = [...scenes.values()].filter(({ plain }) => plain).sort((a, b) => b.near - a.near || Number(b.seated) - Number(a.seated) || a.id - b.id), late = all.splice(seats);
  for (const scene of late) {
    if (scene.seated) scene.stand();
    if (scene.near === SEEN) scene.less("seats", `Without WebGPU, this browser draws only ${seats} scenes at once`);
  }
  for (const scene of all) if (!scene.seated && scene.near !== FAR) scene.sit();
  wake();
}
function crowded() {
  const seated = [...scenes.values()].filter(({ seated }) => seated), here = seated.filter(({ card }) => card?.here).length;
  if (here >= fewest && here < seated.length) seats = here;
  seat();
  for (const { seated, card } of scenes.values()) if (seated) card?.enter();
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

function begin(id: number, url: string, plan: Plan, canvas: OffscreenCanvas, given: News) {
  const scene = new Scene(id, canvas);
  scenes.set(id, scene);
  scene.touch(given);
  scene.open(url, plan).catch(error => scene.fail(error));
}
function state(id: number): State {
  const { frames, time, still, lit, world, limits } = scenes.get(id) ?? {};
  return { frames, time, still, lit, faults: world?.faults, limits: [...limits?.values() ?? []], memory: world?.held };
}
addEventListener("lost", () => {
  for (const scene of scenes.values()) scene.dark();
  wake();
});
onmessage = ({ data: order }: MessageEvent<Order>) => {
  const [name, id, given] = order, scene = scenes.get(id);
  if (name === "open") begin(id, given, order[3], order[4], order[5]);
  else if (name === "listen") scene?.listen(given);
  else if (name === "touch") scene?.touch(given);
  else if (name === "look") scene?.look(given);
  else if (name === "state") say([id, "state", state(id)]);
  else scene?.[name]();
  wake();
};
say([0, "ready"]);
