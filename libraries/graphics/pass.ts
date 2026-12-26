import { light, type Fields, type Format, type Kind, type Mesh, type Numbers, type Picture, type Points, type Samples, type Size, type Table } from "@gemma/core";
import { corner } from "./corner.ts";
import type { Meshing } from "./mesh-worker.ts";
import type { Ask, Canvas, Card, Filling, Job, Painting, Passing, Shape, Slot, Spill, Stored, Upload, Working } from "./pass-worker.ts";
import type { Place } from "./shared.ts";

type Unseen = "depth32f" | "rgba8n";
export interface Inner { readonly texture: Size & { readonly format: Unseen; readonly layers?: number } }
type Raw = Float32Array | Uint32Array;
export type Data = Raw | Column;
type Handle = Picture | Inner | Column;
export type Outputs<T> = { readonly [K in keyof T]: T[K] extends Unseen ? Inner : Picture };
export type Settings = Table<number | Numbers>;
interface Trouble { readonly message: string; readonly passing?: string; readonly come?: () => boolean; by?: string }
interface Engine {
  readonly card: {
    readonly patient: boolean; readonly maker: string | undefined; readonly drawn: { last?: unknown };
    wait(cells: Int32Array, cell: number, old: number): number;
    answer(slot: Slot): boolean;
    trouble(kind: "late" | "full" | "crowded" | "gone"): Trouble;
    words(note: Uint8Array): string;
    goOn(quietly?: boolean): boolean;
    wall(): number;
  };
  columnOf(mesh: Mesh, name: string): Float32Array | Column;
  columnOf(points: Points, name: string): Float64Array | Column;
  columnOf<F extends Format>(picture: Picture, format: F): Samples[F];
  lateMesh(attributes: Table<Kind>, columns: () => Table<Raw | Column>, vertices: number, options?: { readonly faces?: Mesh["faces"]; readonly box?: Mesh["box"]; readonly closed?: boolean; outlives?(): readonly object[] }): Mesh;
  createPoints<F extends Table<Kind>>(attributes: F, columns: { readonly [K in keyof F]: object }, length?: number, options?: { readonly box?: Mesh["box"] }): Points<Fields<F>>;
  createTexture(texture: Size & { readonly format: Stored; readonly layers?: number }, picture: Sheet): Picture;
}
interface Program { readonly id: number; good: boolean; error: string | null }
type Task = { readonly program: number; readonly once?: boolean } & (Painting & (Passing | Working | Meshing) | Filling);
interface Recipe { readonly images: readonly (Handle | null)[]; readonly tables: readonly Data[]; readonly program: Program; readonly made: Sheet[]; readonly by: string | undefined; readonly job: Task; past?: Handle | null }
interface Thing { readonly id: number; readonly size: number; readonly recipe?: Recipe }
interface Held { readonly handle: object; readonly picture?: Sheet; size: number; readonly program?: Program; sure: boolean }
interface Work { readonly id: number; readonly jobs: Job[]; readonly uploads: readonly Upload[]; readonly uses: Map<number, Held>; readonly over: readonly number[]; readonly smoothed: ReadonlySet<Sheet> }
interface View extends Size { readonly format: Stored }
interface Target { readonly format: Stored; place(bytes: number): Place }
type Asked = Slot & { readonly format: Stored | undefined; sent: boolean };
const { card, columnOf, lateMesh, createTexture, createPoints }: Engine = Reflect.get(globalThis, Symbol.for("gemma.media")), connect: (url: URL) => Card = Reflect.get(globalThis, Symbol.for("gemma.connect"));
const [DONE, LOST, KIND, HELD, WAITS, ROOM, SIDE] = [0, 1, 2, 3, 4, 5, 6];
const MB = 1 << 20, ahead = 2, portion = 16 * MB;
export const most = 32768;
const signals = new Int32Array(new SharedArrayBuffer(28)), note = new Uint8Array(new SharedArrayBuffer(4096));
export const budget = { card: 2048 * MB, get taken() { return Atomics.load(signals, HELD) * MB; } };
export const { drawn, goOn } = card;
export { columnOf, createPoints, lateMesh };
const pictures = new WeakMap<object, Sheet>(), columns = new WeakMap<Raw, Thing>(), programs = new Map<string, Program>(), held = new Map<number, Held>();
let worker: Card | undefined, serial = 0, used = 0, sent = 0, losses = 0, room = Infinity, restless = false, idle: Slot | undefined, trials: { readonly slot: Slot; readonly work: Work; readonly picture: Sheet }[] = [];
let batch = empty(), owed = { batch, before: new Set<Sheet>(), now: new Set<Sheet>() };

const kinds: Table<string> = { 1: "f32", 2: "vec2f", 3: "vec3f", 4: "vec4f" };
const isUnseen = (format: string): format is Unseen => format === "depth32f" || format === "rgba8n";
const isInner = (handle: Picture | Inner): handle is Inner => isUnseen(handle.texture.format);
export const holdsNumbers = (format: string) => format.endsWith("32f");
const gray = (format: string) => format === "r8" || format === "r32f";
const bytesOf = (handle: Picture) => {
  const { buffer, byteOffset, byteLength } = columnOf(handle, handle.texture.format);
  return new Uint8Array(buffer, byteOffset, byteLength);
};

export function pack(settings: Settings) {
  const fields: string[] = [], numbers: number[] = [];
  for (const [name, value] of Object.entries(settings)) {
    const slot = typeof value === "number" ? [value] : Array.from(value);
    if (!kinds[slot.length] || !slot.every(Number.isFinite)) throw TypeError(`Expected one to four finite numbers in ${name}`);
    numbers.push(...slot, ...Array<number>(4 - slot.length).fill(0));
    fields.push(`@size(16) ${name}: ${kinds[slot.length]}`);
  }
  if (!fields.length) return { fields: "none: vec4f", numbers: new Float32Array(4) };
  return { fields: fields.join(", "), numbers: Float32Array.from(numbers) };
}

export const whole = (value: string) => `vec4f(clamp(${value}.rgb, vec3f(-65504), vec3f(65504)), saturate(${value}.a))`;

function program(code: string, fields: string, initialize: string, more: Also, net: string | undefined, format: Stored) {
  const also = Object.values(more), answers = ["image", ...also.map((_, i) => "also" + i)];
  return `${code}
${light.wgsl}
struct PassSettings { ${fields} }
@group(0) @binding(0) var<uniform> settings: PassSettings;
@group(0) @binding(1) var smoothly: sampler;
${net ?? corner}
struct PassAnswer { ${answers.map((name, i) => `@location(${i}) ${name}: vec4f`).join(", ")} }
@fragment fn passPixel(@builtin(position) at: vec4f${net ? ", @location(0) part: vec2f" : ""}) -> PassAnswer {
  ${initialize}let passed = draw(at.xy${net ? ", part" : ""});
  return PassAnswer(${[holdsNumbers(format) ? "passed" : whole("passed"), ...also.map(({ value }) => value)].join(", ")});
}`;
}

type Also = Table<{ readonly format: Stored; readonly value: string }>;
const capacity = () => Math.min(budget.card, (Atomics.load(signals, ROOM) || Infinity) * MB) * 7 / 8;
const roomy = (bytes: number) => 2 ** Math.ceil(Math.log2(Math.max(256, bytes)));

function columnFor(data: Data): Thing {
  if (data instanceof Column) return data;
  let known = columns.get(data);
  if (!known) columns.set(data, known = { id: ++serial, size: roomy(data.byteLength) });
  return known;
}

function empty() {
  return { drop: new Map<number, Held | null>(), spills: [] as Spill[], uploads: [] as Upload[], jobs: [] as Job[], reads: [] as Ask[], mipmaps: new Set<number>() };
}

const strides: Table<number> = { rgba16f: 8, rg32f: 8, r8: 1, nv12: 1.5 };
const weigh = (shape: Shape) => shape.width === undefined ? 4 * shape.length : (strides[shape.format] ?? 4) * shape.width * shape.height * (shape.layers ?? 1);
const needsOf = ({ images, tables }: Recipe) => [...images.filter(image => image !== null).map(pictureOf), ...tables.filter(data => data instanceof Column)];
const again = (picture?: Sheet) => !picture || !!(picture.recipe || picture.sampled || picture.stored);
const weightOf = ({ picture, size }: Held) => picture?.weight ?? size;

function start() {
  if (worker || Atomics.load(signals, KIND) < 0) return;
  try {
    const url = new URL("./pass-worker.ts", import.meta.url);
    worker = connect(url);
    worker.postMessage({ signals, note, card: budget.card });
    worker.unref();
  } catch (error) {
    new TextEncoder().encodeInto("This picture needs WebGPU. " + (error as Error).message, note);
    Atomics.store(signals, KIND, -1);
  }
}

function opened(signal: number) {
  start();
  try {
    if (!Atomics.load(signals, KIND)) card.wait(signals, KIND, 0);
  } catch {}
  return Atomics.load(signals, signal);
}
export const widest = () => opened(SIDE) || most;

function resync() {
  const count = Atomics.load(signals, LOST);
  if (count === losses) return;
  losses = count;
  for (const { picture } of held.values()) if (picture && !again(picture)) picture.lost = true;
  for (const { slot } of [...batch.spills, ...batch.reads]) Atomics.store(slot.cells, 0, -4);
  held.clear();
  used = 0;
  batch = empty();
}

function slotOf(bytes: number): Slot {
  if (idle?.data.length === bytes) {
    const slot = idle;
    idle = undefined;
    slot.cells.fill(0);
    return slot;
  }
  const shared = new SharedArrayBuffer(4112 + bytes);
  return { cells: new Int32Array(shared, 0, 4), note: new Uint8Array(shared, 16, 4096), data: new Uint8Array(shared, 4112) };
}

const isDone = ({ cells }: Slot) => Atomics.load(cells, 0) !== 0;

function finish(slot: Slot, picture: Sheet) {
  try {
    return card.answer(slot);
  } catch (error) {
    if (!isDone(slot)) throw error;
    const [, wrong, id] = slot.cells;
    const trouble = error as Trouble;
    for (const program of programs.values()) if (program.id === wrong) program.error = trouble.message;
    trouble.by = forget(picture, id);
    throw trouble;
  }
}

function flush(uses?: ReadonlyMap<number, Held>) {
  const { drop, spills, uploads, jobs, reads, mipmaps } = batch;
  if (!drop.size && ![spills, uploads, jobs, reads].some(list => list.length)) return false;
  start();
  try {
    for (let done = Atomics.load(signals, DONE); sent - done > ahead;) done = card.wait(signals, DONE, done);
  } catch {}
  batch = empty();
  worker?.postMessage({ drop: [...drop.keys()], spills, uploads, jobs, reads, mipmaps, last: endings(jobs, reads, uses), patient: card.patient });
  sent++;
  return true;
}

function endings(jobs: readonly Job[], reads: readonly Ask[], uses?: ReadonlyMap<number, Held>) {
  const last: number[] = [];
  for (const id of [...jobs.flatMap(({ once, inputs }) => once ? inputs : []), ...reads.flatMap(({ once, id }) => once ? id : [])]) {
    const item = id === null ? undefined : held.get(id);
    if (id === null || !item?.picture?.fleeting || uses?.has(id)) continue;
    held.delete(id);
    used -= item.size;
    last.push(id);
  }
  return last;
}

function release(id: number, item: Held) {
  held.delete(id);
  used -= item.size;
  batch.drop.set(id, item);
}

function spill(id: number, { picture, size }: Held) {
  if (!picture) return;
  if (picture.size > room) throw card.trouble("full");
  room -= picture.size;
  picture.stored = slotOf(picture.size);
  batch.spills.push({ id, slot: picture.stored });
  held.delete(id);
  used -= size;
}

function clear(limit: number, uses: ReadonlyMap<number, Held>) {
  flush(uses);
  for (const easy of [true, false]) for (const [id, item] of held) {
    if (used <= limit) return;
    if (!uses.has(id) && again(item.picture) === easy) (easy ? release : spill)(id, item);
  }
}

function find(id: number) {
  const item = batch.drop.get(id);
  if (item) {
    batch.drop.delete(id);
    held.set(id, item);
    used += item.size;
    restless = true;
  }
  return held.get(id);
}

function load(picture: Sheet, loads: Map<number, Uint8Array | Raw | null>) {
  const { id, recipe, stored, lost } = picture;
  if (loads.has(id) || stored || lost || find(id)) return;
  loads.set(id, recipe ? null : picture.content());
  if (!recipe) return;
  if (recipe.program.error) throw { message: recipe.program.error, by: recipe.by };
  for (const need of needsOf(recipe)) load(need, loads);
}

function plan(picture: Sheet): Work {
  resync();
  const jobs: Job[] = [], uploads: Upload[] = [], uses = new Map<number, Held>(), loads = new Map<number, Uint8Array | Raw | null>(), over: number[] = [], smoothed = new Set<Sheet>();
  load(picture, loads);
  function visit(picture: Sheet): number | null {
    const { id, shape, size, recipe, handle, stored } = picture;
    if (uses.has(id)) return id;
    const known = find(id);
    if (known) uses.set(id, known);
    else if (picture.lost) return null;
    else if (!recipe) {
      if (batch.spills.some(spill => spill.id === id)) flush(uses);
      uploads.push({ id, ...shape, ...(stored ? { slot: stored } : { data: loads.get(id) ?? picture.content() }) });
      picture.trips++;
      uses.set(id, { handle, picture, size, sure: true });
    } else {
      const { images, tables, program, job, made } = recipe, past = recipe.past ? pictureOf(recipe.past).id : null, taken = past !== null && !uses.has(past) && !over.includes(past) && !!find(past);
      const inputs = images.map(image => image ? visit(pictureOf(image)) : null), sharp = "parts" in job ? [job.sheet, job.around?.[1]] : "mipmaps" in job && job.mipmaps ? [] : inputs.keys().toArray();
      images.forEach((image, i) => { if (image && !sharp.includes(i)) smoothed.add(pictureOf(image)); });
      const needs = tables.filter(data => data instanceof Column).map(visit).map(id => {
        if (id === null) throw card.trouble("gone");
        return id;
      });
      const sure = program.good && [...inputs, ...needs].every(id => id === null || uses.get(id)?.sure);
      for (const data of tables) if (!(data instanceof Column)) {
        const { id, size } = columnFor(data), known = uses.get(id) ?? find(id);
        if (known) uses.set(id, known);
        else {
          uploads.push({ id, length: data.length, data });
          uses.set(id, { handle: data, size, sure: true });
        }
      }
      for (const picture of made) uses.set(picture.id, { handle: picture.handle, picture, size: picture.size, program, sure });
      if (taken) over.push(past);
      jobs.push({ ...job, inputs, needs, past: taken ? past : null });
    }
    return id;
  }
  const id = visit(picture);
  if (id === null) throw card.trouble("gone");
  return { id, jobs, uploads, uses, over, smoothed };
}

function lighten({ id, jobs, uploads, uses }: Work, all: boolean) {
  const seen = new Set<number | null>([id]), gone = new Set<number>(), own = new Set([...uploads, ...jobs.flatMap<{ readonly id: number }>(({ targets }) => [...targets])].map(({ id }) => id));
  for (const job of jobs.toReversed()) {
    const last = new Set([...job.targets.map(({ id }) => id), ...job.inputs, ...job.needs]).difference(seen);
    const drop = job.drop = [...last].flatMap(id => id !== null && own.has(id) && (all ? again(uses.get(id)?.picture) : job.once && uses.get(id)?.picture?.fleeting) ? [id] : []);
    last.forEach(id => seen.add(id));
    drop.forEach(id => gone.add(id));
  }
  return gone;
}

function commit(work: Work) {
  const { jobs, uploads, uses, over, smoothed } = work;
  for (const id of over) {
    used -= held.get(id)?.size ?? 0;
    held.delete(id);
  }
  for (const picture of smoothed) picture.mipmaps = true;
  let gone = lighten(work, false);
  const fresh = uses.entries().reduce((sum, [id, item]) => gone.has(id) ? sum : sum + weightOf(item) - (held.get(id)?.size ?? 0), 0), limit = capacity() - fresh;
  if (used > limit) clear(limit, uses);
  if (used > limit && used + fresh > (opened(ROOM) * MB * 3 / 4 || budget.card)) gone = lighten(work, true);
  for (const [id, item] of uses) {
    if (item.picture?.mipmaps) batch.mipmaps.add(id);
    if (gone.has(id)) continue;
    const size = weightOf(item);
    used += size - (held.delete(id) ? item.size : 0);
    held.set(id, Object.assign(item, { size }));
  }
  batch.uploads.push(...uploads);
  batch.jobs.push(...jobs);
  if (fresh) restless = true;
  if (gone.size) flush();
}

function trust({ uses }: Work) {
  const proven = new Set(uses.values().flatMap(({ sure, picture }) => sure || !picture ? [] : [picture]));
  for (const { id, recipe } of proven) {
    const item = uses.get(id) ?? held.get(id), program = item?.program ?? recipe?.program;
    if (item?.sure) continue;
    if (item) item.sure = true;
    if (program) program.good = true;
    if (recipe) needsOf(recipe).forEach(need => proven.add(need));
  }
}

function learn() {
  trials = trials.filter(({ slot, work, picture }) => {
    if (!isDone(slot)) return true;
    try { if (finish(slot, picture)) trust(work); } catch {}
    return false;
  });
}

function forget(picture: Sheet, id: number) {
  const met = new Map<Thing, boolean>();
  let by: string | undefined;
  const spoiled = (thing: Thing) => {
    let bad = met.get(thing);
    if (bad === undefined) {
      const { recipe } = thing, own = (recipe?.made ?? [thing]).some(part => part.id === id);
      const sources: Thing[] = recipe ? [...recipe.images.filter(image => image !== null).map(pictureOf), ...recipe.tables.map(columnFor)].filter(spoiled) : [];
      if (own || sources.some(({ id: source, recipe }) => source === id && !recipe)) by ??= recipe?.by;
      met.set(thing, bad = !id || own || sources.length > 0);
    }
    return bad;
  };
  spoiled(picture);
  const gone = [...met].flatMap(([{ id, recipe }, bad]) => bad ? recipe?.made.map(({ id }) => id) ?? [id] : []).filter(id => held.has(id) && again(held.get(id)?.picture));
  if (gone.length) flush();
  for (const id of gone) {
    const item = held.get(id);
    if (item) release(id, item);
    batch.drop.set(id, null);
  }
  return by;
}

const desk = Object.freeze({
  flush: () => flush(),
  renew() { worker?.postMessage({ renew: true }); },
  get restless() { return restless; },
  get waiting() { return Atomics.load(signals, WAITS) > 0; },
  get leaving() { return [batch.uploads, batch.jobs, batch.reads].some(list => list.length > 0); },
  tend(alive: ReadonlySet<object>, free: number) {
    resync();
    const posted = flush();
    room = free;
    restless = false;
    for (const [id, item] of held) {
      const { job, images } = item.picture?.recipe ?? {}, lives = alive.has(item.handle) || job?.once && images?.every(image => !image || alive.has(image));
      if (!lives) release(id, item);
    }
    if (!posted) flush();
  },
});

class Sheet {
  readonly id: number;
  readonly shape: Shape;
  readonly size: number;
  handle!: Handle;
  recipe?: Recipe;
  stored?: Slot;
  slot?: Asked;
  samples?: Float32Array;
  sampled = false;
  lost = false;
  brief = false;
  mipmaps = false;
  trips = 0;
  constructor(shape: Shape, id = ++serial) {
    this.id = id;
    this.shape = shape;
    this.size = shape.width ? weigh(shape) : roomy(weigh(shape));
  }
  content(): Uint8Array | Raw {
    const { handle } = this;
    if (handle instanceof Column || isInner(handle)) throw card.trouble("gone");
    return bytesOf(handle);
  }
  get desk() { return desk; }
  get weight() { return this.mipmaps || this.shape.layers ? Math.ceil(4 / 3 * this.size) : this.size; }
  get fleeting() { return !this.recipe && !this.mipmaps && this.size >= portion && this.trips < 3 && again(this); }
  get bytes() { return (this.stored?.data.length ?? 0) + (this.slot?.data.length ?? 0); }
  get sources(): (Handle | Raw)[] {
    const { images = [], tables = [] } = this.recipe ?? {};
    return [...images.flatMap(image => image ? [image, pictures.get(image)?.recipe?.past] : []).filter(image => !!image), ...tables.filter(data => !(isColumn(data) && data.brief))];
  }
  get films() {
    const { width = 0, height = 0 } = this.shape;
    return Math.min(width, height) > 1 && 1.5 * height <= widest();
  }
  ask(work: Work, view: Shape & { readonly onto?: Canvas; readonly once?: boolean }, bytes: number, to?: Target) {
    if (Atomics.load(signals, KIND) < 0) throw card.words(note);
    const slot: Slot = to ? { ...slotOf(0), place: to.place(bytes) } : slotOf(bytes);
    batch.reads.push({ id: work.id, slot, ...view });
    return slot;
  }
  viewAs(format?: Stored): Shape {
    const { shape } = this;
    if (shape.width === undefined || !format) return shape;
    return { ...shape, format, ...(format === "nv12" && { width: shape.width & ~1, height: shape.height & ~1 }) };
  }
  fetch(format?: Stored) {
    if (this.slot && this.slot.format === format) return this.slot;
    const work = plan(this), view = this.viewAs(format);
    commit(work);
    return this.slot = Object.assign(this.ask(work, view, weigh(view)), { format, sent: false });
  }
  send() {
    const slot = this.fetch(this.shape.format);
    slot.sent = true;
    return slot;
  }
  read(format?: Stored): Uint8Array | Float32Array {
    for (let tries = 0; ; tries++) {
      const slot = this.fetch(format);
      if (!isDone(slot)) flush();
      try {
        if (finish(slot, this)) {
          if (!slot.sent && format) idle = slot;
          if (format === this.shape.format) this.taken(slot.data);
          return slot.data;
        }
        if (tries) throw card.trouble("gone");
        resync();
      } finally {
        if (isDone(slot)) this.slot = undefined;
      }
    }
  }
  taken({ buffer, byteOffset }: Uint8Array) {
    this.recipe = undefined;
    this.sampled = true;
    if (this.shape.length !== undefined) this.samples = new Float32Array(buffer, byteOffset, this.shape.length);
  }
  keep() {
    if (!this.recipe) return;
    learn();
    const work = plan(this);
    commit(work);
    if (work.uses.values().some(item => !item.sure)) {
      const slot = this.ask(work, this.shape, 0);
      flush();
      try {
        if (!finish(slot, this)) throw card.trouble("gone");
      } catch (error) {
        if (!isDone(slot)) trials.push({ slot, work, picture: this });
        throw error;
      }
      trust(work);
    }
    this.recipe = undefined;
    restless = true;
  }
  glance(width: number, height: number, wait: boolean, to?: Target) {
    start();
    if (!wait && (!Atomics.load(signals, KIND) || !desk.leaving && sent - Atomics.load(signals, DONE) >= ahead)) return;
    const work = plan(this), { format: own = "rgba8" } = this.shape, format = to?.format ?? (holdsNumbers(own) ? own : "rgba8");
    commit(work);
    const view = { width, height, format }, slot = this.ask(work, { ...view, once: true }, weigh(view), to);
    return { place: slot.place, done: () => isDone(slot), take: (wait: boolean) => this.take(work, view, slot, wait) };
  }
  take(work: Work, view: View, slot: Slot, wait: boolean) {
    if (wait) flush();
    else if (!isDone(slot)) return;
    if (!finish(slot, this)) return null;
    trust(work);
    if (slot.place) return { ...view, data: slot.place };
    const { buffer, byteOffset, length } = slot.data;
    return { ...view, data: holdsNumbers(view.format) ? new Float32Array(buffer, byteOffset, length / 4) : slot.data };
  }
}

export class Column extends Sheet {
  get length() { return this.shape.length ?? 0; }
  get byteLength() { return 4 * this.length; }
  override content() {
    if (!this.samples) throw card.trouble("gone");
    return this.samples;
  }
  order() {
    if (!this.samples) this.fetch();
  }
  get isRead() {
    this.order();
    return !!this.samples || !!this.slot && isDone(this.slot);
  }
  override read() {
    if (!this.samples) super.read();
    return this.content();
  }

}

export const isColumn = (data: object | null | undefined): data is Column => !!data && "desk" in data;

export function pictureOf(handle: Handle) {
  if (handle instanceof Column) return handle;
  let picture = pictures.get(handle);
  if (!picture) pictures.set(handle, picture = Object.assign(new Sheet(handle.texture), { handle, sampled: true }));
  return picture;
}

export function hang(handle: Picture, onto: Canvas) {
  start();
  if (Atomics.load(signals, KIND) < 0) throw card.words(note);
  if (!Atomics.load(signals, KIND)) return null;
  const picture = pictureOf(handle), work = plan(picture);
  commit(work);
  const slot = picture.ask(work, { ...picture.shape, onto }, 0);
  flush();
  return () => {
    if (!isDone(slot)) return undefined;
    const good = finish(slot, picture);
    if (good) trust(work);
    return good;
  };
}

export function rest() {
  resync();
  flush();
  for (const [id, item] of held) if (again(item.picture)) release(id, item); else if (item.size <= room) spill(id, item);
  flush();
}

export const isThere = (handle: Handle) => !!find(pictureOf(handle).id);

function missing(picture: Sheet): Sheet[] {
  const { id, recipe, stored, lost } = picture;
  if (stored || lost || find(id)) return [];
  if (!recipe) return [picture];
  return recipe.job.once ? recipe.images.flatMap(image => image ? missing(pictureOf(image)) : []) : [];
}

export function onTheirWay<T extends Picture | Inner>(handles: readonly T[]) {
  resync();
  if (owed.batch !== batch) owed = { batch, before: owed.now, now: new Set() };
  const waits = new Set<T>(), lacks = [...new Set(handles)].map(handle => [handle, missing(pictureOf(handle))] as const), apart = [...new Set(lacks.flatMap(([, own]) => own))];
  const whole = apart.reduce((sum, { weight }) => sum + weight, 0);
  if (apart.length < 2 || whole <= portion || used + whole > capacity() || apart.some(({ trips }) => trips > 2)) return waits;
  if (owed.before.size && !apart.some(picture => owed.before.has(picture))) {
    owed.before.forEach(picture => owed.now.add(picture));
    return waits;
  }
  if (!card.goOn()) return waits;
  let left = sent - Atomics.load(signals, DONE) < ahead ? portion : 0;
  for (const picture of apart) {
    if (left && (left === portion || picture.size <= left)) {
      left = Math.max(0, left - picture.size);
      commit(plan(picture));
    } else owed.now.add(picture);
  }
  for (const [handle, own] of lacks) if (own.some(picture => owed.now.has(picture))) waits.add(handle);
  return waits;
}

export const order = (handle: Picture, format: Stored = handle.texture.format) => pictureOf(handle).fetch(format);

interface Described {
  readonly code?: string; readonly codes?: readonly (string | undefined)[]; readonly entry?: string; readonly buffers?: readonly unknown[]; readonly groups?: number; readonly tables?: readonly unknown[];
  readonly mipmaps?: boolean; readonly smooth?: boolean;
}
function programOf({ code, codes = [code], entry, buffers, groups, tables, mipmaps, smooth }: Described, targets: readonly { readonly id: number; readonly format?: Stored }[]) {
  const key = [entry, buffers?.length, groups && tables?.length, mipmaps, smooth, targets.map(({ format }) => format), ...codes].join("\n");
  let program = programs.get(key);
  if (program) programs.delete(key);
  else {
    const [oldest] = programs.keys();
    if (programs.size === 256) programs.delete(oldest);
    program = { id: ++serial, good: false, error: null };
  }
  programs.set(key, program);
  return program;
}

const idOf = (data: Data) => columnFor(data).id, idFor = (data: Data | null | undefined) => data ? idOf(data) : null;
type Bare<J> = J extends { readonly program: number } ? Omit<J, "program"> : never;
function recipeOf(job: Bare<Task>, images: Recipe["images"], tables: readonly Data[]): Recipe {
  const program = programOf(job, job.targets);
  start();
  return { images, tables, program, made: [], by: card.maker, job: { ...job, program: program.id } };
}

function outputs<T extends Table<Stored>>(width: number, height: number, job: (Passing | Working | Meshing) & { readonly once?: boolean }, images: Recipe["images"], tables: readonly Data[], formats: T): Outputs<T> {
  const limit = Atomics.load(signals, SIDE) || most;
  if (![width, height].every(n => Number.isInteger(n) && n > 0 && n <= limit)) throw `A picture can have 1 to ${limit} pixels a side, not ${width} × ${height}`;
  const targets = Object.entries(formats).map(([name, format]) => {
    if (!["rgba16f", "r32f", "rg32f"].includes(format) && !isUnseen(format)) throw TypeError("Unexpected target format " + format);
    return { id: ++serial, name, format };
  });
  const recipe = recipeOf({ ...job, width, height, targets }, images, tables), layers = "layers" in job ? job.layers : undefined;
  return Object.fromEntries(targets.map(({ id, name, format }) => {
    const texture = { width, height, format, ...(layers && { layers }) }, picture = Object.assign(new Sheet(texture, id), { recipe });
    picture.handle = isUnseen(format) ? Object.freeze({ texture: { ...texture, format } }) : createTexture(texture, picture);
    pictures.set(picture.handle, picture);
    recipe.made.push(picture);
    return [name, picture.handle];
  })) as Outputs<T>;
}

interface Columns<C extends string, B extends string> {
  readonly code: string; readonly entry?: string; readonly groups: number; readonly numbers?: ArrayBufferView; readonly tables?: readonly Data[]; readonly images?: readonly (Picture | null)[]; readonly smooth?: boolean;
  readonly columns?: Readonly<Record<C, number>>; readonly brief?: Readonly<Record<B, number>>;
}
const none = new Float32Array(4);
export function computeColumns<C extends string = never, B extends string = never>({ code, entry = "main", groups, numbers = none, tables = [], images = [], smooth = false, columns, brief }: Columns<C, B>): Readonly<Record<C | B, Column>> {
  const targets = Object.entries<number>({ ...columns, ...brief }).map(([name, length]) => ({ id: ++serial, name, length }));
  if (![groups, ...targets.map(({ length }) => length)].every(n => Number.isInteger(n) && n > 0)) throw TypeError("Expected whole numbers above zero");
  const recipe = recipeOf({ code, entry, groups, numbers, tables: tables.map(idOf), smooth, targets }, images.slice(), tables.slice());
  return Object.fromEntries(targets.map(({ id, name, length }) => {
    const column = new Column({ length }, id);
    Object.assign(column, { handle: column, recipe, brief: !!brief && name in brief });
    recipe.made.push(column);
    return [name, column];
  })) as Record<C | B, Column>;
}

interface Computing<T> extends Size {
  readonly code: string; readonly buffers?: readonly Float32Array[]; readonly targets: T; readonly images?: readonly (Picture | Inner | null)[]; readonly entry?: string;
  readonly mipmaps?: boolean; readonly smooth?: boolean; readonly once?: boolean;
}
export function compute<const T extends Table<Stored>>({ width, height, code, buffers = [], targets, images = [], entry = "main", mipmaps = false, smooth = false, once = false }: Computing<T>) {
  if (!Object.keys(targets).length) throw TypeError("Expected at least one compute target");
  return outputs(width, height, { code, entry, buffers, mipmaps, smooth, once }, images.slice(), [], targets);
}

interface Drawing<T> extends Size, Omit<Meshing<Data>, "own"> {
  readonly targets: T; readonly images?: readonly (Picture | Inner | null)[]; readonly own?: Meshing<Data>["own"]; readonly past?: Inner;
}
export function draw<const T extends Table<Stored>>({ width, height, targets, images = [], tables, parts, own = [], past, ...job }: Drawing<T>) {
  const columns = [...parts.flatMap(part => [...part.columns, ...part.levels?.map(({ index }) => index) ?? [], part.spots, part.args, ...part.wires ?? []]).filter(data => !!data), ...own.flatMap(({ lists }) => lists)];
  const made = outputs(width, height, {
    ...job, tables: tables.map(idOf), parts: parts.map(part => ({ ...part, columns: part.columns.map(idFor), levels: part.levels?.map(({ index, count }) => ({ index: idOf(index), count })), spots: idFor(part.spots), args: idFor(part.args), wires: part.wires?.map(idFor) })),
    own: own.map(item => ({ ...item, lists: item.lists.map(idOf) })),
  }, images, [...new Set([...tables, ...columns])], targets);
  const old = past && pictureOf(past).recipe, [now] = Object.values<Picture | Inner>(made).map(handle => pictureOf(handle).recipe);
  if (old) old.past = null;
  if (past && now) now.past = past;
  return made;
}

const plain: Table<string> = { r8: "c.r", r32f: "c.r", rg32f: "length(c.xy)" };
export const alike = (a: Picture, b: Picture) => a.texture.width === b.texture.width && a.texture.height === b.texture.height;
export const toneOf = ({ texture: { format } }: Picture, colored = "paintedOf(c)") => plain[format] ?? colored;
const leveling = (tone: string) => `${light.wgsl}
@group(0) @binding(0) var levels: texture_storage_2d<r32float, write>;
@group(0) @binding(1) var picture: texture_2d<f32>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(levels))) { return; }
  let c = textureLoad(picture, id.xy, 0);
  textureStore(levels, id.xy, vec4f(${tone}));
}`;
function leveled(colored: string) {
  const levels = new WeakMap<Picture, Picture>();
  function level(picture: Picture): Picture;
  function level(picture: Picture | null): Picture | null;
  function level(picture: Picture | null) {
    if (!picture || gray(picture.texture.format)) return picture;
    const { width, height } = picture.texture;
    let made = levels.get(picture);
    if (!made) levels.set(picture, made = compute({ width, height, code: leveling(toneOf(picture, colored)), images: [picture], targets: { levels: "r32f" } }).levels);
    return made;
  }
  return level;
}
export const levelsOf = leveled("brightnessOf(c)");
export const paintedOf = leveled("paintedOf(c)");

interface Shader<A extends string = string> {
  readonly code: string; readonly settings: Settings; readonly initialize: string; readonly also?: Readonly<Record<A, { readonly format: Stored; readonly value: string }>>;
  readonly net?: string; readonly format?: Stored;
}
export interface Passes<A extends string = string> extends Shader<A>, Size {
  readonly images: readonly (Picture | null)[]; readonly blocks?: readonly Float32Array[]; readonly lists: readonly Float32Array[]; readonly corners?: number;
}
export function shaderOf({ code, settings, initialize, also = {}, net, format = "rgba16f" }: Shader) {
  const { fields, numbers } = pack(settings);
  return { code: "diagnostic(off, derivative_uniformity);\n" + program(code, fields, initialize, also, net, format), numbers };
}

export function passes<A extends string = never>({ width, height, images, blocks = [], lists, corners = 3, ...options }: Passes<A>): Readonly<Record<A | "image", Picture>> {
  const also: Also = options.also ?? {}, formats = Object.fromEntries(Object.entries(also).map(([name, { format }]) => [name, format]));
  return outputs<Table<Stored>>(width, height, { ...shaderOf(options), corners, blocks, buffers: lists }, images.slice(), [], { image: options.format ?? "rgba16f", ...formats }) as Record<A | "image", Picture>;
}

export async function awaited(column: Data) {
  if (!isColumn(column) || column.isRead || !column.slot) return;
  flush();
  await Atomics.waitAsync(column.slot.cells, 0, 0).value;
}

export async function check(code: string, text: string, hint: string) {
  start();
  if (Atomics.load(signals, KIND) < 0) return;
  const slot = slotOf(0), { cells, note } = slot;
  worker?.postMessage({ check: code, slot });
  await Atomics.waitAsync(cells, 0, 0).value;
  if (Atomics.load(cells, 0) !== -1) return;
  const words = card.words(note), message = /\berror: ([^\n]+)/.exec(words)?.[1] ?? words;
  const before = code.slice(0, code.indexOf(text)).split("\n").length - 1, lines = text.split("\n");
  const places = [...words.matchAll(/:(\d+):(\d+) (?:error|note): /g)].map(([, line, column]) => [Number(line) - before, Number(column)]);
  const place = places.find(([line]) => line > 0 && line <= lines.length);
  if (place) throw { message, place };
  if (places[0]?.[0] !== lines.length + 1) throw { message: hint + " — " + message };
  throw { message, place: [lines.length, new TextEncoder().encode(lines[lines.length - 1]).length + 1] };
}
