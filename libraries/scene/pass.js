import { createTexture, light, readBuffer } from "@gemma/core";

const { card } = globalThis[Symbol.for("gemma.media")], connect = globalThis[Symbol.for("gemma.connect")];
const [DONE, LOST, KIND, HELD] = [0, 1, 2, 3], HARDWARE = 1;
const MB = 1 << 20, ahead = 2;
const signals = new Int32Array(new SharedArrayBuffer(16)), note = new Uint8Array(new SharedArrayBuffer(4096));
export const budget = { card: 2048 * MB, get taken() { return Atomics.load(signals, HELD) * MB; } };
const pictures = new WeakMap(), programs = new Map(), held = new Map();
let worker, serial = 0, used = 0, sent = 0, losses = 0, room = Infinity, restless = false, idle, batch = empty();

const kinds = { 1: "f32", 2: "vec2f", 3: "vec3f", 4: "vec4f" };
const gray = format => format === "r8" || format === "r32f";
const samplesOf = handle => readBuffer(handle, handle.texture.format);
const bytesOf = handle => {
  const { buffer, byteOffset, byteLength } = samplesOf(handle);
  return new Uint8Array(buffer, byteOffset, byteLength);
};
const listOf = value => typeof value === "number" ? [value] : Array.from(value);

function pack(settings) {
  const fields = [], numbers = [];
  for (const [name, value] of Object.entries(settings)) {
    const rows = Array.isArray(value?.[0]) ? value : null, slots = (rows ?? [value]).map(listOf);
    for (const slot of slots) {
      if (!kinds[slot.length] || !slot.every(Number.isFinite)) throw TypeError(`Expected one to four finite numbers in ${name}`);
      numbers.push(...slot, ...Array(4 - slot.length).fill(0));
    }
    fields.push(rows ? `${name}: array<vec4f, ${rows.length}>` : `@size(16) ${name}: ${kinds[slots[0].length]}`);
  }
  return { fields, numbers: Float32Array.from(numbers.length ? numbers : [0, 0, 0, 0]) };
}

const full = `@vertex fn passCorner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}`;
const solid = `struct PassPoint {
  @builtin(position) at: vec4f, @location(0) position: vec3f, @location(1) color: vec3f,
  @location(2) normal: vec3f, @location(3) uv: vec2f, @location(4) @interpolate(flat) face: u32,
}
var<private> meshUV: vec2f;
var<private> faceID: u32;
var<private> meshNormal: vec3f;
@vertex fn passCorner(@location(0) position: vec3f, @location(1) color: vec3f,
    @location(2) normal: vec3f, @location(3) uv: vec2f, @location(4) face: f32) -> PassPoint {
  meshUV = uv;
  faceID = u32(face);
  meshNormal = normal;
  return PassPoint(place(position), position, color, normal, uv, faceID);
}`;

function program(code, fields, count, mesh, initialize = "") {
  return `${code}
${light.wgsl}
struct PassSettings { ${(fields.length ? fields : ["none: vec4f"]).join(", ")} }
@group(0) @binding(0) var<uniform> settings: PassSettings;
@group(0) @binding(1) var smoothly: sampler;
${Array.from({ length: count }, (_, i) => `@group(0) @binding(${i + 2}) var image${i}: texture_2d<f32>;`).join("\n")}
${mesh ? solid : full}
@fragment fn passPixel(${mesh ? "p: PassPoint" : "@builtin(position) at: vec4f"}) -> @location(0) vec4f {
  ${mesh ? "meshUV = p.uv; faceID = p.face; meshNormal = p.normal;" : ""}
  ${initialize}return draw(${mesh ? "p.at.xy, p.position, p.color" : "at.xy"});
}`;
}

const corners = new WeakMap();
function interleave(mesh) {
  if (!corners.has(mesh)) {
    const position = readBuffer(mesh, "position"), count = position.length / 3;
    const data = new Float32Array(new SharedArrayBuffer(48 * count));
    const copy = (key, offset, width, fallback) => {
      const stride = mesh.mesh[key] === "number" ? 1 : mesh.mesh[key]?.length;
      const column = stride >= width ? key === "position" ? position : readBuffer(mesh, key) : null;
      for (let i = 0; i < count; i++) for (let k = 0; k < width; k++)
        data[12 * i + offset + k] = column ? column[stride * i + k] : fallback[k];
    };
    copy("position", 0, 3);
    copy("color", 3, 3, [1, 1, 1]);
    copy("normal", 6, 3, [0, 0, 1]);
    copy("uv", 9, 2, [0, 0]);
    copy("face", 11, 1, [0]);
    corners.set(mesh, { id: ++serial, data });
  }
  return corners.get(mesh);
}

function empty() {
  return { drop: new Map(), spills: [], uploads: [], jobs: [], reads: [] };
}

const stride = format => ({ rgba16f: 8, r8: 1 })[format] ?? 4;
const weigh = ({ width, height, format }) => stride(format) * width * height;
const again = picture => !picture || !!(picture.recipe || picture.sampled || picture.stored);

function start() {
  if (worker || Atomics.load(signals, KIND) < 0) return;
  try {
    const url = new URL("./pass-worker.js", import.meta.url);
    worker = connect ? connect(url) : new Worker(url);
    worker.postMessage({ signals, note, card: budget.card, light: light.edges });
    worker.unref();
  } catch (error) {
    new TextEncoder().encodeInto("This picture needs WebGPU. " + error.message, note);
    Atomics.store(signals, KIND, -1);
  }
}

function adapter() {
  start();
  return card.wait(signals, KIND, 0);
}

function local({ cpu, reference }) {
  if (!cpu) return false;
  const kind = adapter();
  return kind < 0 || kind !== HARDWARE && !!reference;
}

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

function finish(slot) {
  try {
    return card.answer(slot);
  } catch (error) {
    for (const program of programs.values()) if (program.id === error.program) program.error = error.message;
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
  worker?.postMessage({ drop: [...drop.keys()], spills, uploads, jobs, reads },
    uploads.flatMap(({ data }) => data ? [data.buffer] : []));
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

const actual = picture => picture.reference && adapter() !== HARDWARE ? picture.reference : picture;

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
  const { id, recipe, handle, stored, lost } = actual(picture);
  if (loads.has(id) || stored || lost || find(id)) return;
  loads.set(id, recipe ? null : bytesOf(handle));
  if (!recipe) return;
  if (recipe.program.error) throw recipe.program.error;
  if (recipe.mesh) interleave(recipe.mesh);
  for (const image of recipe.images) if (image) load(pictureOf(image), loads);
}

function plan(picture) {
  resync();
  const jobs = [], uploads = [], uses = new Map(), loads = new Map();
  let fresh = 0;
  load(picture, loads);
  function add(id, item) {
    uses.set(id, item);
    fresh += item.size;
  }
  function visit(picture) {
    picture = actual(picture);
    const { id, texture, recipe, handle, stored } = picture, { width, height, format } = texture;
    if (uses.has(id)) return id;
    const known = find(id);
    if (known) uses.set(id, known);
    else if (picture.lost) return null;
    else if (!recipe) {
      if (batch.spills.some(spill => spill.id === id)) flush();
      uploads.push({ id, width, height, format, ...(stored ? { slot: stored } : { data: loads.get(id) ?? bytesOf(handle) }) });
      add(id, { handle, picture, size: weigh(texture), sure: true });
    } else {
      const { images, mesh, program, job, made } = recipe;
      const inputs = images.map(image => image ? visit(pictureOf(image)) : null);
      const sure = program.good && inputs.every(id => id === null || uses.get(id).sure);
      let corners;
      if (mesh) {
        const { id, data } = interleave(mesh), known = find(id) ?? uses.get(id);
        corners = { id, count: data.length / 12, data: known ? null : data };
        if (known) uses.set(id, known);
        else add(id, { handle: mesh, size: data.byteLength, sure: true });
      }
      for (const picture of made) add(picture.id, { handle: picture.handle, picture, size: weigh(picture.texture), program, sure });
      jobs.push({ ...job, inputs, corners });
    }
    return id;
  }
  const id = visit(picture);
  if (id === null) throw card.trouble("gone");
  return { id, jobs, uploads, uses, fresh };
}

function commit({ jobs, uploads, uses, fresh }) {
  const limit = budget.card * 7 / 8 - fresh;
  if (used > limit) clear(limit, uses);
  for (const [id, item] of uses) {
    if (!held.delete(id)) used += item.size;
    held.set(id, item);
  }
  batch.uploads.push(...uploads);
  batch.jobs.push(...jobs);
  if (fresh) restless = true;
}

function trust({ uses }) {
  for (const item of uses.values()) {
    item.sure = true;
    if (item.program) item.program.good = true;
  }
}

function forget({ recipe }) {
  if (!recipe) return;
  for (const { id } of recipe.made) {
    const item = held.get(id);
    if (item && again(item.picture)) release(id, item);
  }
  for (const image of recipe.images) if (image) forget(pictureOf(image));
}

const desk = Object.freeze({
  flush,
  get restless() { return restless; },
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
  constructor(texture, id = ++serial) {
    this.id = id;
    this.texture = texture;
  }
  get desk() { return desk; }
  get bytes() { return (this.stored?.data.length ?? 0) + (this.slot?.data.length ?? 0); }
  get sources() {
    const { images = [], mesh } = this.recipe ?? {};
    return [...images, mesh].filter(Boolean);
  }
  ask(work, { width, height, format }, bytes) {
    if (Atomics.load(signals, KIND) < 0) throw card.words(note);
    const slot = slotOf(bytes);
    batch.reads.push({ id: work.id, slot, width, height, format });
    return slot;
  }
  fetch(format) {
    if (this.slot?.format === format) return;
    const work = plan(this), view = { ...this.texture, format };
    commit(work);
    this.slot = Object.assign(this.ask(work, view, weigh(view)), { format, sent: false });
  }
  send() {
    if (local(this)) return false;
    this.fetch(this.texture.format);
    this.slot.sent = true;
    return this.slot;
  }
  read(format) {
    const own = format === this.texture.format;
    for (let tries = 0; !local(this); tries++) {
      this.fetch(format);
      flush();
      const { slot } = this;
      try {
        if (finish(slot)) {
          if (!slot.sent) idle = slot;
          return own ? this.taken(slot.data) : slot.data;
        }
        if (tries) throw card.trouble("gone");
        resync();
      } catch (error) {
        if (Atomics.load(slot.cells, 0)) forget(this);
        throw error;
      } finally {
        if (Atomics.load(slot.cells, 0)) this.slot = undefined;
      }
    }
    return own ? this.taken(this.cpu()) : undefined;
  }
  taken(samples) {
    this.recipe = this.cpu = undefined;
    this.sampled = true;
    return samples;
  }
  keep() {
    if (!this.recipe) return true;
    if (local(this)) return false;
    const work = plan(this);
    commit(work);
    if (work.uses.values().some(item => !item.sure)) {
      const slot = this.ask(work, this.texture, 0);
      flush();
      try {
        if (!finish(slot)) throw card.trouble("gone");
      } catch (error) {
        forget(this);
        throw error;
      }
      trust(work);
    }
    this.recipe = this.cpu = undefined;
    restless = true;
    return true;
  }
  glance(width, height, wait) {
    start();
    const kind = wait ? adapter() : Atomics.load(signals, KIND);
    if (!wait && (!kind || sent - Atomics.load(signals, DONE) >= ahead)) return;
    if (local(this)) return false;
    const work = plan(this), format = this.texture.format === "r32f" ? "r32f" : "rgba8";
    commit(work);
    const view = { width, height, format }, slot = this.ask(work, view, weigh(view));
    return { take: wait => this.take(work, view, slot, wait) };
  }
  take(work, view, slot, wait) {
    if (wait) flush();
    else if (!Atomics.load(slot.cells, 0)) return;
    try {
      if (!finish(slot)) return null;
    } catch (error) {
      forget(this);
      throw error;
    }
    trust(work);
    const { buffer, byteOffset, length } = slot.data;
    return { ...view, data: view.format === "r32f" ? new Float32Array(buffer, byteOffset, length / 4) : slot.data };
  }
}

function pictureOf(handle) {
  if (!pictures.has(handle)) pictures.set(handle, Object.assign(new Picture(handle.texture), { handle, sampled: true }));
  return pictures.get(handle);
}

function programOf(job, mesh, targets) {
  const { code, entry, buffers, mipmaps } = job;
  const key = [entry, buffers?.length, mipmaps, !!mesh, targets.map(({ format }) => format), code].join("\n");
  let program = programs.get(key);
  if (program) programs.delete(key);
  else {
    if (programs.size === 256) programs.delete(programs.keys().next().value);
    program = { id: ++serial, good: false, error: null };
  }
  programs.set(key, program);
  return program;
}

function outputs(width, height, job, images, mesh, formats, fallback, previews = {}) {
  if (![width, height].every(n => Number.isInteger(n) && n > 0 && n <= 8192))
    throw `A picture can have 1 to 8192 pixels a side, not ${width} × ${height}.`;
  const targets = Object.entries(formats).map(([name, format]) => {
    if (!["rgba8", "r32f", "rgba16f"].includes(format)) throw TypeError("Unexpected target format " + format);
    return { id: ++serial, name, format };
  });
  const program = programOf(job, mesh, targets);
  const made = [], recipe = { images, mesh, program, made, job: { ...job, width, height, targets, program: program.id } };
  let drawn;
  start();
  return Object.fromEntries(targets.map(({ id, name, format }) => {
    const texture = { width, height, format }, picture = Object.assign(new Picture(texture, id), { recipe });
    if (fallback) picture.cpu = () => {
      drawn ??= fallback.draw();
      return samplesOf(drawn[name]);
    };
    if (fallback?.names.includes(name)) picture.reference = Object.assign(new Picture(texture), { sampled: true });
    const handle = createTexture(texture, picture, previews[name]);
    picture.handle = handle;
    if (picture.reference) picture.reference.handle = handle;
    pictures.set(handle, picture);
    made.push(picture);
    return [name, handle];
  }));
}

export function compute({ width, height, code, buffers = [], targets, images = [], entry = "main", mipmaps = false, fallback, previews }) {
  if (!Object.keys(targets).length) throw TypeError("Expected at least one compute target");
  return outputs(width, height, { code, entry, buffers, mipmaps }, images.slice(), null, targets, fallback, previews);
}

const levels = new WeakMap(), leveling = `${light.wgsl}
@group(0) @binding(0) var levels: texture_storage_2d<r32float, write>;
@group(0) @binding(1) var picture: texture_2d<f32>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(levels))) { return; }
  textureStore(levels, id.xy, vec4f(brightnessOf(textureLoad(picture, id.xy, 0))));
}`;
export function levelsOf(picture) {
  if (!picture || gray(picture.texture.format)) return picture;
  const { width, height } = picture.texture;
  if (!levels.has(picture)) levels.set(picture, compute({ width, height, code: leveling, images: [picture], targets: { levels: "r32f" } }).levels);
  return levels.get(picture);
}

export function passSuffix(settings, count, mesh = false) {
  return program("", pack(settings).fields, count, mesh);
}

export function pass({ width, height, code, settings = {}, images = [], mesh = null, initialize = "", implicitImages = images.length, deep = false }) {
  const { fields, numbers } = pack(settings);
  const shader = "diagnostic(off, derivative_uniformity);\n" + program(code, fields, implicitImages, mesh, initialize);
  const fine = deep || images.some(image => image && !image.texture.format.endsWith("8"));
  return outputs(width, height, { code: shader, numbers }, images.slice(), mesh, { image: fine ? "rgba16f" : "rgba8" }).image;
}
