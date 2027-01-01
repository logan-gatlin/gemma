import { whole } from "./syntax.ts";
import type { Format, Glance, Kind, Mesh, Picture, Points, Samples, Size, Table } from "@gemma/core";
import { light } from "@gemma/core/internal.ts";
import { columnOf } from "./internal.ts";
import { corner } from "./corner.ts";
import { foresee } from "./foresee.ts";
import { meshJob } from "./mesh-job.ts";
import type { Meshing } from "./mesh-worker.ts";
import { planOf, type Plan } from "./plan.ts";
import type { Ask, Canvas, Card, Filling, Job, Painting, Passing, Shape, Slot, Spill, Stored, Upload, Working } from "./pass-worker.ts";
import type { Place } from "./shared.ts";
import { BUFFERS, BUILDS, DONE, HELD, KIND, LONGEST, LOST, OWN, ROOM, SHARED, SIDE, signalled, WAITS } from "./signals.ts";

type Unseen = "depth32f" | "rgba8n";
export interface Inner { readonly texture: Size & { readonly format: Unseen; readonly layers?: number } }
type Raw = Float32Array | Uint32Array;
type Range = readonly [low: number, high: number];
export const unit: Range = [0, 1];
export type Data = Raw | Column;
type Handle = Picture | Inner | Column;
export type Outputs<T> = { readonly [K in keyof T]: T[K] extends Unseen ? Inner : Picture };
interface Trouble { readonly message: string; readonly passing?: string; by?: string }
export interface Built extends Pick<Mesh, "box" | "closed"> { readonly mesh: Table<Kind>; readonly vertices: number; readonly faces: readonly NonNullable<Mesh["faces"]>[number][] }
export interface Listed<T = unknown> { readonly points: { readonly [K in keyof T]: Kind<T[K]> }; readonly columns: { readonly [K in keyof T]: object }; readonly length: number }
export interface ColumnReader {
  columnOf(mesh: Mesh, name: string): Float32Array | Column;
  columnOf(points: Points, name: string): Float64Array | Column;
  columnOf(table: Mesh | Points, name: string): Float32Array | Float64Array | Column;
  columnOf<F extends Format>(picture: Picture, format: F): Samples[F];
}
interface Engine {
  lightLimit?(): NonNullable<Passing["limit"]>;
  readonly card: {
    readonly patient: boolean; readonly hurried: boolean; readonly strict: boolean; readonly maker: string | undefined; readonly drawn: { last?: unknown };
    opens(start: () => void): void;
    column(column: Column): void;
    isColumn(value: unknown): value is Column;
    wait(cells: Int32Array, cell: number, old: number, builds?: () => boolean): number;
    stand(cells: Int32Array, cell: number, old: number): Promise<void>;
    answer(slot: Slot, builds?: () => boolean): boolean;
    trouble(kind: "late" | "full" | "crowded" | "gone"): Trouble;
    words(note: Uint8Array): string;
    goOn(quietly?: boolean): boolean;
    needs(proof: object): void;
    wall(): number;
  };
  about(picture: Picture): { readonly texture: Size & { readonly format: Format } };
  about(mesh: Mesh): Built;
  about<T>(points: Points<T>): Listed<T>;
  about(value: unknown): object | undefined;
  lateMesh(attributes: Table<Kind>, columns: () => Table<Raw | Column>, vertices: number, options?: { readonly faces?: Mesh["faces"]; readonly box?: Mesh["box"]; readonly closed?: boolean; outlives?(): readonly object[]; preview?(mesh: Mesh): Picture | null }): Mesh;
  fromCard(texture: Size & { readonly format: Stored; readonly layers?: number }, picture: Sheet): Picture;
  lateTexture(size: Size, from: { readonly desk: typeof desk; readonly sources: readonly Picture[]; make(): Picture | Inner }): Picture;
  take<T>(kind: Kind<T>, value: unknown, path: string): T;
  fromRecord<T>(type: Kind<T>, given: unknown, path?: string): T;
  isPicture(value: unknown): boolean;
  pixelsAs<F extends Format>(given: Picture | Glance, format: F): Samples[F];
  known<T extends Handle>(handle: T): T | null;
  real<T extends Picture | Inner>(handle: T): T;
}
interface Program { readonly id: number; proven: number; error: string | null }
type Task = { readonly program: number; readonly once?: boolean } & (Painting & (Passing | Working | Meshing) | Filling);
interface Recipe { readonly images: readonly (Handle | null)[]; readonly tables: readonly Data[]; readonly program: Program; readonly made: Sheet[]; readonly by: string | undefined; readonly job: Task; past?: Handle | null; retain?: boolean }
interface Thing { readonly id: number; readonly size: number; readonly recipe?: Recipe }
interface Held { readonly handle: object; readonly picture?: Sheet; size: number; readonly program?: Program; sure: boolean }
interface Work { readonly id: number; readonly jobs: Job[]; readonly uploads: readonly Upload[]; readonly uses: Map<number, Held>; readonly over: readonly number[]; readonly smoothed: ReadonlySet<Sheet>; readonly opening: number }
interface View extends Size { readonly format: Stored }
interface Target { readonly format: Stored; place(bytes: number): Place }
type Asked = Slot & { readonly format: Stored | undefined; sent: boolean };
const { card, lightLimit, about, lateMesh, lateTexture, fromCard, fromRecord, take, isPicture: isTexture, known, pixelsAs, real }: Engine = Reflect.get(globalThis, Symbol.for("gemma.media")), connect: (url: URL) => Card = Reflect.get(globalThis, Symbol.for("gemma.connect"));
const MB = 1 << 20, ahead = 2, portion = 16 * MB;
export const most = 32768;
const signals = signalled(), note = new Uint8Array(new SharedArrayBuffer(4096));
export const budget = { card: 2048 * MB, get taken() { return Atomics.load(signals, HELD) * MB; } };
export const { drawn, goOn } = card;
export { about, fromRecord, lateMesh, pixelsAs, take };
const pictures = new WeakMap<object, Sheet>(), derived = new WeakMap<object, readonly Picture[]>(), columns = new WeakMap<Raw, Thing>(), programs = new Map<string, WeakRef<Program>>(), recent = new Set<Program>(), ended: number[] = [], held = new Map<number, Held>();
let worker: Card | undefined, serial = 0, used = 0, sent = 0, losses = 0, room = Infinity, restless = false, idle: Slot | undefined, trials: { readonly slot: Slot; readonly work: Work; readonly picture: Sheet }[] = [];
let batch = empty(), owed = { batch, before: new Set<Handle>(), now: new Set<Handle>() };

const isUnseen = (format: string | undefined): format is Unseen => format === "depth32f" || format === "rgba8n";
const isInner = (handle: Picture | Inner): handle is Inner => "texture" in handle && !isTexture(handle);
const textureOf = (handle: Picture | Inner) => isInner(handle) ? handle.texture : about(handle).texture;
export const isPicture = (value: unknown): value is Picture => isTexture(value) || pictures.has(value as object);
export const holdsNumbers = (format: string) => format.endsWith("32f");
const gray = (format: string) => format === "r8" || format === "r32f";
export const kindOf = (picture: Picture) => about(real(picture)).texture.format ?? "rgba8";
const bytesOf = (handle: Picture) => {
  const { buffer, byteOffset, byteLength } = columnOf(handle, kindOf(handle));
  return new Uint8Array(buffer, byteOffset, byteLength);
};

const checkedLight = (watch: boolean) => `${watch ? "@group(1) @binding(0) var<storage, read_write> gemmaLimit: atomic<u32>;" : ""}
fn gemmaWhole(c: vec4f) -> vec4f {
  ${watch ? "if (any(abs(c.rgb) > vec3f(65504))) { atomicStore(&gemmaLimit, 1u); }" : ""}
  return vec4f(clamp(c.rgb, vec3f(-65504), vec3f(65504)), saturate(c.a));
}`;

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

export const software = () => Atomics.load(signals, KIND) === 2;
export const building = () => Atomics.load(signals, KIND) >= 0 && Atomics.load(signals, BUILDS) > 0;
const builds = () => building() || Atomics.load(signals, KIND) >= 0 && trials.some(({ slot }) => !isDone(slot));

function start() {
  if (worker || Atomics.load(signals, KIND) < 0) return;
  try {
    const url = new URL("./pass-worker.ts", import.meta.url);
    worker = connect(url);
    Atomics.store(signals, BUILDS, 1);
    worker.postMessage({ signals, note, card: budget.card });
    worker.unref();
  } catch (error) {
    new TextEncoder().encodeInto("This picture needs WebGPU. " + (error as Error).message, note);
    Atomics.store(signals, KIND, -1);
  }
}
card.opens(start);

function opened(signal: number) {
  start();
  try {
    if (!Atomics.load(signals, KIND)) card.wait(signals, KIND, 0, builds);
  } catch (error) {
    if (card.strict && card.maker) throw error;
  }
  return Atomics.load(signals, signal);
}
export function fits(...lengths: readonly number[]) {
  const kind = opened(KIND), sizes = lengths.map(length => roomy(4 * length));
  if (!kind) throw card.trouble("late");
  return kind > 0 && Math.max(...sizes) <= Atomics.load(signals, LONGEST) * MB && sizes.reduce((sum, size) => sum + size) <= capacity();
}
const crowd = 10_000;
export const suits = (count: number, given: readonly (Float64Array | Column)[], ...made: readonly number[]) =>
  (count >= crowd || given.some(isColumn)) && fits(count, ...given.map(({ length }) => length), ...made);
export const widest = () => opened(SIDE) || most;
export const ownTextures = () => ({ most: opened(OWN) || Infinity, shared: Atomics.load(signals, SHARED) > 0 });
export async function awake() {
  start();
  if (!Atomics.load(signals, KIND)) await Atomics.waitAsync(signals, KIND, 0).value;
}

function resync() {
  const count = Atomics.load(signals, LOST);
  if (count === losses) return;
  losses = count;
  trials = [];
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
    return card.answer(slot, builds);
  } catch (error) {
    const trouble = error as Trouble, [, wrong, id] = slot.cells;
    if (trouble.passing === "late") throw error;
    for (const program of programs.values().map(known => known.deref())) if (program?.id === wrong) program.error = trouble.message;
    trouble.by = forget(picture, id);
    throw trouble;
  }
}

const stuck = () => builds() && sent - Atomics.load(signals, DONE) > ahead;

function calm() {
  if (card.hurried && stuck()) throw card.trouble("late");
}

function flush(uses?: ReadonlyMap<number, Held>, waits = true) {
  const { drop, spills, uploads, jobs, reads, mipmaps } = batch;
  if (![spills, uploads, jobs, reads].some(list => list.length) && (!drop.size && !ended.length || stuck())) return false;
  start();
  if (waits) try {
    for (let done = Atomics.load(signals, DONE); sent - done > ahead;) done = card.wait(signals, DONE, done, builds);
  } catch (error) {
    if (card.strict && card.maker) throw error;
  }
  batch = empty();
  worker?.postMessage({ drop: [...drop.keys()], spills, uploads, jobs, reads, mipmaps, last: endings(jobs, reads, uses), ended: ended.splice(0), patient: card.patient });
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
      const sure = program.proven === losses && [...inputs, ...needs].every(id => id === null || uses.get(id)?.sure);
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
  return { id, jobs, uploads, uses, over, smoothed, opening: losses };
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

function trust({ uses, opening }: Work) {
  if (opening !== losses) return;
  const proven = new Set(uses.values().flatMap(({ sure, picture }) => sure || !picture ? [] : [picture]));
  for (const { id, recipe } of proven) {
    const item = uses.get(id) ?? held.get(id), program = item?.program ?? recipe?.program;
    if (item?.sure) continue;
    if (item) item.sure = true;
    if (program) program.proven = losses;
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
  flush() {
    learn();
    flush(undefined, false);
  },
  renew() { worker?.postMessage({ renew: true }); },
  get restless() { return restless; },
  get waiting() { return Atomics.load(signals, WAITS) > 0; },
  get leaving() { return [batch.uploads, batch.jobs, batch.reads].some(list => list.length > 0); },
  get free(): boolean {
    start();
    return !!Atomics.load(signals, KIND) && (desk.leaving || sent - Atomics.load(signals, DONE) < ahead);
  },
  tend(alive: ReadonlySet<object>, free: number, waits: boolean) {
    resync();
    const posted = flush(undefined, waits);
    room = free;
    restless = false;
    for (const [id, item] of held) {
      const { job, images } = item.picture?.recipe ?? {}, lives = alive.has(item.handle) || job?.once && images?.every(image => !image || alive.has(image));
      if (!lives) release(id, item);
    }
    if (!posted) flush(undefined, waits);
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
  get stands() {
    const all = new Set<Sheet>([this]);
    for (const { id, recipe } of all) {
      if (!recipe || held.get(id)?.sure) continue;
      if (recipe.program.proven !== losses) return false;
      for (const need of needsOf(recipe)) all.add(need);
    }
    return true;
  }
  get films() {
    const { width = 0, height = 0 } = this.shape;
    return Math.min(width, height) > 1 && 1.5 * height <= widest();
  }
  ask(work: Work, view: Shape & { readonly onto?: Canvas; readonly once?: boolean; readonly purpose?: Ask["purpose"] }, bytes: number, to?: Target) {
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
    calm();
    const work = plan(this), view = this.viewAs(format);
    commit(work);
    return this.slot = Object.assign(this.ask(work, view, weigh(view)), { format, sent: false });
  }
  ready() { return isDone(this.fetch(this.shape.format)); }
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
    calm();
    const work = plan(this);
    commit(work);
    if (work.uses.values().some(item => !item.sure)) {
      const slot = this.ask(work, this.shape, 0);
      flush();
      try {
        if (!finish(slot, this)) throw card.trouble("gone");
      } catch (error) {
        if ((error as Trouble).passing === "late") trials.push({ slot, work, picture: this });
        throw error;
      }
      trust(work);
    }
    if (!this.recipe.retain) this.recipe = undefined;
    restless = true;
  }
  peek(width: number, height: number, format: Format, draw = false) {
    if (!held.has(this.id) || Atomics.load(signals, LOST) !== losses) return null;
    if (!desk.free) return;
    const shape = { width, height, format }, slot = slotOf(weigh(shape));
    batch.reads.push({ id: this.id, slot, ...shape, purpose: draw ? "draw" : undefined });
    flush(undefined, false);
    return () => !isDone(slot) ? undefined : card.answer(slot) ? slot.data : null;
  }
  glance(width: number, height: number, wait: boolean, to?: Target, purpose?: Ask["purpose"]) {
    if (!desk.free && !wait) return;
    const work = plan(this), { format: own = "rgba8" } = this.shape;
    const format = to?.format ?? (purpose === "draw" ? "bgra8" : holdsNumbers(own) || own === "r8" ? own : "rgba8");
    commit(work);
    const view = { width, height, format }, slot = this.ask(work, { ...view, once: true, purpose }, weigh(view), to);
    return { place: slot.place, cells: slot.cells, done: () => isDone(slot), take: (wait: boolean) => this.take(work, view, slot, wait) };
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
  readonly range?: Range;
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
  few(rows: readonly number[] | Float32Array<ArrayBuffer>, wide: number) {
    const selected = sifted(this, wide * rows.length, wide, [-widely, widely], rows instanceof Float32Array ? rows : Float32Array.from(rows));
    selected.recipe!.retain = true;
    return selected;
  }
  component(wide: number, at: number) {
    return sifted(this, this.length / wide, -wide, [-widely, widely], Float32Array.of(at));
  }
  within(range: Range) {
    return ranged(sifted(this, this.length, 0, range), range);
  }
}
export const ranged = (column: Column, range = unit) => Object.assign(column, { range });

const widely = 3.4028234663852886e38, sifting = `@group(0) @binding(0) var<uniform> settings: vec4f;
@group(0) @binding(1) var<storage, read> given: array<f32>;
@group(0) @binding(2) var<storage, read> rows: array<f32>;
@group(0) @binding(3) var<storage, read_write> made: array<f32>;
@compute @workgroup_size(256)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings.x)) { return; }
  let wide = max(1u, u32(settings.y));
  var at = i;
  if (settings.y > 0) { at = u32(rows[i / wide]) * wide + i % wide; }
  if (settings.y < 0) { at = i * u32(-settings.y) + u32(rows[0]); }
  let n = given[at];
  made[i] = clamp(select(0.0, n, (bitcast<u32>(n) & 0x7f800000u) != 0x7f800000u), settings.z, settings.w);
}`;
foresee(() => [sifting]);
const sifted = (column: Column, length: number, wide: number, [low, high]: Range, rows = none) => computeColumns({
  code: sifting, groups: Math.ceil(length / 256), numbers: Float32Array.of(length, wide, Math.max(low, -widely), Math.min(high, widely)), tables: [column, rows], columns: { made: length },
}).made;

export const isColumn = card.isColumn;

const lent = new WeakMap<Float64Array, Float32Array>();
export function floats(column: Float64Array | Column): Data {
  if (isColumn(column)) return column;
  let copy = lent.get(column);
  if (!copy) {
    lent.set(column, copy = new Float32Array(new SharedArrayBuffer(4 * column.length)));
    copy.set(column);
  }
  return copy;
}

export function pictureOf(handle: Handle) {
  if (handle instanceof Column) return handle;
  const own = real(handle);
  let picture = pictures.get(own);
  if (!picture) pictures.set(own, picture = Object.assign(new Sheet(textureOf(own)), { handle: own, sampled: true }));
  return picture;
}

function shapeOf(handle: Picture | Inner): Shape {
  const ready = known(handle);
  return ready ? textureOf(ready) : { ...textureOf(handle), format: derived.has(handle) ? "rgba16f" : "rgba8" };
}
export const roomOf = (picture: Picture) => weigh(shapeOf(picture));
export function later<T extends Picture | Inner>({ once, width, height }: Size & { readonly once?: boolean }, sources: readonly Picture[], make: () => T) {
  if (sources.every(source => known(source))) return make();
  const handle = lateTexture({ width, height }, { desk, sources, make });
  derived.set(handle, once ? sources : []);
  return handle as T;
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
  trials = [];
  flush();
  for (const [id, item] of held) if (again(item.picture)) release(id, item); else if (item.size <= room) spill(id, item);
  flush();
}

export const isThere = (handle: Handle) => !!known(handle) && !!find(pictureOf(handle).id);

function missing(handle: Handle): Handle[] {
  if (!known(handle)) return derived.get(handle)?.flatMap(missing) ?? [handle];
  const { id, recipe, stored, lost } = pictureOf(handle);
  if (stored || lost || find(id)) return [];
  if (!recipe) return [handle];
  return recipe.job.once ? recipe.images.flatMap(image => image ? missing(image) : []) : [];
}

const burdenOf = (handle: Handle) => handle instanceof Column || known(handle) ? pictureOf(handle) : new Sheet(shapeOf(handle));
export function onTheirWay<T extends Picture | Inner>(handles: readonly T[]) {
  resync();
  if (owed.batch !== batch) owed = { batch, before: owed.now, now: new Set() };
  const waits = new Set<T>(), lacks = [...new Set(handles)].map(handle => [handle, missing(handle)] as const), apart = new Map(lacks.flatMap(([, own]) => own).map(handle => [handle, burdenOf(handle)]));
  const whole = apart.values().reduce((sum, { weight }) => sum + weight, 0);
  if (apart.size < 2 || whole <= portion || used + whole > capacity() || apart.values().some(({ trips }) => trips > 2)) return waits;
  if (owed.before.size && !apart.keys().some(handle => owed.before.has(handle))) {
    owed.before.forEach(handle => owed.now.add(handle));
    return waits;
  }
  if (!card.goOn()) return waits;
  let left = sent - Atomics.load(signals, DONE) < ahead ? portion : 0;
  for (const [handle, { size }] of apart) {
    if (left && (left === portion || size <= left)) {
      left = Math.max(0, left - size);
      commit(plan(pictureOf(handle)));
      owed.now.delete(handle);
    } else owed.now.add(handle);
  }
  for (const [handle, own] of lacks) if (own.some(one => owed.now.has(one))) waits.add(handle);
  return waits;
}

export const order = (handle: Picture, format: Stored = kindOf(handle)) => pictureOf(handle).fetch(format);

const gone = new FinalizationRegistry<{ readonly key: string; readonly id: number }>(({ key, id }) => {
  ended.push(id);
  if (!programs.get(key)?.deref()) programs.delete(key);
});
function programOf(job: Plan, images: number) {
  const key = planOf(job, images);
  let program = programs.get(key)?.deref();
  if (!program) {
    programs.set(key, new WeakRef(program = { id: ++serial, proven: -1, error: null }));
    gone.register(program, { key, id: program.id });
  }
  recent.delete(program);
  const [oldest] = recent;
  if (recent.size === 128) recent.delete(oldest);
  recent.add(program);
  card.needs(program);
  return program;
}

const idOf = (data: Data) => columnFor(data).id;
type Bare<J> = J extends { readonly program: number } ? Omit<J, "program"> : never;
function recipeOf(job: Bare<Task>, images: Recipe["images"], tables: readonly Data[]): Recipe {
  const program = programOf(job, images.length), slots = Atomics.load(signals, SHARED), many = images.length + tables.length + ("buffers" in job ? job.buffers?.length ?? 0 : 0);
  if (slots > 0 && many > slots && !("parts" in job)) throw `This graphics card takes only ${slots} textures and lists at once, not ${many}.`;
  start();
  return { images, tables, program, made: [], by: card.maker, job: { ...job, program: program.id } };
}

function outputs<T extends Table<Stored>>(width: number, height: number, job: (Passing | Working | Meshing) & { readonly once?: boolean }, images: Recipe["images"], tables: readonly Data[], formats: T): Outputs<T> {
  const limit = Atomics.load(signals, SIDE) || most;
  if (![width, height].every(n => Number.isInteger(n) && n > 0 && n <= limit)) throw `A picture can have 1 to ${limit} pixels a side, not ${width} × ${height}`;
  const targets = Object.entries(formats).map(([name, format]) => {
    if (!["rgba16f", "r32f", "rg32f"].includes(format) && !isUnseen(format) && !(format === "rgba8" && "corners" in job)) throw TypeError("Unexpected target format " + format);
    return { id: ++serial, name, format };
  });
  const recipe = recipeOf({ ...job, width, height, targets }, images, tables), layers = "layers" in job ? job.layers : undefined;
  return Object.fromEntries(targets.map(({ id, name, format }) => {
    const texture = { width, height, format, ...(layers && { layers }) }, picture = Object.assign(new Sheet(texture, id), { recipe });
    picture.handle = isUnseen(format) ? Object.freeze({ texture: { ...texture, format } }) : fromCard(texture, picture);
    pictures.set(picture.handle, picture);
    recipe.made.push(picture);
    return [name, picture.handle];
  })) as Outputs<T>;
}

interface Columns<C extends string, B extends string> {
  readonly code: string; readonly entry?: string; readonly groups: number; readonly numbers?: Float32Array; readonly tables?: readonly Data[]; readonly images?: readonly (Picture | null)[]; readonly smooth?: boolean | "across";
  readonly columns?: Readonly<Record<C, number>>; readonly brief?: Readonly<Record<B, number>>; readonly split?: { readonly loads: Column; readonly most: number };
}
const none = new Float32Array(4);
export function computeColumns<C extends string = never, B extends string = never>({ code, entry = "main", groups, numbers = none, tables = [], images = [], smooth = false, columns, brief, split }: Columns<C, B>): Readonly<Record<C | B, Column>> {
  const targets = Object.entries<number>({ ...columns, ...brief }).map(([name, length]) => ({ id: ++serial, name, length }));
  if (![groups, ...targets.map(({ length }) => length)].every(n => Number.isInteger(n) && n > 0)) throw TypeError("Expected whole numbers above zero");
  const recipe = recipeOf({ code, entry, groups, numbers, tables: tables.map(idOf), smooth, targets, ...split && { split: { ...split, loads: idOf(split.loads) } } }, images.slice(), split ? [...tables, split.loads] : tables.slice());
  return Object.fromEntries(targets.map(({ id, name, length }) => {
    const column = new Column({ length }, id);
    card.column(column);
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
export function draw<const T extends Table<Stored>>({ width, height, targets, images = [], own = [], past, ...drawing }: Drawing<T>) {
  const { job, inputs } = meshJob({ ...drawing, own }, idOf);
  const made = outputs(width, height, job, images, inputs, targets);
  const old = past && pictureOf(past).recipe, [now] = Object.values<Picture | Inner>(made).map(handle => pictureOf(handle).recipe);
  if (old) old.past = null;
  if (past && now) now.past = past;
  return made;
}

const plain: Table<string> = { r8: "c.r", r32f: "c.r", rg32f: "length(c.xy)" };
export const alike = (a: Picture, b: Picture) => a.width === b.width && a.height === b.height;
export const toneOf = (picture: Picture, colored = "paintedOf(c)") => plain[kindOf(picture)] ?? colored;
export const tonesOf = (colored = "paintedOf(c)") => ["c.r", "length(c.xy)", colored];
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
    foresee(() => tonesOf(colored).slice(1).map(leveling));
    if (!picture) return picture;
    const { width, height } = picture;
    let made = levels.get(picture);
    if (!made) levels.set(picture, made = later(picture, [picture], () => gray(kindOf(picture)) ? picture
      : compute({ width, height, code: leveling(toneOf(picture, colored)), images: [picture], targets: { levels: "r32f" } }).levels));
    return made;
  }
  return level;
}
export const levelsOf = leveled("brightnessOf(c)");
export const paintedOf = leveled("paintedOf(c)");

export interface PixelShader {
  readonly code: string; readonly struct: string; readonly also?: Table<{ readonly format: Stored; readonly value: string }>;
  readonly net?: string; readonly format?: Stored;
}
export function shaderOf({ code, struct, also = {}, net, format = "rgba16f" }: PixelShader, watch = !!lightLimit) {
  const more = Object.values(also), answers = ["image", ...more.map((_, i) => "also" + i)];
  return `diagnostic(off, derivative_uniformity);
${code}
${light.wgsl}
${checkedLight(watch)}
${struct}
@group(0) @binding(0) var<uniform> gemmaSettings: GemmaSettings;
${net ?? corner}
struct GemmaAnswer { ${answers.map((name, i) => `@location(${i}) ${name}: vec4f`).join(", ")} }
@fragment fn gemmaPixel(@builtin(position) gemmaAt: vec4f${net ? ", @location(0) gemmaPart: vec2f" : ""}) -> GemmaAnswer {
  gemmaBegin();
  let gemmaDrawn = draw(gemmaAt.xy${net ? ", gemmaPart" : ""});
  return GemmaAnswer(${[holdsNumbers(format) ? "gemmaDrawn" : whole("gemmaDrawn"), ...more.map(({ value }) => value)].join(", ")});
}`;
}

export interface Passes extends Size, Pick<PixelShader, "also" | "format"> {
  code(watch: boolean): string;
  readonly numbers: Float32Array; readonly images: readonly (Picture | null)[]; readonly lists: readonly Float32Array[]; readonly corners?: number;
}
export function passes({ width, height, code, numbers, images, lists, also = {}, format = "rgba16f", corners = 3 }: Passes) {
  const limit = lightLimit && (lists.length < 8 || lists.length < opened(BUFFERS)) ? lightLimit() : undefined;
  const formats = Object.fromEntries(Object.entries(also).map(([name, { format }]) => [name, format]));
  return outputs<{ readonly image: Stored; readonly [name: string]: Stored }>(width, height, { code: code(!!limit), numbers, corners, buffers: lists, limit }, images.slice(), [], { image: format, ...formats }) as { readonly image: Picture; readonly [name: string]: Picture };
}

export async function awaited(column: Data) {
  if (!isColumn(column) || column.isRead || !column.slot) return;
  flush();
  await card.stand(column.slot.cells, 0, 0);
}

export function compile(code: string) {
  start();
  const slot = slotOf(0), { cells } = slot;
  if (Atomics.load(signals, KIND) >= 0) worker?.postMessage({ compile: code, slot });
  return (poll: boolean) => {
    const status = Atomics.load(signals, KIND) < 0 ? -4 : poll ? Atomics.load(cells, 0) : card.wait(cells, 0, 0, builds);
    if (!status) return "pending" as const;
    if (poll && status === -4) throw card.words(note) || "WebGPU could not compile the shader.";
    if (status !== -1) return null;
    const words = card.words(slot.note), places = [...words.matchAll(/:(\d+):(\d+) (?:error|note): /g)];
    return { message: /\berror: ([^\n]+)/.exec(words)?.[1] ?? words, places: places.map(([, line, column]) => [Number(line), Number(column)] as const) };
  };
}
