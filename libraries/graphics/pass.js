import { createTexture, light } from "@gemma/core";
import { corner } from "./corner.js";

const { card, columnOf, lateMesh } = globalThis[Symbol.for("gemma.media")], connect = globalThis[Symbol.for("gemma.connect")];
const [DONE, LOST, KIND, HELD, WAITS, ROOM, SIDE] = [0, 1, 2, 3, 4, 5, 6];
const MB = 1 << 20, ahead = 2, portion = 16 * MB;
export const most = 32768;
const signals = new Int32Array(new SharedArrayBuffer(28)), note = new Uint8Array(new SharedArrayBuffer(4096));
export const budget = { card: 2048 * MB, get taken() { return Atomics.load(signals, HELD) * MB; } };
export const { drawn, goOn } = card;
export { columnOf, lateMesh };
const pictures = new WeakMap(), columns = new WeakMap(), programs = new Map(), held = new Map();
let worker, serial = 0, used = 0, sent = 0, losses = 0, room = Infinity, restless = false, idle, trials = [], batch = empty(), owed = { batch: null, before: new Set(), now: new Set() };

const kinds = { 1: "f32", 2: "vec2f", 3: "vec3f", 4: "vec4f" };
export const holdsNumbers = format => format.endsWith("32f");
const gray = format => format === "r8" || format === "r32f";
const bytesOf = handle => {
  const { buffer, byteOffset, byteLength } = columnOf(handle, handle.texture.format);
  return new Uint8Array(buffer, byteOffset, byteLength);
};

export function pack(settings) {
  const fields = [], numbers = [];
  for (const [name, value] of Object.entries(settings)) {
    const slot = typeof value === "number" ? [value] : Array.from(value);
    if (!kinds[slot.length] || !slot.every(Number.isFinite)) throw TypeError(`Expected one to four finite numbers in ${name}`);
    numbers.push(...slot, ...Array(4 - slot.length).fill(0));
    fields.push(`@size(16) ${name}: ${kinds[slot.length]}`);
  }
  if (!fields.length) return { fields: "none: vec4f", numbers: new Float32Array(4) };
  return { fields: fields.join(", "), numbers: Float32Array.from(numbers) };
}

export const whole = value => `vec4f(clamp(${value}.rgb, vec3f(-65504), vec3f(65504)), saturate(${value}.a))`;

function program(code, fields, initialize, more, net, format) {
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

const capacity = () => Math.min(budget.card, (Atomics.load(signals, ROOM) || Infinity) * MB) * 7 / 8;
const roomy = bytes => 2 ** Math.ceil(Math.log2(Math.max(256, bytes)));

function columnFor(data) {
  if (data instanceof Column) return data;
  if (!columns.has(data)) columns.set(data, { id: ++serial, size: roomy(data.byteLength) });
  return columns.get(data);
}

function empty() {
  return { drop: new Map(), spills: [], uploads: [], jobs: [], reads: [] };
}

const stride = format => ({ rgba16f: 8, rg32f: 8, r8: 1, nv12: 1.5 })[format] ?? 4;
const weigh = ({ width, height, layers = 1, format, length }) => width ? stride(format) * width * height * layers : 4 * length;
const needsOf = ({ images, tables }) => [...images.filter(Boolean).map(pictureOf), ...tables.filter(data => data instanceof Column)];
const again = picture => !picture || !!(picture.recipe || picture.sampled || picture.stored);

function start() {
  if (worker || Atomics.load(signals, KIND) < 0) return;
  try {
    const url = new URL("./pass-worker.js", import.meta.url);
    worker = connect(url);
    worker.postMessage({ signals, note, card: budget.card });
    worker.unref();
  } catch (error) {
    new TextEncoder().encodeInto("This picture needs WebGPU. " + error.message, note);
    Atomics.store(signals, KIND, -1);
  }
}

function opened(signal) {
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
  for (const { picture } of held.values()) if (!again(picture)) picture.lost = true;
  for (const { slot } of [...batch.spills, ...batch.reads]) Atomics.store(slot.cells, 0, -4);
  held.clear();
  used = 0;
  batch = empty();
}

function slotOf(bytes) {
  if (idle?.data.length === bytes) {
    const slot = idle;
    idle = undefined;
    slot.cells.fill(0);
    return slot;
  }
  const shared = new SharedArrayBuffer(4112 + bytes);
  return { cells: new Int32Array(shared, 0, 4), note: new Uint8Array(shared, 16, 4096), data: new Uint8Array(shared, 4112) };
}

const isDone = ({ cells }) => Atomics.load(cells, 0) !== 0;

function finish(slot, picture) {
  try {
    return card.answer(slot);
  } catch (error) {
    if (!isDone(slot)) throw error;
    const [, wrong, id] = slot.cells;
    for (const program of programs.values()) if (program.id === wrong) program.error = error.message;
    error.by = forget(picture, id);
    throw error;
  }
}

function flush() {
  const { drop, spills, uploads, jobs, reads } = batch;
  if (!drop.size && ![spills, uploads, jobs, reads].some(list => list.length)) return false;
  start();
  try {
    for (let done = Atomics.load(signals, DONE); sent - done > ahead;) done = card.wait(signals, DONE, done);
  } catch {}
  batch = empty();
  worker?.postMessage({ drop: [...drop.keys()], spills, uploads, jobs, reads, patient: card.patient });
  sent++;
  return true;
}

function release(id, item) {
  held.delete(id);
  used -= item.size;
  batch.drop.set(id, item);
}

function spill(id, { picture, size }) {
  if (size > room) throw card.trouble("full");
  room -= size;
  picture.stored = slotOf(size);
  batch.spills.push({ id, slot: picture.stored });
  held.delete(id);
  used -= size;
}

function clear(limit, uses) {
  flush();
  for (const easy of [true, false]) for (const [id, item] of held) {
    if (used <= limit) return;
    if (!uses.has(id) && again(item.picture) === easy) (easy ? release : spill)(id, item);
  }
}

function find(id) {
  const item = batch.drop.get(id);
  if (item) {
    batch.drop.delete(id);
    held.set(id, item);
    used += item.size;
    restless = true;
  }
  return held.get(id);
}

function load(picture, loads) {
  const { id, recipe, handle, stored, lost } = picture;
  if (loads.has(id) || stored || lost || find(id)) return;
  loads.set(id, recipe ? null : handle.samples ?? bytesOf(handle));
  if (!recipe) return;
  if (recipe.program.error) throw { message: recipe.program.error, by: recipe.by };
  for (const need of needsOf(recipe)) load(need, loads);
}

function plan(picture) {
  resync();
  const jobs = [], uploads = [], uses = new Map(), loads = new Map(), over = [];
  let fresh = 0;
  load(picture, loads);
  function add(id, item) {
    uses.set(id, item);
    fresh += item.size;
  }
  function visit(picture) {
    const { id, shape, size, recipe, handle, stored } = picture;
    if (uses.has(id)) return id;
    const known = find(id);
    if (known) uses.set(id, known);
    else if (picture.lost) return null;
    else if (!recipe) {
      if (batch.spills.some(spill => spill.id === id)) flush();
      uploads.push({ id, ...shape, ...(stored ? { slot: stored } : { data: loads.get(id) ?? handle.samples ?? bytesOf(handle) }) });
      add(id, { handle, picture, size, sure: true });
    } else {
      const { images, tables, program, job, made } = recipe, past = recipe.past && pictureOf(recipe.past).id, taken = past && !uses.has(past) && !over.includes(past) && !!find(past);
      const inputs = images.map(image => image ? visit(pictureOf(image)) : null);
      const needs = tables.filter(data => data instanceof Column).map(visit);
      if (needs.includes(null)) throw card.trouble("gone");
      const sure = program.good && [...inputs, ...needs].every(id => id === null || uses.get(id).sure);
      for (const data of tables) if (!(data instanceof Column)) {
        const { id, size } = columnFor(data), known = uses.get(id) ?? find(id);
        if (known) uses.set(id, known);
        else {
          uploads.push({ id, data });
          add(id, { handle: data, size, sure: true });
        }
      }
      for (const picture of made) add(picture.id, { handle: picture.handle, picture, size: picture.size, program, sure });
      if (taken) over.push(past);
      jobs.push({ ...job, inputs, needs, past: taken ? past : null });
    }
    return id;
  }
  const id = visit(picture);
  if (id === null) throw card.trouble("gone");
  return { id, jobs, uploads, uses, over, fresh };
}

function lighten({ id, jobs, uploads, uses }) {
  const seen = new Set([id]), gone = new Set(), own = new Set([...uploads, ...jobs.flatMap(({ targets }) => targets)].map(({ id }) => id));
  for (const job of jobs.toReversed()) {
    const last = new Set([...job.targets.map(({ id }) => id), ...job.inputs, ...job.needs]).difference(seen);
    job.drop = [...last].filter(id => own.has(id) && again(uses.get(id).picture));
    last.forEach(id => seen.add(id));
    job.drop.forEach(id => gone.add(id));
  }
  return gone;
}

function commit(work) {
  const { jobs, uploads, uses, over, fresh } = work;
  for (const id of over) {
    used -= held.get(id).size;
    held.delete(id);
  }
  const limit = capacity() - fresh;
  if (used > limit) clear(limit, uses);
  const gone = used > limit && used + fresh > (opened(ROOM) * MB / 2 || budget.card) ? lighten(work) : null;
  for (const [id, item] of uses) {
    if (gone?.has(id)) continue;
    if (!held.delete(id)) used += item.size;
    held.set(id, item);
  }
  batch.uploads.push(...uploads);
  batch.jobs.push(...jobs);
  if (fresh) restless = true;
  if (gone) flush();
}

function trust({ uses }) {
  for (const item of uses.values()) {
    item.sure = true;
    if (item.program) item.program.good = true;
  }
}

function learn() {
  trials = trials.filter(({ slot, work, picture }) => {
    if (!isDone(slot)) return true;
    try { if (finish(slot, picture)) trust(work); } catch {}
    return false;
  });
}

function forget(picture, id) {
  const met = new Map();
  let by;
  const spoiled = thing => {
    if (met.has(thing)) return met.get(thing);
    const { images = [], tables = [], made = [thing], by: maker } = thing.recipe ?? {}, own = made.some(part => part.id === id);
    const bad = [...images.filter(Boolean).map(pictureOf), ...tables.map(columnFor)].filter(spoiled);
    if (own || bad.some(({ id: source, recipe }) => source === id && !recipe)) by ??= maker;
    met.set(thing, !id || own || bad.length > 0);
    return met.get(thing);
  };
  spoiled(picture);
  const gone = [...met].flatMap(([{ id, recipe }, bad]) => bad ? recipe?.made.map(({ id }) => id) ?? [id] : []).filter(id => held.has(id) && again(held.get(id).picture));
  if (gone.length) flush();
  for (const id of gone) {
    release(id, held.get(id));
    batch.drop.set(id, null);
  }
  return by;
}

const desk = Object.freeze({
  flush,
  renew() { worker?.postMessage({ renew: true }); },
  get restless() { return restless; },
  get waiting() { return Atomics.load(signals, WAITS) > 0; },
  get leaving() { return [batch.uploads, batch.jobs, batch.reads].some(list => list.length > 0); },
  tend(alive, free) {
    resync();
    const posted = flush();
    room = free;
    restless = false;
    for (const [id, item] of held) if (!alive.has(item.handle)) release(id, item);
    if (!posted) flush();
  },
});

class Picture {
  constructor(shape, id = ++serial) {
    this.id = id;
    this.shape = shape;
    this.size = shape.width ? weigh(shape) : roomy(weigh(shape));
  }
  get desk() { return desk; }
  get bytes() { return (this.stored?.data.length ?? 0) + (this.slot?.data.length ?? 0); }
  get sources() {
    const { images = [], tables = [] } = this.recipe ?? {};
    return [...images.flatMap(image => [image, pictures.get(image)?.recipe?.past]).filter(Boolean), ...tables.filter(data => !data.brief)];
  }
  get films() {
    const { width, height } = this.shape;
    return Math.min(width, height) > 1 && 1.5 * height <= widest();
  }
  ask(work, view, bytes, to) {
    if (Atomics.load(signals, KIND) < 0) throw card.words(note);
    const slot = to ? { ...slotOf(0), place: to.place(bytes) } : slotOf(bytes);
    batch.reads.push({ id: work.id, slot, ...view });
    return slot;
  }
  fetch(format) {
    if (this.slot && this.slot.format === format) return;
    const { width, height } = this.shape, even = format === "nv12" && { width: width & ~1, height: height & ~1 };
    const work = plan(this), view = { ...this.shape, format, ...even };
    commit(work);
    this.slot = Object.assign(this.ask(work, view, weigh(view)), { format, sent: false });
  }
  send() {
    this.fetch(this.shape.format);
    this.slot.sent = true;
    return this.slot;
  }
  read(format) {
    for (let tries = 0; ; tries++) {
      this.fetch(format);
      if (!isDone(this.slot)) flush();
      const { slot } = this;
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
  taken() {
    this.recipe = undefined;
    this.sampled = true;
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
  glance(width, height, wait, to) {
    start();
    if (!wait && (!Atomics.load(signals, KIND) || !desk.leaving && sent - Atomics.load(signals, DONE) >= ahead)) return;
    const work = plan(this), format = to?.format ?? (holdsNumbers(this.shape.format) ? this.shape.format : "rgba8");
    commit(work);
    const view = { width, height, format }, slot = this.ask(work, view, weigh(view), to);
    return { place: slot.place, done: () => isDone(slot), take: wait => this.take(work, view, slot, wait) };
  }
  take(work, view, slot, wait) {
    if (wait) flush();
    else if (!isDone(slot)) return;
    if (!finish(slot, this)) return null;
    trust(work);
    if (slot.place) return { ...view, data: slot.place };
    const { buffer, byteOffset, length } = slot.data;
    return { ...view, data: holdsNumbers(view.format) ? new Float32Array(buffer, byteOffset, length / 4) : slot.data };
  }
}

class Column extends Picture {
  get handle() { return this; }
  get length() { return this.shape.length; }
  get byteLength() { return 4 * this.shape.length; }
  order() {
    if (!this.samples) this.fetch();
  }
  get isRead() {
    this.order();
    return !!this.samples || isDone(this.slot);
  }
  read() {
    return this.samples ?? (super.read(), this.samples);
  }
  taken({ buffer, byteOffset }) {
    super.taken();
    this.samples = new Float32Array(buffer, byteOffset, this.length);
  }
}

export function pictureOf(handle) {
  if (!pictures.has(handle)) pictures.set(handle, Object.assign(new Picture(handle.texture), { handle, sampled: true }));
  return pictures.get(handle);
}

export function hang(handle, onto) {
  start();
  if (Atomics.load(signals, KIND) < 0) throw card.words(note);
  if (!Atomics.load(signals, KIND) || sent - Atomics.load(signals, DONE) >= ahead) return null;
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

export const isThere = handle => !!find(pictureOf(handle).id);

export function onTheirWay(handles) {
  resync();
  if (owed.batch !== batch) owed = { batch, before: owed.now, now: new Set() };
  const waits = new Set(), apart = [...new Set(handles)].filter(handle => {
    const { id, recipe, stored, lost } = pictureOf(handle);
    return !recipe && !stored && !lost && !find(id);
  });
  const whole = apart.reduce((sum, { texture }) => sum + weigh(texture), 0);
  if (apart.length < 2 || whole <= portion || used + whole > capacity()) return waits;
  if (owed.before.size && !apart.some(handle => owed.before.has(handle))) {
    owed.before.forEach(handle => owed.now.add(handle));
    return waits;
  }
  if (!card.goOn()) return waits;
  let left = sent - Atomics.load(signals, DONE) < ahead ? portion : 0;
  for (const handle of apart) {
    const size = weigh(handle.texture);
    if (left && (left === portion || size <= left)) {
      left = Math.max(0, left - size);
      commit(plan(pictureOf(handle)));
    } else {
      waits.add(handle);
      owed.now.add(handle);
    }
  }
  return waits;
}

export const order = (handle, format = handle.texture.format) => pictureOf(handle).fetch(format);

function programOf({ code, codes = [code], entry, buffers, groups, tables, mipmaps, smooth }, targets) {
  const key = [entry, buffers?.length, groups && tables.length, mipmaps, smooth, targets.map(({ format }) => format), ...codes].join("\n");
  let program = programs.get(key);
  if (program) programs.delete(key);
  else {
    if (programs.size === 256) programs.delete(programs.keys().next().value);
    program = { id: ++serial, good: false, error: null };
  }
  programs.set(key, program);
  return program;
}

const idOf = data => data && columnFor(data).id;
function recipeOf(job, images, tables, targets) {
  const program = programOf(job, targets);
  start();
  return { images, tables, program, made: [], by: card.maker, job: { ...job, targets, program: program.id } };
}

function outputs(width, height, job, images, tables, formats, previews = {}) {
  const limit = Atomics.load(signals, SIDE) || most;
  if (![width, height].every(n => Number.isInteger(n) && n > 0 && n <= limit)) throw `A picture can have 1 to ${limit} pixels a side, not ${width} × ${height}`;
  const targets = Object.entries(formats).map(([name, format]) => {
    if (!["rgba16f", "r32f", "rg32f", "depth32f"].includes(format)) throw TypeError("Unexpected target format " + format);
    return { id: ++serial, name, format };
  });
  const recipe = recipeOf({ ...job, width, height }, images, tables, targets);
  return Object.fromEntries(targets.map(({ id, name, format }) => {
    const texture = { width, height, format, ...(job.layers && { layers: job.layers }) }, picture = Object.assign(new Picture(texture, id), { recipe });
    picture.handle = format === "depth32f" ? Object.freeze({ texture }) : createTexture(texture, picture, previews[name]);
    pictures.set(picture.handle, picture);
    recipe.made.push(picture);
    return [name, picture.handle];
  }));
}

const none = new Float32Array(4);
export function computeColumns({ code, entry = "main", groups, numbers = none, tables = [], images = [], smooth = false, columns, brief = {} }) {
  const targets = Object.entries({ ...columns, ...brief }).map(([name, length]) => ({ id: ++serial, name, length }));
  if (![groups, ...targets.map(({ length }) => length)].every(n => Number.isInteger(n) && n > 0)) throw TypeError("Expected whole numbers above zero");
  const recipe = recipeOf({ code, entry, groups, numbers, tables: tables.map(idOf), smooth }, images.slice(), tables.slice(), targets);
  return Object.fromEntries(targets.map(({ id, name, length }) => {
    recipe.made.push(Object.assign(new Column({ length }, id), { recipe, brief: name in brief }));
    return [name, recipe.made.at(-1)];
  }));
}

export function compute({ width, height, code, buffers = [], targets, images = [], entry = "main", mipmaps = false, smooth = false, previews }) {
  if (!Object.keys(targets).length) throw TypeError("Expected at least one compute target");
  return outputs(width, height, { code, entry, buffers, mipmaps, smooth }, images.slice(), [], targets, previews);
}

export function draw({ width, height, targets, images = [], tables, parts, own = [], previews, past, ...job }) {
  const columns = [...parts.flatMap(part => [...part.columns, ...part.levels?.map(({ index }) => index) ?? [], part.spots, part.args, ...part.wires ?? []]).filter(Boolean), ...own.flatMap(({ lists }) => lists)];
  const made = outputs(width, height, {
    ...job, tables: tables.map(idOf), parts: parts.map(part => ({ ...part, columns: part.columns.map(idOf), levels: part.levels?.map(({ index, count }) => ({ index: idOf(index), count })), spots: idOf(part.spots), args: idOf(part.args), ...(part.wires && { wires: part.wires.map(idOf) }) })),
    own: own.map(item => ({ ...item, lists: item.lists.map(idOf) })),
  }, images, [...new Set([...tables, ...columns])], targets, previews);
  if (!past) return made;
  pictureOf(past).recipe.past = null;
  pictureOf(Object.values(made)[0]).recipe.past = past;
  return made;
}

const plain = { r8: "c.r", r32f: "c.r", rg32f: "length(c.xy)" };
export const alike = (a, b) => a.texture.width === b.texture.width && a.texture.height === b.texture.height;
export const toneOf = ({ texture: { format } }, colored = "paintedOf(c)") => plain[format] ?? colored;
const leveling = tone => `${light.wgsl}
@group(0) @binding(0) var levels: texture_storage_2d<r32float, write>;
@group(0) @binding(1) var picture: texture_2d<f32>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(levels))) { return; }
  let c = textureLoad(picture, id.xy, 0);
  textureStore(levels, id.xy, vec4f(${tone}));
}`;
function leveled(colored) {
  const levels = new WeakMap();
  return picture => {
    if (!picture || gray(picture.texture.format)) return picture;
    const { width, height } = picture.texture;
    if (!levels.has(picture)) levels.set(picture, compute({ width, height, code: leveling(toneOf(picture, colored)), images: [picture], targets: { levels: "r32f" } }).levels);
    return levels.get(picture);
  };
}
export const levelsOf = leveled("brightnessOf(c)");
export const paintedOf = leveled("paintedOf(c)");

export function shaderOf({ code, settings, initialize, also = {}, net, format = "rgba16f" }) {
  const { fields, numbers } = pack(settings);
  return { code: "diagnostic(off, derivative_uniformity);\n" + program(code, fields, initialize, also, net, format), numbers };
}

export function passes({ width, height, images, blocks = [], lists, corners = 3, ...options }) {
  const { also = {}, format = "rgba16f" } = options, formats = Object.entries(also).map(([name, { format }]) => [name, format]);
  return outputs(width, height, { ...shaderOf(options), corners, blocks, buffers: lists }, images.slice(), [], { image: format, ...Object.fromEntries(formats) });
}

export async function awaited(column) {
  if (!column.desk || column.isRead) return;
  flush();
  await Atomics.waitAsync(column.slot.cells, 0, 0).value;
}

export async function check(code, text, hint) {
  start();
  if (Atomics.load(signals, KIND) < 0) return;
  const slot = slotOf(0), { cells, note } = slot;
  worker.postMessage({ check: code, slot });
  await Atomics.waitAsync(cells, 0, 0).value;
  if (Atomics.load(cells, 0) !== -1) return;
  const words = card.words(note), message = /\berror: ([^\n]+)/.exec(words)?.[1] ?? words;
  const before = code.slice(0, code.indexOf(text)).split("\n").length - 1, lines = text.split("\n");
  const places = [...words.matchAll(/:(\d+):(\d+) (?:error|note): /g)].map(([, line, column]) => [line - before, Number(column)]);
  const place = places.find(([line]) => line > 0 && line <= lines.length);
  if (place) throw { message, place };
  if (places[0]?.[0] !== lines.length + 1) throw { message: hint + " — " + message };
  throw { message, place: [lines.length, new TextEncoder().encode(lines.at(-1)).length + 1] };
}
