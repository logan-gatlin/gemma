import { writeSync } from "node:fs";
import { corner } from "./corner.js";
import { drawMeshes, nearestLevels } from "./mesh-worker.js";
import { put, release } from "./shared.js";
import { spare } from "./spare.js";

const [DONE, LOST, KIND, HELD, WAITS, ROOM, SIDE] = [0, 1, 2, 3, 4, 5, 6];
const MB = 1 << 20, pause = 2000, rounds = 240, page = 65536, most = 1024, portion = 128 * MB;
const few = 512 * MB, lent = 1024 * MB, margin = 256 * MB, patience = 300_000, nap = 200, short = 8, unknown = { free: Infinity, total: Infinity };
const depths = { "rgba8unorm-srgb": 4, "bgra8unorm-srgb": 4, r8unorm: 1, r32float: 4, rg32float: 8, rgba16float: 8, depth32float: 4 };
const reaches = ["maxTextureDimension2D", "maxBufferSize", "maxStorageBufferBindingSize"];
const features = ["float32-filterable", "texture-component-swizzle"];
const programs = new Map(), clients = new Set(), free = [];
let gpu, device, flags, refusal, smoothly, blank, driver, model = "", kind = 0, card = 0, side = 0;
let allocated = 0, passing = 0, until = 0, waits = 0, over = false, round = 0, resting, taken = [], turn = Promise.resolve();

const opening = `${corner}@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> room: vec3f;
@fragment fn passPixel(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let p = vec2u(at.xy) + vec2u(0, u32(room.z));
  let size = textureDimensions(source);
  let small = vec2u(room.xy);
  `;
const apart = format => `fn apart(c: vec4f) -> vec4f {
  ${format.startsWith("bgra") ? "if (c.a < 0.5 / 255.0) { return vec4f(); }" : ""}
  return vec4f(c.rgb / max(c.a, 1e-5), c.a);
}
const bright = vec3f(0.2126, 0.7152, 0.0722);
fn shown(l: vec3f) -> vec3f { return select(1.055 * pow(l, vec3f(1.0 / 2.4)) - 0.055, 12.92 * l, l <= vec3f(0.0031308)); }
fn paint(p: vec2u) -> vec3f {
  let c = apart(textureLoad(source, min(p, textureDimensions(source) - 1u), 0));
  return saturate(c.a) * shown(saturate(c.rgb));
}
`;
const tools = {
  join: "let c = textureLoad(source, p, 0); return vec4f(c.rgb * c.a, c.a); }",
  part: "return apart(textureLoad(source, p, 0)); }",
  lay: "return vec4f(textureLoad(source, p, 0).rgb, 1.0); }",
  halve: `let q = 2u * p; let r = min(q + 1u, size - 1u);
  return 0.25 * (textureLoad(source, q, 0) + textureLoad(source, vec2u(q.x, r.y), 0)
    + textureLoad(source, vec2u(r.x, q.y), 0) + textureLoad(source, r, 0)); }`,
  shrink: `let start = p * size / small;
  let end = max(start + 1u, (p + 1u) * size / small);
  var c = vec4f(0);
  for (var y = start.y; y < end.y; y++) { for (var x = start.x; x < end.x; x++) { c += textureLoad(source, vec2u(x, y), 0); } }
  return apart(c / f32((end.x - start.x) * (end.y - start.y))); }`,
  hang: `let c = apart(textureLoad(source, p, 0));
  let own = saturate(c.rgb);
  let ends = shown(saturate(vec3f(1.0 - c.a, c.a, dot(own, bright))));
  return mix(1.0 - ends.x, ends.y, ends.z) * vec4f(shown(own), 1); }`,
  pick: "return textureLoad(source, (2u * p + 1u) * size / (2u * small), 0); }",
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

const full = { message: "There is too little free memory." };
const storage = { rgba8: "rgba8unorm-srgb", bgra8: "bgra8unorm-srgb", rgbx8: "rgba8unorm-srgb", rgba16f: "rgba16float", r8: "r8unorm", nv12: "r8unorm", r32f: "r32float", rg32f: "rg32float", depth32f: "depth32float" };
const looks = new WeakMap(), faces = new WeakMap(), marks = new WeakMap(), layouts = new WeakMap(), groups = new Map();
let marked = 0;

function once(map, thing, make) {
  if (!map.has(thing)) map.set(thing, make());
  return map.get(thing);
}

const cached = (map, make) => (thing, level = -1, layer = 0) => once(once(map, thing, () => new Map()), `${level} ${layer}`, () =>
  make(thing, level < 0 ? {} : { baseMipLevel: level, mipLevelCount: 1, dimension: "2d", baseArrayLayer: layer, arrayLayerCount: 1 }));
const look = cached(looks, (thing, view) => thing.createView(/^r\d/.test(thing.format) ? { ...view, swizzle: "rrr1" } : view));
const face = cached(faces, (thing, view) => thing.createView(view));
const mark = thing => once(marks, thing, () => ++marked);

function group(owner, resources, layout = owner) {
  const key = [mark(owner), ...resources.map(resource => !resource ? "" : resource.buffer ? [mark(resource.buffer), resource.offset, resource.size] : mark(resource))].join();
  const made = groups.get(key) ?? device.createBindGroup({ layout, entries: resources.flatMap((resource, binding) => resource ? [{ binding, resource }] : []) });
  if (!groups.delete(key) && groups.size >= most) groups.delete(groups.keys().next().value);
  groups.set(key, made);
  return made;
}
const fit = (program, resources) => group(program, resources, once(layouts, program, () => program.getBindGroupLayout(0)));

function tell(cell, value) {
  for (const { signals } of clients) {
    Atomics.store(signals, cell, value);
    Atomics.notify(signals, cell);
  }
}

function write(to, text) {
  to.fill(0);
  new TextEncoder().encodeInto(text, to);
}

function doze() {
  const soon = globalThis.setImmediate, cell = new Int32Array(new SharedArrayBuffer(4));
  let turns = 0, more;
  globalThis.setImmediate = (work, ...args) => {
    more = true;
    return soon(() => {
      if (++turns > 8) Atomics.wait(cell, 0, 0, 0.2);
      more = false;
      work(...args);
      if (!more) turns = 0;
    });
  };
}
doze();

async function open() {
  try {
    const { create, globals } = await import("webgpu");
    gpu ??= create([]);
    flags = globals;
    const adapter = await gpu.requestAdapter({ powerPreference: "high-performance" });
    if (!adapter) throw "Gemma found no graphics card";
    const opened = await adapter.requestDevice({ requiredFeatures: features, requiredLimits: Object.fromEntries(reaches.map(name => [name, adapter.limits[name]])) });
    device = opened;
    kind = adapter.info?.isFallbackAdapter ? 2 : 1;
    side = opened.limits.maxTextureDimension2D;
    model = adapter.info?.device ?? "";
    opened.lost.then(() => {
      if (device !== opened) return;
      device = undefined;
      programs.clear();
      groups.clear();
      free.length = allocated = 0;
      for (const { pictures, signals } of clients) {
        pictures.clear();
        Atomics.add(signals, LOST, 1);
      }
    });
    smoothly = device.createSampler({ magFilter: "linear", minFilter: "linear", mipmapFilter: "linear" });
    blank = (await surface(1, 1, storage.rgba8)).thing;
  } catch (error) {
    kind = -1;
    refusal = "This picture needs WebGPU. " + said(error);
    for (const { note } of clients) write(note, refusal);
  }
  tell(SIDE, side);
  count();
  tell(KIND, kind);
}

function shed(bytes) {
  while (free.length && bytes > 0) {
    const item = free.shift();
    item.thing.destroy();
    allocated -= item.bytes;
    bytes -= item.bytes;
  }
}

function room() {
  driver ??= spare(model) ?? (() => unknown);
  return driver();
}

const share = total => Math.min(total / 8, lent);
const least = total => until ? share(total) : share(total) / 4;

function lacking(bytes, left = least) {
  if (allocated + bytes <= few) return 0;
  const { free, total } = room();
  return bytes + left(total) - free;
}

const tight = bytes => lacking(bytes - free.reduce((sum, item) => sum + item.bytes, 0)) > 0;

async function calms(bytes) {
  const { total } = room();
  if (performance.now() > until || allocated + bytes + least(total) > total) {
    over = until > 0;
    return false;
  }
  tell(WAITS, waits = 1);
  await new Promise(go => setTimeout(go, nap));
  return true;
}

async function take(key, bytes, create, { afar = false, once = false } = {}) {
  const at = free.findLastIndex(item => item.key === key);
  const item = at >= 0 ? free.splice(at, 1)[0] : await fetch(key, bytes, create, afar, once);
  taken.push(item);
  return item;
}

async function fetch(key, bytes, create, afar, once) {
  shed(allocated + bytes - card);
  try {
    for (;;) {
      const lack = afar ? 0 : lacking(bytes);
      if (lack <= 0) {
        device.pushErrorScope("out-of-memory");
        const thing = create();
        if (!await device.popErrorScope()) {
          allocated += bytes;
          return { key, bytes, thing, fresh: true };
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

function give(...items) {
  for (const item of items) if (item) free.push(Object.assign(item, { fresh: false, round }));
}

function surface(width, height, format, { mips = 1, layers = 1, sampleCount = 1, computed = false } = {}) {
  if (Math.max(width, height) > side) throw { message: `A picture can have 1 to ${side} pixels a side, not ${width} × ${height}` };
  const { GPUTextureUsage: usage } = flags;
  const use = usage.TEXTURE_BINDING | usage.RENDER_ATTACHMENT |
    usage.COPY_SRC | usage.COPY_DST | (computed ? usage.STORAGE_BINDING : 0);
  const bytes = Math.ceil(depths[format] * width * height * layers * sampleCount * (mips > 1 ? 4 / 3 : 1));
  return take([format, width, height, layers, mips, sampleCount, computed].join(), bytes, () =>
    device.createTexture({ size: [width, height, layers], format, mipLevelCount: mips, sampleCount, usage: use }));
}

function memory(length, usage, once) {
  const size = 2 ** Math.ceil(Math.log2(Math.max(256, length))), afar = (usage & flags.GPUBufferUsage.MAP_READ) > 0;
  return take(usage + " " + size, size, () => device.createBuffer({ size, usage }), { afar, once });
}

async function numbers(batch, values) {
  const { buffer, byteOffset, byteLength } = values, size = Math.max(page, byteLength);
  if (!(batch.pages.at(-1)?.length + byteLength <= page)) {
    const item = await memory(size, flags.GPUBufferUsage.UNIFORM | flags.GPUBufferUsage.COPY_DST);
    batch.pages.push({ item, data: new Uint8Array(size), length: 0 });
    batch.spent.push(item);
  }
  const { item, data, length: offset } = batch.pages.at(-1);
  data.set(new Uint8Array(buffer, byteOffset, byteLength), offset);
  batch.pages.at(-1).length = Math.ceil((offset + byteLength) / 256) * 256;
  return { buffer: item.thing, offset, size: byteLength };
}

async function filled(data, usage) {
  const item = await memory(data.byteLength, usage | flags.GPUBufferUsage.COPY_DST);
  device.queue.writeBuffer(item.thing, 0, data);
  return { item, binding: { buffer: item.thing, size: Math.max(4, data.byteLength) } };
}

const said = error => String(error?.message ?? error);

function brief(text) {
  const reason = /\berror: ([^\n]+)/.exec(text)?.[1] ?? text.split(/\n|(?<=\.) /)[0].replace(/( in)? \[\w+ \(unlabeled\)\]/g, "").replaceAll('""', '"');
  const line = /\n[^\S\n]*([^\n]+)\n *\^/.exec(text)?.[1];
  return line ? reason + "\n" + line : reason;
}

async function judged(work, scope) {
  const [[{ value, reason }], found] = await Promise.all([Promise.allSettled([work]), scope]), refused = reason?.name === "GPUPipelineError";
  const error = found ?? (refused ? reason : null);
  if (reason && !refused) throw reason;
  if (error) throw { message: brief(error.message), whole: error.message };
  return value;
}

async function checked(run) {
  device.pushErrorScope("validation");
  const work = run();
  await Promise.allSettled([work]);
  return judged(work, device.popErrorScope());
}

async function begun(make) {
  device.pushErrorScope("validation");
  const work = (async () => make())();
  return judged(work, device.popErrorScope());
}

function known(key, make) {
  const program = programs.get(key) ?? begun(make).then(made => ({ made }), error => {
    if (device) return { fault: "WGSL: " + said(error) };
    programs.delete(key);
    throw error;
  });
  programs.delete(key);
  if (programs.size === 128) programs.delete(programs.keys().next().value);
  programs.set(key, program);
  return program;
}

const tool = (name, format) => known(name + " " + format, () => {
  const { FRAGMENT } = flags.GPUShaderStage;
  const layout = device.createBindGroupLayout({ entries: [
    { binding: 0, visibility: FRAGMENT, texture: {} }, { binding: 1, visibility: FRAGMENT, buffer: { type: "uniform" } },
  ] });
  const module = device.createShaderModule({ code: apart(format) + opening + tools[name] });
  return device.createRenderPipelineAsync({
    layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }),
    vertex: { module, entryPoint: "passCorner" }, fragment: { module, entryPoint: "passPixel", targets: [{ format }] },
  });
});

const readings = code => code.includes("vecNf") ? ["vec2f", "vec3f", "vec4f", "f32"].flatMap(kind => readings(code.replace("vecNf", kind))) : [code];

async function firstGood(codes, make) {
  let fault;
  for (const code of codes) try {
    return await begun(() => make(code));
  } catch (error) {
    fault ??= error;
  }
  throw fault;
}

function pipeline({ code, entry, groups, blocks = [], buffers = [], tables = [], mipmaps, smooth, inputs, targets }) {
  const key = [entry, buffers.length, groups && tables.length, mipmaps, smooth, inputs.length, ...targets.map(t => t.format ?? "column"), code].join();
  return known(key, () => firstGood(readings(code), code => {
    const module = device.createShaderModule({ code });
    const { VERTEX, FRAGMENT, COMPUTE } = flags.GPUShaderStage, pictures = inputs.map(() => ({ texture: {} }));
    const uniform = { buffer: { type: "uniform" } }, list = () => ({ buffer: { type: "read-only-storage" } }), lists = buffers.map(list);
    const bindings = groups ? [
      uniform, ...(smooth ? [{ sampler: {} }] : []), ...pictures, ...tables.map(list), ...targets.map(() => ({ buffer: { type: "storage" } })),
    ] : entry ? [
      ...lists,
      ...targets.map(t => ({ storageTexture: { format: storage[t.format] } })),
      ...(mipmaps || smooth ? [{ sampler: {} }] : []), ...pictures,
    ] : [uniform, { sampler: {} }, ...pictures, ...blocks.map(() => uniform), ...lists];
    const layout = device.createBindGroupLayout({ entries: bindings.map((spec, binding) => ({
      binding, visibility: entry ? COMPUTE : spec.buffer ? VERTEX | FRAGMENT : FRAGMENT, ...spec,
    })) });
    const whole = device.createPipelineLayout({ bindGroupLayouts: [layout] });
    if (entry) return device.createComputePipelineAsync({ layout: whole, compute: { module, entryPoint: entry } });
    return device.createRenderPipelineAsync({
      layout: whole,
      vertex: { module, entryPoint: "passCorner" },
      fragment: { module, entryPoint: "passPixel", targets: targets.map(t => ({ format: storage[t.format] })) },
    });
  }));
}

function bind(run, program, resources) {
  run.setPipeline(program);
  run.setBindGroup(0, fit(program, resources));
}

const painting = (view, more) => ({ colorAttachments: [{ view, loadOp: "clear", storeOp: "store", ...more }] });

async function convert(batch, name, from, to, { level = 0, height = to.height, top = 0 } = {}) {
  const { made } = await tool(name, to.format), room = await numbers(batch, Float32Array.of(to.width, height, top, 0));
  const run = batch.encoder.beginRenderPass(painting(level ? face(to, level) : face(to)));
  bind(run, made, [level ? look(from, level - 1) : look(from), room]);
  run.draw(3);
  run.end();
}

const bound = ({ thing }, { length }) => ({ buffer: thing, size: 4 * length });

function forget({ pictures }, id) {
  const picture = pictures.get(id);
  if (picture) give(picture.item, picture.pyramid);
  pictures.delete(id);
}

async function filtered(batch, picture) {
  const { item: { thing: source } } = picture, { width, height, format } = source;
  if (!picture.pyramid) {
    const mips = 1 + Math.floor(Math.log2(Math.max(width, height)));
    picture.pyramid = await surface(width, height, format, { mips });
    const { thing } = picture.pyramid;
    batch.encoder.copyTextureToTexture({ texture: source }, { texture: thing }, [width, height]);
    for (let i = 1; i < mips; i++) await convert(batch, "halve", thing, thing, { level: i });
  }
  return picture.pyramid.thing;
}

function columnUse() {
  const { VERTEX, INDEX, STORAGE, INDIRECT, COPY_SRC, COPY_DST } = flags.GPUBufferUsage;
  return VERTEX | INDEX | STORAGE | INDIRECT | COPY_SRC | COPY_DST;
}

const lined = line => Math.ceil(line / 256) * 256;
const portioned = (line, height) => line * height > portion ? Math.max(1, Math.floor(portion / line)) : height;
function settled() {
  device.queue.submit([]);
  return device.queue.onSubmittedWorkDone();
}

async function upload(batch, { spills, pictures }, { id, width, height, format, data, slot }) {
  if (slot) {
    await spills.get(id);
    if (Atomics.load(slot.cells, 0) !== 1) throw Error("This picture could not be read back from the graphics card.");
    ({ data } = slot);
  }
  if (!width) return pictures.set(id, await filled(data, columnUse()));
  const direct = slot || !format.startsWith("rgba"), item = await surface(width, height, storage[format]);
  const raw = direct ? item : await surface(width, height, storage[format]);
  const line = data.byteLength / height, rows = portioned(line, height);
  for (let top = 0; top < height; top += rows) {
    device.queue.writeTexture({ texture: raw.thing, origin: [0, top] }, data, { offset: top * line, bytesPerRow: line }, [width, Math.min(rows, height - top)]);
    if (rows < height) await settled();
  }
  if (!direct) {
    await convert(batch, "join", raw.thing, item.thing);
    batch.spent.push(raw);
  }
  pictures.set(id, { item });
}

function back(batch, things) {
  give(...batch.spent.filter(item => things.includes(item?.thing)));
  batch.spent = batch.spent.filter(item => !things.includes(item?.thing));
  for (const [key, thing] of batch.shared) if (things.includes(thing)) batch.shared.delete(key);
}

function cut(batch) {
  batch.commands.push(batch.encoder.finish());
  submit(batch);
  batch.commands.length = 0;
  batch.encoder = device.createCommandEncoder();
}

async function draw(batch, client, job, targets) {
  const { width, height, inputs, parts, entry, groups, mipmaps, smooth } = job, { pictures } = client;
  if (parts) {
    const { layers, past } = job, old = past && pictures.get(past)?.item;
    if (old) {
      pictures.delete(past);
      taken.push(old);
    }
    for (const { format } of job.targets) targets.push(old || await surface(width, height, storage[format], layers && { layers, mips: nearestLevels }));
    const card = { device, flags, smoothly, blank, full, known, surface, memory, filled, numbers, filtered, look, face, group, fit, cut, back, tight };
    return drawMeshes(card, batch, client, job, targets, !!old);
  }
  const { made, fault } = await pipeline(job);
  if (fault) throw { message: fault, program: job.program };
  const { GPUBufferUsage: usage } = flags, views = [];
  for (const id of inputs) {
    const from = pictures.get(id);
    views.push(look(!from?.item ? blank : mipmaps ? await filtered(batch, from) : from.item.thing));
  }
  const { encoder } = batch, buffers = [];
  if (groups) {
    for (const { length } of job.targets) targets.push(await memory(4 * length, columnUse()));
    for (const { fresh, thing } of targets) if (!fresh) encoder.clearBuffer(thing);
    const tables = job.tables.map(id => {
      const { binding, fault = full } = pictures.get(id);
      if (!binding) throw fault;
      return binding;
    });
    const values = await numbers(batch, job.numbers), run = encoder.beginComputePass();
    bind(run, made, [values, ...(smooth ? [smoothly] : []), ...views, ...tables, ...targets.map((item, i) => bound(item, job.targets[i]))]);
    run.dispatchWorkgroups(groups);
    return run.end();
  }
  for (const { format } of job.targets) targets.push(await surface(width, height, storage[format], { computed: !!entry }));
  for (const data of job.buffers) buffers.push(await filled(data, usage.STORAGE));
  for (const { item } of buffers) batch.spent.push(item);
  const lists = buffers.map(({ binding }) => binding);
  if (entry) {
    for (const { fresh, thing } of targets) if (!fresh) encoder.beginRenderPass(painting(face(thing))).end();
    const run = encoder.beginComputePass();
    bind(run, made, [...lists, ...targets.map(({ thing }) => face(thing)),
      ...(mipmaps || smooth ? [smoothly] : []), ...views]);
    run.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
    return run.end();
  }
  const values = await numbers(batch, job.numbers), blocks = [];
  for (const data of job.blocks) blocks.push(await numbers(batch, data));
  const run = encoder.beginRenderPass({ colorAttachments: targets.flatMap(({ thing }) => painting(face(thing)).colorAttachments) });
  bind(run, made, [values, smoothly, ...views, ...blocks, ...lists]);
  run.draw(job.corners);
  run.end();
}

function settle({ cells, note }, status, error) {
  if (error?.message === full.message) status = -3;
  if (error) {
    write(note, said(error));
    Atomics.store(cells, 1, error.program ?? 0);
    Atomics.store(cells, 2, error.id ?? 0);
  }
  Atomics.store(cells, 0, status);
  Atomics.notify(cells, 0);
}

function hand({ data, place }, bytes, line, row, height, rows = height, top = 0) {
  if (!place) {
    if (row === line) data.set(bytes, top * line);
    else for (let y = 0; y < rows; y++) data.set(bytes.subarray(y * row, y * row + line), (top + y) * line);
    return;
  }
  const { file, at, size } = place, step = size < row * height ? line : row;
  if (step < row) for (let y = 1; y < rows; y++) bytes.copyWithin(y * step, y * row, y * row + step);
  put({ file, at: at + top * step, size: rows < height ? rows * step : size }, bytes, round);
}

function end(slot) {
  const { file, last } = slot.place ?? {};
  if (last) writeSync(file, Int32Array.of(last.value), 0, 4, last.at);
  settle(slot, 1);
}

const unshown = { message: "There is no memory left to show this picture." };
async function inPortions(batch, { width, height }, slot, line, rows, strip) {
  const row = lined(line), { COPY_DST, MAP_READ } = flags.GPUBufferUsage, item = await memory(row * rows, COPY_DST | MAP_READ), buffer = item.thing;
  for (let top = 0; top < height; top += rows) {
    const count = Math.min(rows, height - top), bytes = row * count;
    batch.encoder.copyTextureToBuffer(await strip(top), { buffer, bytesPerRow: row }, [width, count]);
    cut(batch);
    await buffer.mapAsync(flags.GPUMapMode.READ, 0, bytes);
    try {
      hand(slot, new Uint8Array(buffer.getMappedRange(0, bytes)), line, row, height, count, top);
    } catch (error) {
      throw error?.syscall ? unshown : error;
    } finally {
      buffer.unmap();
    }
  }
  batch.spent.push(item);
  return () => end(slot);
}

async function copy(batch, { thing }, slot) {
  const { width, height = 1, format } = thing, line = format ? depths[format] * width : slot.data.length, row = format ? lined(line) : line, rows = portioned(row, height);
  if (format && rows < height) return inPortions(batch, thing, slot, line, rows, top => ({ texture: thing, origin: [0, top] }));
  const { COPY_DST, MAP_READ } = flags.GPUBufferUsage, item = await memory(row * height, COPY_DST | MAP_READ);
  const buffer = item.thing;
  if (format) batch.encoder.copyTextureToBuffer({ texture: thing }, { buffer, bytesPerRow: row }, [width, height]);
  else batch.encoder.copyBufferToBuffer(thing, 0, buffer, 0, line);
  return async () => {
    try {
      await buffer.mapAsync(flags.GPUMapMode.READ, 0, row * height);
      hand(slot, new Uint8Array(buffer.getMappedRange(0, row * height)), line, row, height);
      buffer.unmap();
      give(item);
      end(slot);
    } catch (error) {
      settle(slot, ...error?.syscall ? [-1, unshown] : [-4]);
    }
  };
}

async function hang(batch, { thing }, onto, slot) {
  const { context, format } = onto, { width, height } = thing;
  const { made } = await tool("hang", format), room = await numbers(batch, Float32Array.of(width, height, 0, 0));
  return () => {
    const { canvas } = context;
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

async function read(batch, { pictures }, { id, slot, width, height, format, onto }) {
  if (over) throw full;
  const picture = pictures.get(id);
  if (!picture) return () => settle(slot, -4);
  if (picture.fault) return () => settle(slot, -1, picture.fault);
  if (onto) return hang(batch, picture.item, onto, slot);
  if (!slot.data.length && !slot.place) return () => settle(slot, 1);
  if (!width) return copy(batch, picture.item, slot);
  const { item } = picture, { thing } = item, whole = thing.width === width && thing.height === height;
  const numeric = format.endsWith("32f");
  if (whole && numeric) return copy(batch, item, slot);
  const film = format === "nv12", name = film ? "film" : numeric ? "pick" : format === "rgbx8" ? "lay" : whole ? "part" : "shrink";
  const goal = { width, height: film ? 1.5 * height : height, format: storage[format] }, line = depths[goal.format] * width, rows = portioned(lined(line), goal.height);
  const small = await surface(width, rows, goal.format);
  batch.spent.push(small);
  const strip = async top => {
    await convert(batch, name, thing, small.thing, { height: goal.height, top });
    return { texture: small.thing };
  };
  if (rows < goal.height) return inPortions(batch, goal, slot, line, rows, strip);
  await strip(0);
  return copy(batch, small, slot);
}

async function spill(batch, { pictures, spills }, { id, slot }) {
  const picture = pictures.get(id);
  pictures.delete(id);
  if (!picture?.item) return () => settle(slot, -4);
  batch.spent.push(picture.item, picture.pyramid);
  const finish = await copy(batch, picture.item, slot);
  return () => { spills.set(id, finish().then(() => spills.delete(id))); };
}

function begin(careful) {
  taken = [];
  return { careful, encoder: device.createCommandEncoder(), commands: [], pages: [], spent: [], shared: new Map(), after: [] };
}

function submit({ commands, pages }) {
  for (const { item, data, length } of pages) device.queue.writeBuffer(item.thing, 0, data, 0, length);
  device.queue.submit(commands);
}

function send(batch) {
  submit(batch);
  passing = Math.max(0.9 * passing, batch.spent.reduce((sum, item) => sum + (item?.bytes ?? 0), 0));
  give(...batch.spent);
  return batch.after.map(finish => finish());
}

function undo(batch, { pictures }, start = 0) {
  const items = new Set(taken.splice(start)), things = new Set([...items].map(({ thing }) => thing));
  free.splice(0, Infinity, ...free.filter(item => !items.has(item)));
  if (device) give(...items);
  batch.spent = batch.spent.filter(item => !items.has(item));
  batch.pages = batch.pages.filter(({ item }) => !items.has(item));
  for (const [key, thing] of batch.shared) if (things.has(thing)) batch.shared.delete(key);
  for (const [id, picture] of pictures) {
    if (items.has(picture.pyramid)) picture.pyramid = undefined;
    if (items.has(picture.item)) pictures.delete(id);
  }
}

const faulty = (error, id) => ({ message: said(error), program: error?.program, id: error?.id ?? id });

async function step(batch, client, id, run, failed) {
  if (!batch.careful) return run();
  const start = taken.length;
  try {
    let result;
    batch.commands.push(await checked(async () => {
      result = await run();
      return batch.encoder.finish();
    }));
    return result;
  } catch (error) {
    undo(batch, client, start);
    failed(faulty(error, id));
  } finally {
    batch.encoder = device?.createCommandEncoder();
  }
}

async function work(batch, client, { uploads, jobs, reads }) {
  const { pictures } = client;
  for (const item of uploads)
    await step(batch, client, item.id, () => upload(batch, client, item), fault => pictures.set(item.id, { fault }));
  for (const job of jobs) {
    const targets = [];
    let fault = [...job.inputs, ...job.needs].map(id => pictures.get(id)?.fault).find(Boolean);
    if (!fault) await step(batch, client, job.targets[0].id, () => draw(batch, client, job, targets), error => { fault = error; });
    job.targets.forEach((target, i) => {
      forget(client, target.id);
      pictures.set(target.id, fault ? { fault } : { item: targets[i], ...(target.length && { binding: bound(targets[i], target) }) });
    });
    if (!job.drop?.length) continue;
    cut(batch);
    for (const id of job.drop) forget(client, id);
  }
  await copies(batch, client, reads, read);
}

async function copies(batch, client, list, copy) {
  for (const item of list) {
    const finish = await step(batch, client, item.id, () => copy(batch, client, item), fault => settle(item.slot, device ? -1 : -4, fault));
    if (finish) batch.after.push(finish);
  }
}

async function perform(client, message) {
  round++;
  until = !message.patient ? 0 : over ? 1 : performance.now() + patience;
  for (const id of message.drop) forget(client, id);
  if (!device && kind >= 0) await open();
  if (kind < 0) {
    for (const { slot } of [...message.spills, ...message.reads]) settle(slot, -1, refusal);
    return;
  }
  if (message.spills.length) {
    const batch = begin(true);
    await copies(batch, client, message.spills, spill);
    send(batch);
  }
  let batch = begin(false);
  try {
    batch.commands.push(await checked(async () => {
      await work(batch, client, message);
      return batch.encoder.finish();
    }));
  } catch {
    undo(batch, client);
    batch = begin(true);
    await work(batch, client, message);
  }
  return send(batch);
}

async function judge({ check: code, slot }) {
  if (!device && kind >= 0) await open();
  if (!device) return settle(slot, -4);
  try {
    await checked(() => device.createShaderModule({ code }));
    settle(slot, 1);
  } catch (error) {
    settle(slot, device ? -1 : -4, error.whole ?? error);
  }
}

function count() {
  tell(HELD, Math.round(allocated / MB));
  const pyramids = [...clients].flatMap(({ pictures }) => [...pictures.values()]).reduce((sum, { pyramid }) => sum + (pyramid?.bytes ?? 0), 0);
  const { free, total } = room();
  tell(ROOM, Math.max(few, allocated + free - margin - share(total) - passing - pyramids) / MB);
}

async function answer(client, message) {
  if (client.closed) return;
  let reads;
  try {
    reads = await perform(client, message);
  } catch (error) {
    for (const { slot } of [...message.spills, ...message.reads])
      if (!Atomics.load(slot.cells, 0)) settle(slot, device ? -1 : -4, error);
  }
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

function listen(port) {
  const client = { port, pictures: new Map(), spills: new Map(), closed: false };
  port.onmessage = ({ data }) => {
    if (data.port) return listen(data.port);
    if (!data.signals) {
      const work = turn = turn.then(() => data.renew ? void (over = false) : data.check ? judge(data) : answer(client, data));
      return work.then(reads => reads && Promise.all(reads));
    }
    Object.assign(client, data);
    ({ card } = data);
    clients.add(client);
    if (kind > 0) {
      tell(SIDE, side);
      count();
      tell(KIND, kind);
    }
    else turn = turn.then(() => device || open());
  };
  port.addEventListener("close", () => {
    client.closed = true;
    turn = turn.then(() => {
      for (const id of [...client.pictures.keys()]) forget(client, id);
      clients.delete(client);
    });
  });
}
listen(self);
