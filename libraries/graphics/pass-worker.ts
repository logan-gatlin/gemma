import type { Door, Size, Table } from "@gemma/core";
import { writeSync } from "node:fs";
import { corner } from "./corner.ts";
import { foresee } from "./foresee.ts";
import { drawMeshes, nearestLevels, ownTextures, type Meshing } from "./mesh-worker.ts";
import { planOf, type Plan } from "./plan.ts";
import { put, release, type Place } from "./shared.ts";
import { BUFFERS, BUILDS, DONE, HELD, KIND, LONGEST, LOST, OWN, ROOM, SHARED, SIDE, WAITS } from "./signals.ts";
import { spare } from "./spare.ts";

type Thing = GPUTexture | GPUBuffer;
type Works = GPURenderPipeline | GPUComputePipeline | GPUShaderModule;
type Flags = Pick<typeof globalThis, "GPUBufferUsage" | "GPUTextureUsage" | "GPUShaderStage" | "GPUMapMode">;
export type Stored = keyof typeof storage;
export interface Item<T extends Thing = Thing> { readonly key: string; readonly bytes: number; readonly thing: T; fresh: boolean; round: number }
export interface Slot { readonly cells: Int32Array; readonly note: Uint8Array; readonly data: Uint8Array; readonly place?: Place & { readonly last?: { readonly at: number; readonly value: number } } }
export interface Fault { readonly message: string; readonly program?: number; readonly id?: number; readonly whole?: string }
interface Sheet { item: Item<GPUTexture>; small?: Item<GPUTexture>; before?: Item<GPUTexture>; readonly binding?: undefined; readonly fault?: undefined }
interface List { readonly item: Item<GPUBuffer>; readonly before?: undefined; readonly binding: GPUBufferBinding; readonly fault?: undefined }
interface Broken { readonly item?: undefined; readonly before?: undefined; readonly binding?: undefined; readonly fault: Fault }

export interface Goal { readonly id: number; readonly name: string; readonly format: Stored }
export interface Row { readonly id: number; readonly name: string; readonly length: number }
type Limit = readonly [flag: Int32Array, changed?: Int32Array];
export interface Passing { readonly limit?: Limit; readonly code: string; readonly numbers: Float32Array; readonly corners: number; readonly buffers: readonly Float32Array[] }
export interface Working { readonly code: string; readonly entry: string; readonly buffers: readonly Float32Array[]; readonly mipmaps: boolean; readonly smooth: boolean }
export interface Counting { readonly code: string; readonly entry: string; readonly groups: number; readonly numbers: Float32Array; readonly tables: readonly number[]; readonly smooth: boolean | "across"; readonly split?: { readonly loads: number; readonly most: number } }
export interface Placing { readonly program: number; readonly inputs: readonly (number | null)[]; readonly needs: readonly number[]; readonly past: number | null; readonly once?: boolean; drop?: readonly number[] }
export type Painting = Size & { readonly targets: readonly Goal[] };
export type Filling = Counting & { readonly targets: readonly Row[] };
export type Job = Placing & (Painting & (Passing | Working | Meshing) | Filling);
interface Recipe extends Plan { readonly limit?: Limit; readonly code: string; readonly inputs: readonly unknown[] }

export type Shape = Size & { readonly format: Stored; readonly layers?: number; readonly length?: undefined } | { readonly length: number; readonly width?: undefined; readonly height?: undefined; readonly format?: undefined; readonly layers?: undefined };
export type Upload = { readonly id: number } & Shape & ({ readonly slot: Slot; readonly data?: undefined } | { readonly slot?: undefined; readonly data: Uint8Array | Float32Array | Uint32Array });
export interface Canvas {
  readonly context: { readonly canvas: { width: number; height: number }; configure(settings: GPUCanvasConfiguration): void; getCurrentTexture(): GPUTexture };
  readonly format: GPUTextureFormat;
  device?: GPUDevice;
}
export interface Spill { readonly id: number; readonly slot: Slot }
export type Ask = Spill & Shape & { readonly onto?: Canvas; readonly once?: boolean; readonly purpose?: "measure" | "draw" };
export interface Order {
  readonly drop: readonly number[]; readonly spills: readonly Spill[]; readonly uploads: readonly Upload[]; readonly jobs: readonly Job[]; readonly reads: readonly Ask[];
  readonly mipmaps: ReadonlySet<number>; readonly last: readonly number[]; readonly ended: readonly number[]; readonly patient: boolean;
}
interface Greeting { readonly signals: Int32Array; readonly note: Uint8Array; readonly card: number }
interface Trial { readonly compile: string; readonly slot: Slot }
type Message = Greeting | Order | Trial | { readonly renew: true };
export type Card = Door<Message, never> & { unref(): void };
type Desk = Door<never, Message | { readonly port: Desk }>;
declare const self: Desk;

export interface Client extends Greeting { readonly pictures: Map<number, Kept>; readonly spills: Map<number, Promise<unknown>>; readonly kept: Map<number, Set<string>>; closed: boolean }
interface Page { readonly item: Item<GPUBuffer>; readonly data: Uint8Array; length: number }
type Finish = (limits?: Promise<void>) => unknown;
export interface Batch {
  readonly careful: boolean; readonly mipmaps: ReadonlySet<number>; encoder: GPUCommandEncoder; readonly commands: GPUCommandBuffer[]; pages: Page[]; spent: (Item | undefined)[];
  readonly shared: Map<string, Thing>; readonly after: Finish[];
  limits?: { flag: GPUBuffer; copy: Item<GPUBuffer>; cells: Limit[] };
}
type Kept = Sheet | List | Broken;
type Known<T extends Works> = { readonly made: T; readonly fault?: undefined } | { readonly made?: undefined; readonly fault: string };
export type Tools = ReturnType<typeof toolsOf>;
interface Conversion { readonly level?: number; readonly height?: number; readonly top?: number; readonly vector?: boolean; readonly peak?: GPUTexture }
const MB = 1 << 20, pause = 2000, rounds = 240, page = 65536, most = 1024, portion = 128 * MB, large = 16 * MB;
const few = 512 * MB, lent = 1024 * MB, margin = 256 * MB, patience = 300_000, nap = 200, short = 8, unknown = { free: Infinity, total: Infinity };
const depths: Table<number> = { "rgba8unorm-srgb": 4, rgba8unorm: 4, "bgra8unorm-srgb": 4, r8unorm: 1, r16float: 2, r32float: 4, rg32float: 8, rgba16float: 8, depth32float: 4 };
const swizzles: Table<string> = { r: "rrr1", rg: "rg01" }, reaches = ["maxTextureDimension2D", "maxBufferSize", "maxStorageBufferBindingSize", "maxSampledTexturesPerShaderStage", "maxStorageBuffersPerShaderStage"] as const;
const features = ["float32-filterable", "texture-component-swizzle"] as const;
const programs = new Map<string, Promise<Known<Works>>>(), users = new Map<string, number>(), loose = new Set<string>(), always = new Set<string>(), clients = new Set<Client>(), free: Item[] = [];
let gpu: GPU | undefined, device: GPUDevice | undefined, flags!: Flags, refusal = "", smoothly!: GPUSampler, across!: GPUSampler, blank!: GPUTexture, driver: (() => { readonly free: number; readonly total: number }) | undefined, model = "", kind = 0, card = 0, side = 0, longest = 0, fits = 0, slots = 0;
let keys = always, allocated = 0, passing = 0, until = 0, waits = 0, builds = 0, over = false, round = 0, resting: Timer | undefined, taken: Item[] = [], turn: Promise<unknown> = Promise.resolve();

function live() {
  if (!device) throw Error("The graphics card was reset.");
  return device;
}

const opening = `${corner}@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> room: vec4f;
@group(0) @binding(2) var filtering: sampler;
@group(0) @binding(3) var peak: texture_2d<f32>;
fn strength(value: vec2f) -> f32 {
  return select(abs(value.x), length(value), room.w != 0.0);
}
fn ink(value: vec2f, top: f32) -> vec3f {
  let size = strength(value);
  if (!(size > 0.0)) { return vec3f(); }
  let share = min(1.0, size / top);
  if (room.w == 0.0) {
    return share * select(vec3f(1.0), vec3f(0.05, 0.25, 1.0), value.x < 0.0);
  }
  if (bitcast<u32>(size) >= 0x7f800000u) { return vec3f(); }
  let v = value / size;
  let tint = vec3f(0.5) + vec3f(0.5, -0.25, -0.25) * v.x + vec3f(0.0, 0.433, -0.433) * v.y;
  return share * tint * tint;
}
@fragment fn gemmaPixel(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let p = vec2u(at.xy) + vec2u(0, u32(room.z));
  let size = textureDimensions(source);
  let small = vec2u(room.xy);
  `;
const apart = (format: string) => `fn apart(c: vec4f) -> vec4f {
  ${format.startsWith("bgra") ? "if (c.a < 0.5 / 255.0) { return vec4f(); }" : ""}
  ${format === "rgba16float" ? "return c;" : "return vec4f(c.rgb / max(c.a, 1e-5), c.a);"}
}
const bright = vec3f(0.2126, 0.7152, 0.0722);
fn shown(l: vec3f) -> vec3f { return select(1.055 * pow(l, vec3f(1.0 / 2.4)) - 0.055, 12.92 * l, l <= vec3f(0.0031308)); }
fn paint(p: vec2u) -> vec3f {
  let c = textureLoad(source, min(p, textureDimensions(source) - 1u), 0);
  return shown(saturate(c.rgb));
}
`;
const tools = {
  join: "let c = textureLoad(source, p, 0); return vec4f(c.rgb * c.a, c.a); }",
  part: "return apart(textureLoad(source, p, 0)); }",
  lay: "return vec4f(textureLoad(source, p, 0).rgb, 1.0); }",
  halve: `let q = 2u * p; let r = min(q + 1u, size - 1u);
  return 0.25 * (textureLoad(source, q, 0) + textureLoad(source, vec2u(q.x, r.y), 0)
    + textureLoad(source, vec2u(r.x, q.y), 0) + textureLoad(source, r, 0)); }`,
  sample: "return textureLoad(source, (2u * p + 1u) * size / (2u * small), 0); }",
  scatter: `let jitter = (p.x * vec2u(149, 97) + p.y * vec2u(53, 181)) & vec2u(255);
  return apart(textureLoad(source, (256u * p + jitter) * size / (256u * small), 0)); }`,
  peak: `var most = 1.0;
  let start = 8u * p;
  let end = min(size, start + 8u);
  for (var y = start.y; y < end.y; y++) {
    for (var x = start.x; x < end.x; x++) {
      let n = strength(textureLoad(source, vec2u(x, y), 0).xy);
      if (bitcast<u32>(n) < 0x7f800000u) { most = max(most, n); }
    }
  }
  if (all(small == vec2u(1))) {
    var unit = 1.0;
    while (unit * 10.0 <= most) { unit *= 10.0; }
    if (most <= unit) { return vec4f(unit); }
    if (most <= 2.0 * unit) { return vec4f(2.0 * unit); }
    if (most <= 5.0 * unit) { return vec4f(5.0 * unit); }
    return vec4f(10.0 * unit);
  }
  return vec4f(most); }`,
  colors: `let top = textureLoad(peak, vec2u(), 0).x;
  let start = p * size / small;
  let end = ((p + 1u) * size + small - 1u) / small;
  var c = vec3f();
  for (var y = start.y; y < end.y; y++) {
    let h = min((y + 1u) * small.y, (p.y + 1u) * size.y) - max(y * small.y, p.y * size.y);
    for (var x = start.x; x < end.x; x++) {
      let w = min((x + 1u) * small.x, (p.x + 1u) * size.x) - max(x * small.x, p.x * size.x);
      c += ink(textureLoad(source, vec2u(x, y), 0).xy, top) * (f32(w) * f32(h));
    }
  }
  return vec4f(c / (f32(size.x) * f32(size.y)), 1.0); }`,
  shrink: `let start = p * size / small;
  let end = ((p + 1u) * size + small - 1u) / small;
  let low = vec2f(p * size - start * small) / room.xy;
  let high = vec2f(end * small - (p + 1u) * size) / room.xy;
  let unit = 1.0 / vec2f(size);
  var c = vec4f();
  if (all(size % (2u * small) == vec2u(0))) {
    for (var y = start.y + 1u; y < end.y; y += 2u) {
      for (var x = start.x + 1u; x < end.x; x += 2u) {
        c += textureSampleLevel(source, filtering, vec2f(f32(x), f32(y)) * unit, 0.0);
      }
    }
    return apart(c * (4.0 * room.x * room.y / (f32(size.x) * f32(size.y))));
  }
  for (var y = start.y; y < end.y; y += 2u) {
    let b = clamp(f32(end.y - y) - 1.0 - high.y, 0.0, 1.0);
    let h = 1.0 - select(0.0, low.y, y == start.y) - select(0.0, high.y, y + 1u == end.y) + b;
    let v = (f32(y) + 0.5 + b / h) * unit.y;
    for (var x = start.x; x < end.x; x += 2u) {
      let a = clamp(f32(end.x - x) - 1.0 - high.x, 0.0, 1.0);
      let w = 1.0 - select(0.0, low.x, x == start.x) - select(0.0, high.x, x + 1u == end.x) + a;
      let u = (f32(x) + 0.5 + a / w) * unit.x;
      c += textureSampleLevel(source, filtering, vec2f(u, v), 0.0) * (w * h);
    }
  }
  return apart(c * (room.x * room.y / (f32(size.x) * f32(size.y)))); }`,
  hang: `let c = apart(textureLoad(source, p, 0));
  let own = saturate(c.rgb);
  let ends = shown(saturate(vec3f(1.0 - c.a, c.a, dot(own, bright))));
  return mix(1.0 - ends.x, ends.y, ends.z) * vec4f(shown(own), 1); }`,
  film: `let tall = 2u * small.y / 3u;
  if (p.y < tall) { return vec4f((16.0 + 219.0 * dot(paint(p), bright)) / 255.0); }
  let q = vec2u(p.x & ~1u, 2u * (p.y - tall));
  let before = vec2u(max(q.x, 1u) - 1u, q.y);
  let after = q + vec2u(1, 0);
  let down = vec2u(0, 1);
  let c = 0.125 * (paint(before) + paint(before + down) + paint(after) + paint(after + down)) + 0.25 * (paint(q) + paint(q + down));
  let far = (c.bbb - dot(c, bright)) / 1.8556;
  let near = (c.rrr - dot(c, bright)) / 1.5748;
  return vec4f((128.0 + 224.0 * select(far.x, near.x, (p.x & 1u) == 1u)) / 255.0); }`,
};
const toolCode = (format: string, tool: string) => apart(format) + opening + tool;
foresee(live => (live ? ["", "rgba16float", "bgra8unorm"] : [""]).flatMap(format => Object.values(tools).map(tool => toolCode(format, tool))));

const full = { message: "There is too little free memory." };
const storage = { rgba8: "rgba8unorm-srgb", rgba8n: "rgba8unorm", bgra8: "bgra8unorm-srgb", rgbx8: "rgba8unorm-srgb", rgba16f: "rgba16float", r8: "r8unorm", nv12: "r8unorm", r32f: "r32float", rg32f: "rg32float", depth32f: "depth32float" } as const;
type Views = WeakMap<GPUTexture, Map<string, GPUTextureView>>;
const looks: Views = new WeakMap(), faces: Views = new WeakMap(), marks = new WeakMap<object, number>(), layouts = new WeakMap<GPUPipelineBase, GPUBindGroupLayout>(), groups = new Map<string, GPUBindGroup>();
let marked = 0;

function once<K, V>(map: { get(key: K): V | undefined; set(key: K, value: V): unknown }, thing: K, make: () => V) {
  let made = map.get(thing);
  if (made === undefined) map.set(thing, made = make());
  return made;
}

const cached = (map: Views, make: (thing: GPUTexture, view: GPUTextureViewDescriptor) => GPUTextureView) => (thing: GPUTexture, level = 0, layer = 0) => once(once(map, thing, () => new Map()), `${level} ${layer}`, () =>
  make(thing, level < 0 ? {} : { baseMipLevel: level, mipLevelCount: 1, dimension: "2d", baseArrayLayer: layer, arrayLayerCount: 1 }));
const look = cached(looks, (thing, view) => thing.createView({ ...view, swizzle: swizzles[thing.format.replace(/\d.*/, "")] }));
const face = cached(faces, (thing, view) => thing.createView(view));
const mark = (thing: object) => once(marks, thing, () => ++marked);

function group(layout: GPUBindGroupLayout, resources: readonly (GPUBindingResource | null)[]) {
  const key = [mark(layout), ...resources.map(resource => !resource ? "" : "buffer" in resource ? [mark(resource.buffer), resource.offset, resource.size] : mark(resource))].join();
  const made = groups.get(key) ?? live().createBindGroup({ layout, entries: resources.flatMap((resource, binding) => resource ? [{ binding, resource }] : []) });
  const [oldest] = groups.keys();
  if (!groups.delete(key) && groups.size >= most) groups.delete(oldest);
  groups.set(key, made);
  return made;
}
const fit = (program: GPUPipelineBase, resources: readonly (GPUBindingResource | null)[]) => group(once(layouts, program, () => program.getBindGroupLayout(0)), resources);

function tell(cell: number, value: number) {
  for (const { signals } of clients) {
    Atomics.store(signals, cell, value);
    Atomics.notify(signals, cell);
  }
}

function write(to: Uint8Array, text: string) {
  to.fill(0);
  new TextEncoder().encodeInto(text, to);
}

function doze() {
  const soon = globalThis.setImmediate, cell = new Int32Array(new SharedArrayBuffer(4));
  let turns = 0, more = false;
  Object.assign(globalThis, { setImmediate(work: (...args: unknown[]) => void, ...args: unknown[]) {
    more = true;
    return soon(() => {
      if (++turns > 8) Atomics.wait(cell, 0, 0, 0.2);
      more = false;
      work(...args);
      if (!more) turns = 0;
    });
  } });
}
doze();

async function open() {
  try {
    const { create, globals } = await import("webgpu");
    gpu ??= create([]);
    flags = globals as Flags;
    const adapter = await gpu.requestAdapter({ powerPreference: "high-performance" });
    if (!adapter) throw "Gemma found no graphics card";
    const opened = await adapter.requestDevice({ requiredFeatures: [...features] as GPUFeatureName[], requiredLimits: Object.fromEntries(reaches.map(name => [name, adapter.limits[name]])) });
    device = opened;
    kind = adapter.info?.isFallbackAdapter ? 2 : 1;
    side = opened.limits.maxTextureDimension2D;
    longest = Math.min(2 ** 40, opened.limits.maxBufferSize, opened.limits.maxStorageBufferBindingSize) / MB;
    model = adapter.info?.device ?? "";
    fits = ownTextures(opened, model);
    slots = opened.limits.maxStorageBuffersInFragmentStage === 0 ? opened.limits.maxSampledTexturesPerShaderStage : 0;
    opened.lost.then(() => {
      if (device !== opened) return;
      device = undefined;
      programs.clear();
      loose.clear();
      groups.clear();
      free.length = allocated = 0;
      for (const { pictures, signals } of clients) {
        pictures.clear();
        Atomics.add(signals, LOST, 1);
      }
    });
    const linear: GPUSamplerDescriptor = { magFilter: "linear", minFilter: "linear", mipmapFilter: "linear" };
    smoothly = opened.createSampler(linear);
    across = opened.createSampler({ ...linear, addressModeU: "repeat" });
    blank = (await surface(1, 1, storage.rgba8)).thing;
  } catch (error) {
    kind = -1;
    refusal = "This picture needs WebGPU. " + said(error);
    for (const { note } of clients) write(note, refusal);
  }
  greet();
}

function greet() {
  tell(SIDE, side);
  tell(LONGEST, longest);
  tell(OWN, fits);
  tell(SHARED, slots);
  tell(BUFFERS, device?.limits.maxStorageBuffersPerShaderStage ?? 0);
  tell(BUILDS, builds);
  count();
  tell(KIND, kind);
}

function shed(bytes: number) {
  while (free.length && bytes > 0) {
    for (const item of free.splice(0, 1)) {
      item.thing.destroy();
      allocated -= item.bytes;
      bytes -= item.bytes;
    }
  }
}

function room() {
  const ask = driver ??= spare(model) ?? (() => unknown);
  return ask();
}

const share = (total: number) => Math.min(total / 8, lent);
const least = (total: number) => until ? share(total) : share(total) / 4;

function lacking(bytes: number, left = least) {
  if (allocated + bytes <= few) return 0;
  const { free, total } = room();
  return bytes + left(total) - free;
}

const tight = (bytes: number) => lacking(bytes - free.reduce((sum, item) => sum + item.bytes, 0)) > 0;

async function calms(bytes: number) {
  const { total } = room();
  if (performance.now() > until || allocated + bytes + least(total) > total) {
    over = until > 0;
    return false;
  }
  tell(WAITS, waits = 1);
  await new Promise(go => setTimeout(go, nap));
  return true;
}

async function take<T extends Thing>(key: string, bytes: number, create: () => T, { afar = false, once = false } = {}): Promise<Item<T>> {
  const at = free.findLastIndex(item => item.key === key);
  const item = at >= 0 ? free.splice(at, 1)[0] as Item<T> : await fetch(key, bytes, create, afar, once);
  taken.push(item);
  return item;
}

async function fetch<T extends Thing>(key: string, bytes: number, create: () => T, afar: boolean, once: boolean): Promise<Item<T>> {
  shed(allocated + bytes - card);
  try {
    for (;;) {
      const lack = afar ? 0 : lacking(bytes);
      if (lack <= 0) {
        live().pushErrorScope("out-of-memory");
        const thing = create();
        if (!await live().popErrorScope()) {
          allocated += bytes;
          return { key, bytes, thing, fresh: true, round };
        }
        thing.destroy();
      }
      if (free.length) {
        shed(lack > 0 ? lack : Infinity);
        await settled();
      } else if (once || !await calms(bytes)) throw full;
    }
  } finally {
    if (waits) tell(WAITS, waits = 0);
  }
}

function give(...items: (Item | undefined)[]) {
  for (const item of items) if (item) free.push(Object.assign(item, { fresh: false, round }));
}

function surface(width: number, height: number, format: GPUTextureFormat, { mips = 1, layers = 1, sampleCount = 1, computed = false } = {}) {
  if (Math.max(width, height) > side) throw { message: `A picture can have 1 to ${side} pixels a side, not ${width} × ${height}` };
  const { GPUTextureUsage: usage } = flags;
  const use = usage.TEXTURE_BINDING | usage.RENDER_ATTACHMENT |
    usage.COPY_SRC | usage.COPY_DST | (computed ? usage.STORAGE_BINDING : 0);
  const bytes = Math.ceil(depths[format] * width * height * layers * sampleCount * (mips > 1 ? 4 / 3 : 1));
  return take([format, width, height, layers, mips, sampleCount, computed].join(), bytes, () =>
    live().createTexture({ size: [width, height, layers], format, mipLevelCount: mips, sampleCount, usage: use }));
}

function memory(length: number, usage: number, once?: boolean) {
  const size = 2 ** Math.ceil(Math.log2(Math.max(256, length))), afar = (usage & flags.GPUBufferUsage.MAP_READ) > 0;
  return take(usage + " " + size, size, () => live().createBuffer({ size, usage }), { afar, once });
}

async function numbers(batch: Batch, values: ArrayBufferView) {
  const { buffer, byteOffset, byteLength } = values, size = Math.max(page, byteLength);
  let last = batch.pages.at(-1);
  if (!last || last.length + byteLength > page) {
    const item = await memory(size, flags.GPUBufferUsage.UNIFORM | flags.GPUBufferUsage.COPY_DST);
    batch.pages.push(last = { item, data: new Uint8Array(size), length: 0 });
    batch.spent.push(item);
  }
  const { item, data, length: offset } = last;
  data.set(new Uint8Array(buffer, byteOffset, byteLength), offset);
  last.length = Math.ceil((offset + byteLength) / 256) * 256;
  return { buffer: item.thing, offset, size: byteLength };
}

async function filled(data: ArrayBufferView, usage: number) {
  const item = await memory(data.byteLength, usage | flags.GPUBufferUsage.COPY_DST);
  live().queue.writeBuffer(item.thing, 0, data as ArrayBufferView<ArrayBuffer>);
  return { item, binding: { buffer: item.thing, size: Math.max(4, data.byteLength) } };
}

const factsOf = (error: unknown) => (typeof error === "object" && error ? error : {}) as Partial<Fault>;
const said = (error: unknown) => String(factsOf(error).message ?? error);
const told = (message: string): Fault => ({ message: brief(message), whole: message });

function brief(text: string) {
  const reason = /\berror: ([^\n]+)/.exec(text)?.[1] ?? text.split(/\n|(?<=\.) /)[0].replace(/( in)? \[\w+ \(unlabeled\)\]/g, "").replaceAll('""', '"');
  const line = /\n[^\S\n]*([^\n]+)\n *\^/.exec(text)?.[1];
  return line ? reason + "\n" + line : reason;
}

async function judged<T>(work: Promise<T>, scope: Promise<GPUError | null>) {
  const [[result], found] = await Promise.all([Promise.allSettled([work]), scope]);
  if (result.status === "rejected" && result.reason?.name !== "GPUPipelineError") throw result.reason;
  if (found) throw told(found.message);
  if (result.status === "rejected") throw told(result.reason.message);
  return result.value;
}

async function checked<T>(run: () => Promise<T> | T) {
  live().pushErrorScope("validation");
  const work = (async () => run())();
  await Promise.allSettled([work]);
  return judged(work, live().popErrorScope());
}

async function building<T>(work: () => Promise<T>) {
  tell(BUILDS, ++builds);
  try {
    return await work();
  } finally {
    tell(BUILDS, --builds);
  }
}

async function begun<T>(make: () => Promise<T> | T) {
  live().pushErrorScope("validation");
  const work = (async () => make())();
  return judged(work, live().popErrorScope());
}

function known<T extends Works>(key: string, make: () => Promise<T> | T): Promise<Known<T>> {
  const own = live(), program: Promise<Known<T>> = programs.get(key) as Promise<Known<T>> | undefined ?? building(() => begun(make)).then((made): Known<T> => ({ made }), error => {
    if (device === own) return { fault: "WGSL: " + said(error) };
    if (programs.get(key) === program) programs.delete(key);
    throw error;
  });
  programs.set(key, program);
  if (!keys.has(key)) {
    keys.add(key);
    users.set(key, (users.get(key) ?? 0) + 1);
    loose.delete(key);
  }
  trim();
  return program;
}

function trim() {
  for (const key of loose) {
    if (programs.size <= 128) return;
    loose.delete(key);
    programs.delete(key);
  }
}

function leave({ kept }: Client, id: number) {
  for (const key of kept.get(id) ?? []) {
    const left = (users.get(key) ?? 1) - 1;
    if (left) users.set(key, left);
    else {
      users.delete(key);
      if (programs.has(key)) loose.add(key);
    }
  }
  kept.delete(id);
  trim();
}

async function ready<T extends Works>(work: Promise<Known<T>>, program?: number) {
  const { made, fault } = await work;
  if (fault !== undefined) throw { message: fault, program };
  return made;
}

const tool = (name: keyof typeof tools, format: GPUTextureFormat) => known(name + " " + format, () => {
  const { FRAGMENT } = flags.GPUShaderStage, device = live();
  const layout = device.createBindGroupLayout({ entries: [
    { binding: 0, visibility: FRAGMENT, texture: {} }, { binding: 1, visibility: FRAGMENT, buffer: { type: "uniform" } },
    ...name === "shrink" ? [{ binding: 2, visibility: FRAGMENT, sampler: {} }] : [],
    ...name === "colors" ? [{ binding: 3, visibility: FRAGMENT, texture: {} }] : [],
  ] });
  const module = device.createShaderModule({ code: toolCode(format, tools[name]) });
  return device.createRenderPipelineAsync({
    layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }),
    vertex: { module, entryPoint: "gemmaCorner" }, fragment: { module, entryPoint: "gemmaPixel", targets: [{ format }] },
  });
});

function pipeline(job: Recipe & { readonly entry: string }): Promise<Known<GPUComputePipeline>>;
function pipeline(job: Recipe): Promise<Known<GPURenderPipeline>>;
function pipeline(job: Recipe) {
  const { code, entry, groups, buffers = [], tables = [], mipmaps, smooth, inputs, targets } = job;
  const formats = targets.flatMap(({ format }) => format ? [storage[format]] : []);
  return known<GPURenderPipeline | GPUComputePipeline>(planOf(job, inputs.length), () => {
    const device = live(), module = device.createShaderModule({ code });
    const { VERTEX, FRAGMENT, COMPUTE } = flags.GPUShaderStage, pictures = inputs.map(() => ({ texture: {} }));
    type Spec = Omit<GPUBindGroupLayoutEntry, "binding" | "visibility">;
    const uniform: Spec = { buffer: { type: "uniform" } }, list = (): Spec => ({ buffer: { type: "read-only-storage" } }), lists = buffers.map(list);
    const bindings: Spec[] = groups ? [
      uniform, ...(smooth ? [{ sampler: {} }] : []), ...pictures, ...tables.map(list), ...targets.map((): Spec => ({ buffer: { type: "storage" } })),
    ] : entry ? [
      ...lists,
      ...formats.map(format => ({ storageTexture: { format } })),
      ...(mipmaps || smooth ? [{ sampler: {} }] : []), ...pictures,
    ] : [uniform, { sampler: {} }, ...pictures, ...lists];
    const layout = device.createBindGroupLayout({ entries: bindings.map((spec, binding) => ({
      binding, visibility: entry ? COMPUTE : spec.buffer ? VERTEX | FRAGMENT : FRAGMENT, ...spec,
    })) });
    const bindGroupLayouts = [layout];
    if (job.limit) bindGroupLayouts.push(device.createBindGroupLayout({ entries: [{ binding: 0, visibility: FRAGMENT, buffer: { type: "storage" } }] }));
    const whole = device.createPipelineLayout({ bindGroupLayouts });
    if (entry) return device.createComputePipelineAsync({ layout: whole, compute: { module, entryPoint: entry } });
    return device.createRenderPipelineAsync({
      layout: whole,
      vertex: { module, entryPoint: "gemmaCorner" },
      fragment: { module, entryPoint: "gemmaPixel", targets: formats.map(format => ({ format })) },
    });
  });
}

function bind<P extends GPUPipelineBase>(run: Pick<GPUBindingCommandsMixin, "setBindGroup"> & { setPipeline(program: P): void }, program: P, resources: readonly (GPUBindingResource | null)[]) {
  run.setPipeline(program);
  run.setBindGroup(0, fit(program, resources));
}

const painting = (view: GPUTextureView) => ({ colorAttachments: [{ view, loadOp: "clear", storeOp: "store" } as const] });

async function convert(batch: Batch, name: keyof typeof tools, from: GPUTexture, to: GPUTexture, { level = 0, height = to.height, top = 0, vector = false, peak }: Conversion = {}) {
  const made = await ready(tool(name, to.format)), room = await numbers(batch, Float32Array.of(to.width, height, top, Number(vector)));
  const run = batch.encoder.beginRenderPass(painting(face(to, level)));
  bind(run, made, [look(from, Math.max(0, level - 1)), room, ...peak ? [null, look(peak)] : name === "shrink" ? [smoothly] : []]);
  run.draw(3);
  run.end();
}

const bound = ({ thing }: Item<GPUBuffer>, { length }: { readonly length: number }): GPUBufferBinding => ({ buffer: thing, size: 4 * length });

function forget({ pictures }: Client, id: number) {
  const picture = pictures.get(id);
  if (picture) give(picture.item, picture.item && !picture.binding ? picture.small : undefined);
  if (picture?.before) freed(picture);
  pictures.delete(id);
}
function freed(picture: Sheet) {
  give(picture.before);
  picture.before = undefined;
}
const flat = (picture: Kept | undefined) => picture?.item && !picture.binding ? picture : null;

const mipsOf = ({ width, height }: Size) => 1 + Math.floor(Math.log2(Math.max(width, height)));
const mipsFor = ({ mipmaps }: Batch, id: number, size: Size) => mipmaps.has(id) ? mipsOf(size) : 1;
async function shrink(batch: Batch, thing: GPUTexture) {
  for (let level = 1; level < thing.mipLevelCount; level++) await convert(batch, "halve", thing, thing, { level });
}

async function filtered(batch: Batch, picture: Sheet) {
  const { item } = picture, { thing } = item, { width, height, format } = thing, mips = mipsOf(thing);
  if (thing.mipLevelCount < mips) {
    const whole = await surface(width, height, format, { mips });
    batch.encoder.copyTextureToTexture({ texture: thing }, { texture: whole.thing }, [width, height]);
    await shrink(batch, whole.thing);
    Object.assign(picture, { item: whole, before: item });
    batch.after.push(() => freed(picture));
  }
  return look(picture.item.thing, -1);
}

function columnUse() {
  const { VERTEX, INDEX, STORAGE, INDIRECT, COPY_SRC, COPY_DST } = flags.GPUBufferUsage;
  return VERTEX | INDEX | STORAGE | INDIRECT | COPY_SRC | COPY_DST;
}

const lined = (line: number) => Math.ceil(line / 256) * 256;
const portioned = (line: number, height: number) => line * height > portion ? Math.max(1, Math.floor(portion / line)) : height;
function settled() {
  live().queue.submit([]);
  return live().queue.onSubmittedWorkDone();
}

async function upload(batch: Batch, { spills, pictures }: Client, { id, width, height, format, ...load }: Upload) {
  if (load.slot) {
    await spills.get(id);
    if (Atomics.load(load.slot.cells, 0) !== 1) throw Error("This picture could not be read back from the graphics card.");
  }
  const data = load.slot ? load.slot.data : load.data;
  if (width === undefined) {
    pictures.set(id, await filled(data, columnUse()));
    return;
  }
  const direct = load.slot || format !== "rgba8", item = await surface(width, height, storage[format], { mips: mipsFor(batch, id, { width, height }) });
  const raw = direct ? item : await surface(width, height, storage[format]);
  const line = data.byteLength / height, rows = portioned(line, height);
  for (let top = 0; top < height; top += rows) {
    live().queue.writeTexture({ texture: raw.thing, origin: [0, top] }, data, { offset: top * line, bytesPerRow: line }, [width, Math.min(rows, height - top)]);
    if (rows < height) await settled();
  }
  if (!direct) {
    await convert(batch, "join", raw.thing, item.thing);
    batch.spent.push(raw);
    if (raw.bytes >= large) {
      cut(batch);
      back(batch, [raw.thing]);
    }
  }
  await shrink(batch, item.thing);
  pictures.set(id, { item });
}

function back(batch: Batch, things: readonly Thing[]) {
  give(...batch.spent.filter(item => item && things.includes(item.thing)));
  batch.spent = batch.spent.filter(item => item && !things.includes(item.thing));
  for (const [key, thing] of batch.shared) if (things.includes(thing)) batch.shared.delete(key);
}

function cut(batch: Batch) {
  batch.commands.push(batch.encoder.finish());
  submit(batch);
  batch.commands.length = 0;
  batch.encoder = live().createCommandEncoder();
}

async function shared(batch: Batch, { buffer, size = 4 }: GPUBufferBinding, most: number) {
  const { COPY_DST, MAP_READ } = flags.GPUBufferUsage, copy = await memory(size, COPY_DST | MAP_READ), shares = [0];
  batch.spent.push(copy);
  batch.encoder.copyBufferToBuffer(buffer, 0, copy.thing, 0, size);
  cut(batch);
  await copy.thing.mapAsync(flags.GPUMapMode.READ, 0, size);
  let left = most;
  for (const load of new Float32Array(copy.thing.getMappedRange(0, size))) {
    if (load > left && shares[shares.length - 1]) {
      shares.push(0);
      left = most;
    }
    shares[shares.length - 1]++;
    left -= load;
  }
  copy.thing.unmap();
  return shares;
}

const toolsOf = (device: GPUDevice) => ({ device, model, flags, smoothly, blank, full, known, ready, surface, memory, filled, numbers, filtered, flat, look, face, group, fit, cut, back, tight });

async function draw(batch: Batch, client: Client, job: Job): Promise<readonly Kept[]> {
  const { pictures } = client, { GPUBufferUsage: usage } = flags, targets: Item<GPUTexture>[] = [];
  if ("parts" in job) {
    const { width, height, layers, past } = job, old = past ? flat(pictures.get(past))?.item : undefined;
    if (past && old) {
      give(flat(pictures.get(past))?.small);
      pictures.delete(past);
      taken.push(old);
    }
    for (const { id, format } of job.targets) targets.push(old ?? await surface(width, height, storage[format], layers ? { layers, mips: nearestLevels } : { mips: mipsFor(batch, id, job) }));
    await drawMeshes(toolsOf(live()), batch, client, job, targets, !!old);
    if (!layers) for (const { thing } of targets) await shrink(batch, thing);
    return targets.map(item => ({ item }));
  }

  async function viewsOf(mipmaps = false) {
    const views = [];
    for (const id of job.inputs) {
      const from = id === null ? null : flat(pictures.get(id));
      views.push(!from ? look(blank) : mipmaps ? await filtered(batch, from) : look(from.item.thing));
    }
    return views;
  }
  if ("groups" in job) {
    const made = await ready(pipeline(job), job.program), views = await viewsOf(), lists: List[] = [], { encoder } = batch, { split } = job;
    for (const target of job.targets) {
      const item = await memory(4 * target.length, columnUse());
      lists.push({ item, binding: bound(item, target) });
    }
    for (const { item: { fresh, thing } } of lists) if (!fresh) encoder.clearBuffer(thing);
    const tableOf = (id: number) => {
      const { binding, fault = full } = pictures.get(id) ?? {};
      if (!binding) throw fault;
      return binding;
    };
    const tables = job.tables.map(tableOf);
    let first = 0;
    for (const groups of split ? await shared(batch, tableOf(split.loads), split.most) : [job.groups]) {
      if (split) job.numbers[1] = first;
      if (first) cut(batch);
      const values = await numbers(batch, job.numbers), run = batch.encoder.beginComputePass();
      bind(run, made, [values, ...(job.smooth ? [job.smooth === "across" ? across : smoothly] : []), ...views, ...tables, ...lists.map(({ binding }) => binding)]);
      run.dispatchWorkgroups(groups);
      run.end();
      first += groups;
    }
    return lists;
  }
  const { width, height } = job;
  const laid = async (computed: boolean) => {
    const lists: GPUBufferBinding[] = [];
    for (const { id, format } of job.targets) targets.push(await surface(width, height, storage[format], { computed, mips: mipsFor(batch, id, job) }));
    for (const data of job.buffers) {
      const { item, binding } = await filled(data, usage.STORAGE);
      batch.spent.push(item);
      lists.push(binding);
    }
    return lists;
  };
  if ("entry" in job) {
    const made = await ready(pipeline(job), job.program), views = await viewsOf(job.mipmaps), lists = await laid(true), { encoder } = batch;
    for (const { fresh, thing } of targets) if (!fresh) encoder.beginRenderPass(painting(face(thing))).end();
    const run = encoder.beginComputePass();
    bind(run, made, [...lists, ...targets.map(({ thing }) => face(thing)), ...(job.mipmaps || job.smooth ? [smoothly] : []), ...views]);
    run.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
    run.end();
    for (const { thing } of targets) await shrink(batch, thing);
    return targets.map(item => ({ item }));
  }
  const made = await ready(pipeline(job), job.program), views = await viewsOf(), lists = await laid(false), values = await numbers(batch, job.numbers);
  const limits = batch.limits;
  if (limits && job.limit) batch.encoder.clearBuffer(limits.flag);
  const run = batch.encoder.beginRenderPass({ colorAttachments: targets.flatMap(({ thing }) => painting(face(thing)).colorAttachments) });
  bind(run, made, [values, smoothly, ...views, ...lists]);
  if (limits && job.limit) run.setBindGroup(1, group(made.getBindGroupLayout(1), [{ buffer: limits.flag }]));
  run.draw(job.corners);
  run.end();
  if (limits && job.limit) {
    batch.encoder.copyBufferToBuffer(limits.flag, 0, limits.copy.thing, limits.cells.length * 4, 4);
    limits.cells.push(job.limit);
  }
  for (const { thing } of targets) await shrink(batch, thing);
  return targets.map(item => ({ item }));
}

function settle({ cells, note }: Slot, status: number, error?: unknown) {
  const { message, program = 0, id = 0 } = factsOf(error);
  if (message === full.message) status = -3;
  if (error) {
    write(note, said(error));
    Atomics.store(cells, 1, program);
    Atomics.store(cells, 2, id);
  }
  Atomics.store(cells, 0, status);
  Atomics.notify(cells, 0);
}

function hand({ data, place }: Slot, bytes: Uint8Array, line: number, row: number, height: number, rows = height, top = 0) {
  if (!place) {
    if (row === line) data.set(bytes, top * line);
    else for (let y = 0; y < rows; y++) data.set(bytes.subarray(y * row, y * row + line), (top + y) * line);
    return;
  }
  const { file, at, size } = place, step = size < row * height ? line : row;
  if (step < row) for (let y = 1; y < rows; y++) bytes.copyWithin(y * step, y * row, y * row + step);
  put({ file, at: at + top * step, size: rows < height ? rows * step : size }, bytes, round);
}

function end(slot: Slot) {
  const { place } = slot;
  if (place?.last) writeSync(place.file, Int32Array.of(place.last.value), 0, 4, place.last.at);
  settle(slot, 1);
}

type Strip = (top: number) => GPUTexelCopyTextureInfo | Promise<GPUTexelCopyTextureInfo>;
const isDisk = (error: unknown) => error instanceof Error && "syscall" in error;
const unshown = { message: "There is no memory left to show this picture." };
async function inPortions(batch: Batch, { width, height }: Pick<GPUTexture, "width" | "height">, slot: Slot, line: number, rows: number, strip: Strip) {
  const row = lined(line), { COPY_DST, MAP_READ } = flags.GPUBufferUsage, item = await memory(row * rows, COPY_DST | MAP_READ), buffer = item.thing;
  for (let top = 0; top < height; top += rows) {
    const count = Math.min(rows, height - top), bytes = row * count;
    batch.encoder.copyTextureToBuffer(await strip(top), { buffer, bytesPerRow: row }, [width, count]);
    cut(batch);
    await buffer.mapAsync(flags.GPUMapMode.READ, 0, bytes);
    try {
      hand(slot, new Uint8Array(buffer.getMappedRange(0, bytes)), line, row, height, count, top);
    } catch (error) {
      throw isDisk(error) ? unshown : error;
    } finally {
      buffer.unmap();
    }
  }
  batch.spent.push(item);
  return async (limits?: Promise<void>) => { if (limits) await limits; end(slot); };
}

async function copy(batch: Batch, texture: GPUTexture, slot: Slot) {
  const { width, height, format } = texture, line = depths[format] * width, row = lined(line), rows = portioned(row, height);
  if (rows < height) return inPortions(batch, texture, slot, line, rows, top => ({ texture, origin: [0, top] }));
  const { COPY_DST, MAP_READ } = flags.GPUBufferUsage, item = await memory(row * height, COPY_DST | MAP_READ);
  batch.encoder.copyTextureToBuffer({ texture }, { buffer: item.thing, bytesPerRow: row }, [width, height]);
  return fetched(item, slot, line, row, height);
}

async function copyList(batch: Batch, buffer: GPUBuffer, slot: Slot) {
  const { COPY_DST, MAP_READ } = flags.GPUBufferUsage, line = slot.data.length, item = await memory(line, COPY_DST | MAP_READ);
  batch.encoder.copyBufferToBuffer(buffer, 0, item.thing, 0, line);
  return fetched(item, slot, line, line, 1);
}

function fetched(item: Item<GPUBuffer>, slot: Slot, line: number, row: number, height: number) {
  const buffer = item.thing;
  return async (limits?: Promise<void>) => {
    try {
      await buffer.mapAsync(flags.GPUMapMode.READ, 0, row * height);
      hand(slot, new Uint8Array(buffer.getMappedRange(0, row * height)), line, row, height);
      buffer.unmap();
      give(item);
      if (limits) await limits;
      end(slot);
    } catch (error) {
      if (isDisk(error)) settle(slot, -1, unshown);
      else settle(slot, -4);
    }
  };
}

async function hang(batch: Batch, { thing }: Item<GPUTexture>, onto: Canvas, slot: Slot) {
  const { context, format } = onto, { width, height } = thing;
  const made = await ready(tool("hang", format)), room = await numbers(batch, Float32Array.of(width, height, 0, 0));
  return () => {
    const { canvas } = context, device = live();
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    if (onto.device !== device) context.configure({ device, format, alphaMode: "premultiplied" });
    onto.device = device;
    const encoder = device.createCommandEncoder(), run = encoder.beginRenderPass(painting(context.getCurrentTexture().createView()));
    bind(run, made, [look(thing), room]);
    run.draw(3);
    run.end();
    device.queue.submit([encoder.finish()]);
    settle(slot, 1);
  };
}

async function read(batch: Batch, { pictures }: Client, { id, slot, width, height, format, onto, purpose }: Ask): Promise<Finish> {
  if (over) throw full;
  const picture = pictures.get(id);
  if (!picture) return () => settle(slot, -4);
  if (picture.fault) return () => settle(slot, -1, picture.fault);
  if (onto && !picture.binding) return hang(batch, picture.item, onto, slot);
  if (!slot.data.length && !slot.place) return () => settle(slot, 1);
  if (picture.binding) return copyList(batch, picture.item.thing, slot);
  if (width === undefined) return () => settle(slot, -4);
  const { thing } = picture.item, whole = thing.width === width && thing.height === height;
  const exact = format.endsWith("f");
  if (whole && exact && thing.format === storage[format]) return copy(batch, thing, slot);
  const film = format === "nv12", numbers = format === "r32f" || format === "rg32f";
  const vector = thing.format === "rg32float", colors = purpose === "draw" && (vector || thing.format === "r32float");
  const name = film ? "film" : format === "rgbx8" ? "lay" : colors ? "colors" : whole ? "part" : numbers ? "sample" : purpose === "measure" ? "scatter" : "shrink";
  let source = thing, peak: GPUTexture | undefined;
  if (colors) {
    do {
      const from: GPUTexture = peak ?? thing;
      const next = await surface(Math.ceil(from.width / 8), Math.ceil(from.height / 8), "r32float");
      batch.spent.push(next);
      peak = next.thing;
      await convert(batch, "peak", from, peak, { vector: from === thing && vector });
    } while (peak.width > 1 || peak.height > 1);
  }
  const longest = Math.max(thing.width, thing.height);
  if (name === "shrink" && !exact && longest >= 2560 && Math.max(width, height) <= 320) {
    if (!picture.small) {
      const side = (n: number) => Math.max(1, Math.round(n * 640 / longest));
      const base = await surface(side(thing.width), side(thing.height), "rgba16float");
      await convert(batch, "shrink", thing, base.thing);
      picture.small = base;
    }
    source = picture.small.thing;
  }
  const goal = { width, height: film ? 1.5 * height : height, format: storage[format] }, line = depths[goal.format] * width, rows = portioned(lined(line), goal.height);
  const small = await surface(width, rows, goal.format);
  batch.spent.push(small);
  const strip = async (top: number) => {
    await convert(batch, name, source, small.thing, { height: goal.height, top, vector, peak });
    return { texture: small.thing };
  };
  if (rows < goal.height) return inPortions(batch, goal, slot, line, rows, strip);
  await strip(0);
  return copy(batch, small.thing, slot);
}

async function spill(batch: Batch, { pictures, spills }: Client, { id, slot }: Spill): Promise<Finish> {
  const picture = pictures.get(id);
  pictures.delete(id);
  if (!picture?.item) return () => settle(slot, -4);
  batch.spent.push(picture.item, picture.binding ? undefined : picture.small);
  const finish = await (picture.binding ? copyList(batch, picture.item.thing, slot) : copy(batch, picture.item.thing, slot));
  return () => { spills.set(id, finish().then(() => spills.delete(id))); };
}

function begin(careful: boolean, { mipmaps }: Order): Batch {
  taken = [];
  return { careful, mipmaps, encoder: live().createCommandEncoder(), commands: [], pages: [], spent: [], shared: new Map(), after: [] };
}

function submit({ commands, pages }: Pick<Batch, "commands" | "pages">) {
  for (const { item, data, length } of pages) live().queue.writeBuffer(item.thing, 0, data, 0, length);
  live().queue.submit(commands);
}

async function limitsOf({ copy, cells }: NonNullable<Batch["limits"]>) {
  const buffer = copy.thing;
  try {
    await buffer.mapAsync(flags.GPUMapMode.READ);
    const data = new Uint32Array(buffer.getMappedRange());
    cells.forEach(([flag, changed], i) => {
      if (data[i] && !Atomics.exchange(flag, 0, 1) && changed) Atomics.store(changed, 0, 1);
    });
    buffer.unmap();
    give(copy);
  } catch {
    buffer.destroy();
    if (device) allocated -= copy.bytes;
  }
}

function send(batch: Batch) {
  submit(batch);
  passing = Math.max(0.9 * passing, batch.spent.reduce((sum, item) => sum + (item?.bytes ?? 0), 0));
  give(...batch.spent);
  const limits = batch.limits && limitsOf(batch.limits);
  return batch.after.map(finish => finish(limits));
}

function undo(batch: Batch, { pictures }: Client, start = 0) {
  const items = new Set(taken.splice(start)), things = new Set([...items].map(({ thing }) => thing));
  free.splice(0, Infinity, ...free.filter(item => !items.has(item)));
  if (device) give(...items);
  batch.spent = batch.spent.filter(item => item && !items.has(item));
  batch.pages = batch.pages.filter(({ item }) => !items.has(item));
  for (const [key, thing] of batch.shared) if (things.has(thing)) batch.shared.delete(key);
  for (const [id, picture] of pictures) {
    if (picture.item && !picture.binding && picture.small && items.has(picture.small)) picture.small = undefined;
    if (!picture.item || !items.has(picture.item)) continue;
    if (picture.before && !items.has(picture.before)) Object.assign(picture, { item: picture.before, before: undefined });
    else pictures.delete(id);
  }
}

const faulty = (error: unknown, own: number): Fault => {
  const { program, id = own } = factsOf(error);
  return { message: said(error), program, id };
};

async function step<T>(batch: Batch, client: Client, id: number, run: () => Promise<T>, failed: (fault: Fault) => void) {
  if (!batch.careful) return run();
  const start = taken.length;
  try {
    let result: T | undefined;
    batch.commands.push(await checked(async () => {
      result = await run();
      return batch.encoder.finish();
    }));
    return result;
  } catch (error) {
    undo(batch, client, start);
    failed(faulty(error, id));
  } finally {
    if (device) batch.encoder = device.createCommandEncoder();
  }
}

async function work(batch: Batch, client: Client, { uploads, jobs, reads }: Order) {
  keys = always;
  const { pictures } = client, later = new Map(uploads.map(item => [item.id, item]));
  if (jobs.some(job => "limit" in job && job.limit)) {
    const { STORAGE, COPY_SRC, COPY_DST, MAP_READ } = flags.GPUBufferUsage;
    const flag = await memory(4, STORAGE | COPY_SRC | COPY_DST), copy = await memory(4 * jobs.length, COPY_DST | MAP_READ);
    batch.spent.push(flag);
    batch.limits = { flag: flag.thing, copy, cells: [] };
  }
  async function bring(ids: Iterable<number | null>) {
    for (const id of ids) {
      const item = id === null ? undefined : later.get(id);
      if (!item) continue;
      later.delete(item.id);
      await step(batch, client, item.id, () => upload(batch, client, item), fault => pictures.set(item.id, { fault }));
    }
  }
  await bring(uploads.flatMap(({ id, width }) => width === undefined ? id : []));
  for (const job of jobs) {
    await bring(job.inputs);
    let fault = [...job.inputs, ...job.needs].map(id => id === null ? undefined : pictures.get(id)?.fault).find(Boolean);
    keys = once(client.kept, job.program, () => new Set());
    const made = fault ? null : await step(batch, client, job.targets[0].id, () => draw(batch, client, job), error => { fault = error; });
    job.targets.forEach(({ id }, i) => {
      forget(client, id);
      pictures.set(id, made?.[i] ?? { fault: fault ?? full });
    });
    if (!job.drop?.length) continue;
    cut(batch);
    for (const id of job.drop) forget(client, id);
  }
  keys = always;
  await bring(later.keys());
  await copies(batch, client, reads, read);
}

async function copies<T extends Spill>(batch: Batch, client: Client, list: readonly T[], copy: (batch: Batch, client: Client, item: T) => Promise<Finish>) {
  for (const item of list) {
    const finish = await step(batch, client, item.id, () => copy(batch, client, item), fault => settle(item.slot, device ? -1 : -4, fault));
    if (finish) batch.after.push(finish);
  }
}

async function perform(client: Client, message: Order) {
  round++;
  until = !message.patient ? 0 : over ? 1 : performance.now() + patience;
  for (const id of message.drop) forget(client, id);
  if (!device && kind >= 0) await building(open);
  if (kind < 0) {
    for (const { slot } of [...message.spills, ...message.reads]) settle(slot, -1, refusal);
    return;
  }
  if (message.spills.length) {
    const batch = begin(true, message);
    await copies(batch, client, message.spills, spill);
    send(batch);
  }
  let batch = begin(false, message);
  try {
    batch.commands.push(await checked(async () => {
      await work(batch, client, message);
      return batch.encoder.finish();
    }));
  } catch {
    undo(batch, client);
    batch = begin(true, message);
    await work(batch, client, message);
  }
  const reads = send(batch);
  for (const id of message.last) forget(client, id);
  return reads;
}

async function compile({ compile: code, slot }: Trial) {
  if (!device && kind >= 0) await building(open);
  if (!device) return settle(slot, -4);
  try {
    await building(() => checked(() => live().createShaderModule({ code })));
    settle(slot, 1);
  } catch (error) {
    settle(slot, device ? -1 : -4, factsOf(error).whole ?? error);
  }
}

function count() {
  tell(HELD, Math.round(allocated / MB));
  const { free, total } = room();
  tell(ROOM, Math.max(few, allocated + free - margin - share(total) - passing) / MB);
}

async function answer(client: Client, message: Order) {
  if (client.closed) return;
  let reads;
  try {
    reads = await perform(client, message);
  } catch (error) {
    for (const { slot } of [...message.spills, ...message.reads])
      if (!Atomics.load(slot.cells, 0)) settle(slot, device ? -1 : -4, error);
  }
  for (const id of message.ended) leave(client, id);
  const done = () => {
    Atomics.add(client.signals, DONE, 1);
    Atomics.notify(client.signals, DONE);
  };
  if (device) device.queue.onSubmittedWorkDone().then(done, done);
  else done();
  const lasts = lacking(0, share) > 0 ? short : rounds;
  while (free.length && round - free[0].round > lasts) shed(1);
  release(round - rounds);
  count();
  clearTimeout(resting);
  resting = setTimeout(() => {
    groups.clear();
    shed(Infinity);
    release(Infinity);
    count();
  }, pause);
  return reads;
}

function listen(port: Desk) {
  let client: Client | undefined;
  port.onmessage = ({ data }) => {
    if ("port" in data) return listen(data.port);
    if (!("signals" in data)) {
      const own = client, work = turn.then(async () => {
        if ("renew" in data) over = false;
        else if ("compile" in data) return compile(data);
        else if (own) return answer(own, data);
      });
      turn = work;
      return work.then(async reads => {
        if (reads) await Promise.all(reads);
      });
    }
    client = { ...data, pictures: new Map(), spills: new Map(), kept: new Map(), closed: false };
    ({ card } = data);
    clients.add(client);
    if (kind > 0) greet();
    else turn = turn.then(async () => {
      if (!device) await building(open);
    });
  };
  port.addEventListener("close", () => {
    const own = client;
    if (!own) return;
    own.closed = true;
    turn = turn.then(() => {
      for (const id of [...own.pictures.keys()]) forget(own, id);
      for (const id of [...own.kept.keys()]) leave(own, id);
      clients.delete(own);
    });
  });
}
listen(self);
