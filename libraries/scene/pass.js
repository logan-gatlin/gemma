import { createTexture, readBuffer } from "@gemma/core";

const connect = globalThis[Symbol.for("gemma.connect")];
const budget = 768 * 1024 * 1024, longest = connect ? 10_000 : 1500;
const flag = new Int32Array(new SharedArrayBuffer(8)), message = new Uint8Array(new SharedArrayBuffer(4096));
const recipes = new WeakMap(), resident = new Map();
let worker, fault, serial = 0, pixels, pending;
let software = false, short = false;

const kinds = { 1: "f32", 2: "vec2f", 3: "vec3f", 4: "vec4f" };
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
    const data = new Float32Array(12 * count);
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

function outputs(width, height, job, formats, fallback, previews = {}) {
  if (![width, height].every(n => Number.isInteger(n) && n > 0 && n <= 8192))
    throw RangeError(`Expected 1 to 8192 pixels, got ${width} × ${height}`);
  const targets = Object.entries(formats).map(([name, format]) => {
    if (!["rgba8", "r32f", "rgba16f"].includes(format)) throw TypeError("Unexpected target format " + format);
    return { id: ++serial, name, format };
  });
  const recipe = { ...job, width, height, targets };
  let cpu;
  return Object.fromEntries(targets.map(({ id, name, format }) => {
    const texture = { width, height, format };
    const output = { id, texture, recipe };
    const local = () => fallback && (fault || software && output.reference);
    let handle;
    if (fallback?.names.includes(name)) output.reference = { id: ++serial, texture };
    handle = createTexture(texture, () => {
      const samples = materialize();
      delete output.recipe;
      return samples;
    }, previews[name] && (full => {
      if (fault && fallback) return full;
      const view = previews[name](full);
      if (fallback && !worker && view !== full) {
        try { readBuffer(view); }
        catch { if (fault) return full; }
      }
      return view;
    }));
    output.handle = handle;
    if (output.reference) output.reference.handle = handle;
    function materialize() {
      if (!local()) {
        try {
          const samples = draw(output);
          if (samples) return samples;
        } catch (error) {
          if (!local()) throw error;
        }
      }
      cpu ??= fallback.draw();
      if (!cpu[name]) throw Error("Linear frames require WebGPU.");
      return readBuffer(cpu[name]);
    }
    recipes.set(handle, output);
    return [name, handle];
  }));
}

function inputOf(handle) {
  if (!recipes.has(handle)) recipes.set(handle, { id: ++serial, texture: handle.texture, handle });
  return recipes.get(handle);
}

const stride = format => format === "rgba16f" ? 8 : 4;
function plan(output) {
  const jobs = [], uploads = [], used = new Map();
  let hardware = false;
  function visit(output) {
    if (output.reference) {
      if (software) output = output.reference;
      else hardware = true;
    }
    const { id, texture: { width, height, format }, recipe, handle } = output;
    if (used.has(id)) return id;
    const bytes = stride(format) * width * height;
    if (resident.has(id)) {
      used.set(id, bytes);
    } else if (recipe) {
      const { images, mesh, ...job } = recipe;
      const inputs = images.map(image => image ? visit(inputOf(image)) : null);
      for (const target of job.targets) used.set(target.id, stride(target.format) * width * height);
      let corners;
      if (mesh) {
        const { id, data } = interleave(mesh);
        const upload = !resident.has(id) && !used.has(id);
        corners = { id, count: data.length / 12, data: upload ? data : null };
        used.set(id, data.byteLength);
      }
      jobs.push({ ...job, inputs, formats: images.map(image => image?.texture.format ?? "rgba8"), corners });
    } else {
      uploads.push({ id, width, height, format, data: readBuffer(handle) });
      used.set(id, bytes);
    }
    return id;
  }
  const read = visit(output);
  for (const [id, size] of used) {
    resident.delete(id);
    resident.set(id, size);
  }
  let sum = 0;
  for (const size of resident.values()) sum += size;
  const drop = [];
  for (const [id, size] of resident) {
    if (sum <= budget) break;
    if (used.has(id)) continue;
    drop.push(id);
    resident.delete(id);
    sum -= size;
  }
  return { jobs, uploads, drop, read, hardware };
}

function finish(limit) {
  if (Atomics.wait(flag, 0, 0, limit) === "timed-out") {
    Atomics.store(flag, 1, 1);
    if (!Atomics.load(flag, 0)) {
      worker.ref();
      throw Error("The GPU is still at work on this picture");
    }
  }
  worker.unref();
  pending = undefined;
  const status = Atomics.load(flag, 0);
  const again = status === -5 && !short;
  short = again;
  if (status > 0) {
    software = status === 2;
    return true;
  }
  const error = new TextDecoder().decode(message.slice()).replace(/\0+$/, "").trim();
  resident.clear();
  if (status === -3) software = true;
  if (status === -3 || status === -4 || again) return false;
  if (status === -2) fault = "This picture needs WebGPU. " + error;
  throw Error(status === -2 ? fault : error);
}

function draw(output) {
  if (fault) throw Error(fault);
  const waiting = pending;
  if (waiting) {
    if (finish(0.7 * longest) && output.id === waiting) return samples(output.texture);
  }
  if (software && output.reference) return null;
  const { width, height } = output.texture, bytes = stride(output.texture.format) * width * height;
  if (!pixels || pixels.length < bytes) pixels = new Uint8Array(new SharedArrayBuffer(bytes));
  if (!worker) {
    try {
      const url = new URL("./pass-worker.js", import.meta.url);
      worker = connect ? connect(url) : new Worker(url);
      worker.onmessage = () => { if (Atomics.load(flag, 0)) worker.unref(); };
      worker.unref();
    } catch (error) {
      fault = "This picture needs WebGPU. " + error;
      throw Error(fault);
    }
  }
  const work = plan(output);
  Atomics.store(flag, 1, 0);
  Atomics.store(flag, 0, 0);
  try {
    worker.postMessage({ flag, message, pixels, ...work, bytes });
  } catch (error) {
    resident.clear();
    throw error;
  }
  pending = output.id;
  return finish(waiting ? 0.3 * longest : longest) ? samples(output.texture) : draw(output);
}

export function release() {
  if (!worker || pending || !resident.size) return;
  worker.postMessage({ release: [...resident.keys()] });
  resident.clear();
}

function samples({ width, height, format }) {
  const result = pixels.slice(0, stride(format) * width * height);
  if (format === "rgba16f") return Float32Array.from(new Float16Array(result.buffer));
  return format === "r32f" ? new Float32Array(result.buffer) : result;
}

export function compute({ width, height, code, buffers = [], targets, images = [], entry = "main", mipmaps = false, fallback, previews }) {
  if (!Object.keys(targets).length) throw TypeError("Expected at least one compute target");
  return outputs(width, height, { code, entry, buffers, mipmaps, images: images.slice() }, targets, fallback, previews);
}

export function passSuffix(settings, count, mesh = false) {
  return program("", pack(settings).fields, count, mesh);
}

export function pass({ width, height, code, settings = {}, images = [], mesh = null, preview, initialize = "", implicitImages = images.length }) {
  const { fields, numbers } = pack(settings);
  const shader = "diagnostic(off, derivative_uniformity); " + program(code, fields, implicitImages, mesh, initialize);
  return outputs(width, height, { code: shader, numbers, images: images.slice(), mesh }, { image: "rgba8" }, undefined, { image: preview }).image;
}
