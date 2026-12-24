const [DONE, LOST, KIND, HELD] = [0, 1, 2, 3];
const MB = 1 << 20, samples = 4, pause = 2000, rounds = 240;
const depths = { rgba8unorm: 4, r8unorm: 1, r32float: 4, rgba16float: 8, depth32float: 4 };
const features = ["float32-filterable", "texture-component-swizzle"];
const programs = new Map(), clients = new Set(), free = [];
let gpu, device, flags, refusal, light, smoothly, blank, kind = 0, card = 0;
let allocated = 0, round = 0, resting, turn = Promise.resolve();

const corner = `@vertex fn passCorner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var<uniform> room: vec2f;
@fragment fn passPixel(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let p = vec2u(at.xy);
  let size = textureDimensions(source);
  let small = vec2u(room);
  `;
const tools = {
  open: "let c = textureLoad(source, p, 0); return vec4f(fromFile(c.rgb) * c.a, c.a); }",
  join: "let c = textureLoad(source, p, 0); return vec4f(c.rgb * c.a, c.a); }",
  part: "let c = textureLoad(source, p, 0); return vec4f(c.rgb / max(c.a, 1e-5), c.a); }",
  show: "let c = textureLoad(source, p, 0); return vec4f(toScreen(c.rgb / max(c.a, 1e-5)), c.a); }",
  halve: `let q = 2u * p; let r = min(q + 1u, size - 1u);
  return 0.25 * (textureLoad(source, q, 0) + textureLoad(source, vec2u(q.x, r.y), 0)
    + textureLoad(source, vec2u(r.x, q.y), 0) + textureLoad(source, r, 0)); }`,
  shrink: `let start = p * size / small;
  let end = max(start + 1u, (p + 1u) * size / small);
  var c = vec4f(0);
  for (var y = start.y; y < end.y; y++) { for (var x = start.x; x < end.x; x++) { c += textureLoad(source, vec2u(x, y), 0); } }
  c /= f32((end.x - start.x) * (end.y - start.y));
  return vec4f(toScreen(c.rgb / max(c.a, 1e-5)), c.a); }`,
  pick: "return textureLoad(source, (2u * p + 1u) * size / (2u * small), 0); }",
};

const full = Error("There is too little free memory.");
const storage = format => ({ r8: "r8unorm", r32f: "r32float", rgba16f: "rgba16float" })[format] ?? "rgba8unorm";
const seen = (thing, view = {}) => thing.createView(thing.format.startsWith("rgba") ? view : { ...view, swizzle: "rrr1" });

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

async function open() {
  try {
    const { create, globals } = await import("webgpu");
    gpu ??= create([]);
    flags = globals;
    const adapter = await gpu.requestAdapter({ powerPreference: "high-performance" });
    if (!adapter) throw Error("There is no WebGPU adapter");
    const opened = await adapter.requestDevice({ requiredFeatures: features });
    device = opened;
    kind = adapter.info?.isFallbackAdapter ? 2 : 1;
    opened.lost.then(() => {
      if (device !== opened) return;
      device = undefined;
      programs.clear();
      free.length = allocated = 0;
      for (const { pictures, signals } of clients) {
        pictures.clear();
        Atomics.add(signals, LOST, 1);
      }
    });
    smoothly = device.createSampler({ magFilter: "linear", minFilter: "linear", mipmapFilter: "linear" });
    blank = (await surface(1, 1, "rgba8unorm")).thing;
  } catch (error) {
    kind = -1;
    refusal = Error("This picture needs WebGPU. " + error);
    for (const { note } of clients) write(note, refusal.message);
  }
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

async function take(key, bytes, create) {
  const at = free.findLastIndex(item => item.key === key);
  if (at >= 0) return free.splice(at, 1)[0];
  for (let again = false; ; again = true) {
    shed(allocated + bytes - card);
    device.pushErrorScope("out-of-memory");
    const thing = create();
    if (!await device.popErrorScope()) {
      allocated += bytes;
      return { key, bytes, thing, fresh: true };
    }
    thing.destroy();
    if (again || !free.length) throw full;
    shed(Infinity);
  }
}

function give(...items) {
  for (const item of items) if (item) free.push(Object.assign(item, { fresh: false, round }));
}

function surface(width, height, format, { mips = 1, sampleCount = 1 } = {}) {
  const { GPUTextureUsage: usage } = flags;
  const use = sampleCount > 1 ? usage.RENDER_ATTACHMENT : usage.TEXTURE_BINDING | usage.RENDER_ATTACHMENT |
    usage.COPY_SRC | usage.COPY_DST | (format === "r8unorm" || mips > 1 ? 0 : usage.STORAGE_BINDING);
  const bytes = Math.ceil(depths[format] * width * height * sampleCount * (mips > 1 ? 4 / 3 : 1));
  return take([format, width, height, mips, sampleCount].join(), bytes, () =>
    device.createTexture({ size: [width, height], format, mipLevelCount: mips, sampleCount, usage: use }));
}

function memory(length, usage) {
  const size = 2 ** Math.ceil(Math.log2(Math.max(256, length)));
  return take(usage + " " + size, size, () => device.createBuffer({ size, usage }));
}

async function filled(data, usage) {
  const item = await memory(data.byteLength, usage | flags.GPUBufferUsage.COPY_DST);
  device.queue.writeBuffer(item.thing, 0, data);
  return { item, binding: { buffer: item.thing, size: Math.max(4, data.byteLength) } };
}

async function checked(run) {
  device.pushErrorScope("validation");
  let result, thrown;
  try {
    result = await run();
  } catch (error) {
    thrown = error;
  }
  const error = await device.popErrorScope();
  if (thrown || error) throw thrown ?? Error(error.message);
  return result;
}

async function known(key, make) {
  let program = programs.get(key);
  if (program) programs.delete(key);
  else {
    program = {};
    try {
      program.made = await checked(make);
    } catch (error) {
      if (!device) throw error;
      program.fault = "WGSL: " + error.message.replace(/\bgemma\d+_/g, "");
    }
    if (programs.size === 128) programs.delete(programs.keys().next().value);
  }
  programs.set(key, program);
  return program;
}

const tool = (name, format) => known(name + " " + format, () => {
  const { FRAGMENT } = flags.GPUShaderStage;
  const layout = device.createBindGroupLayout({ entries: [
    { binding: 0, visibility: FRAGMENT, texture: {} }, { binding: 1, visibility: FRAGMENT, buffer: { type: "uniform" } },
  ] });
  const module = device.createShaderModule({ code: light + corner + tools[name] });
  return device.createRenderPipeline({
    layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }),
    vertex: { module, entryPoint: "passCorner" }, fragment: { module, entryPoint: "passPixel", targets: [{ format }] },
  });
});

function pipeline({ code, entry, buffers, mipmaps, corners, inputs, targets }) {
  const mesh = !!corners;
  return known(JSON.stringify([code, entry, buffers?.length, mipmaps, mesh, inputs.length, targets.map(t => t.format)]), () => {
    const module = device.createShaderModule({ code });
    const { VERTEX, FRAGMENT, COMPUTE } = flags.GPUShaderStage, pictures = inputs.map(() => ({ texture: {} }));
    const bindings = entry ? [
      ...buffers.map(() => ({ buffer: { type: "read-only-storage" } })),
      ...targets.map(t => ({ storageTexture: { format: storage(t.format) } })),
      ...(mipmaps ? [{ sampler: {} }] : []), ...pictures,
    ] : [{ buffer: { type: "uniform" } }, { sampler: {} }, ...pictures];
    const layout = device.createBindGroupLayout({ entries: bindings.map((spec, binding) => ({
      binding, visibility: entry ? COMPUTE : binding === 0 ? VERTEX | FRAGMENT : FRAGMENT, ...spec,
    })) });
    const groups = device.createPipelineLayout({ bindGroupLayouts: [layout] });
    if (entry) return device.createComputePipeline({ layout: groups, compute: { module, entryPoint: entry } });
    return device.createRenderPipeline({
      layout: groups,
      vertex: { module, entryPoint: "passCorner", buffers: mesh ? [{ arrayStride: 48, attributes: [
        { shaderLocation: 0, offset: 0, format: "float32x3" }, { shaderLocation: 1, offset: 12, format: "float32x3" },
        { shaderLocation: 2, offset: 24, format: "float32x3" }, { shaderLocation: 3, offset: 36, format: "float32x2" },
        { shaderLocation: 4, offset: 44, format: "float32" },
      ] }] : [] },
      ...(mesh && {
        multisample: { count: samples },
        depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less-equal" },
      }),
      fragment: { module, entryPoint: "passPixel", targets: targets.map(t => ({ format: storage(t.format) })) },
    });
  });
}

function bind(run, program, resources) {
  run.setPipeline(program);
  run.setBindGroup(0, device.createBindGroup({
    layout: program.getBindGroupLayout(0), entries: resources.map((resource, binding) => ({ binding, resource })),
  }));
}

const painting = (view, more) => ({ colorAttachments: [{ view, loadOp: "clear", storeOp: "store", ...more }] });

async function convert(batch, name, from, to, views = {}) {
  const { made } = await tool(name, to.format), room = Float32Array.of(to.width, to.height);
  const values = await filled(room, flags.GPUBufferUsage.UNIFORM);
  const encoder = device.createCommandEncoder(), run = encoder.beginRenderPass(painting(to.createView(views.to)));
  batch.spent.push(values.item);
  bind(run, made, [seen(from, views.from), values.binding]);
  run.draw(3);
  run.end();
  batch.commands.push(encoder.finish());
}

function forget({ pictures }, id) {
  const picture = pictures.get(id);
  if (picture) give(picture.item, picture.twin, picture.pyramid);
  pictures.delete(id);
}

async function joined(batch, picture) {
  const { item: { thing }, straight } = picture;
  if (!straight) return thing;
  if (!picture.twin) {
    picture.twin = await surface(thing.width, thing.height, "rgba8unorm");
    await convert(batch, "join", thing, picture.twin.thing);
  }
  return picture.twin.thing;
}

async function filtered(batch, picture) {
  const source = await joined(batch, picture), { width, height, format } = source;
  if (!picture.pyramid) {
    const mips = 1 + Math.floor(Math.log2(Math.max(width, height)));
    picture.pyramid = await surface(width, height, format, { mips });
    const { thing } = picture.pyramid, encoder = device.createCommandEncoder();
    encoder.copyTextureToTexture({ texture: source }, { texture: thing }, [width, height]);
    batch.commands.push(encoder.finish());
    const level = baseMipLevel => ({ baseMipLevel, mipLevelCount: 1 });
    for (let i = 1; i < mips; i++) await convert(batch, "halve", thing, thing, { from: level(i - 1), to: level(i) });
  }
  return picture.pyramid.thing;
}

async function upload(batch, { spills, pictures }, { id, width, height, format, data, slot }) {
  if (slot) {
    await spills.get(id);
    if (Atomics.load(slot.cells, 0) !== 1) throw Error("This picture could not be read back from the graphics card.");
    ({ data } = slot);
  }
  const direct = slot || !format.startsWith("rgba"), item = await surface(width, height, storage(format));
  const raw = direct ? item : await surface(width, height, storage(format));
  device.queue.writeTexture({ texture: raw.thing }, data, { bytesPerRow: data.byteLength / height }, [width, height]);
  if (!direct) {
    await convert(batch, format === "rgba8" ? "open" : "join", raw.thing, item.thing);
    batch.spent.push(raw);
  }
  pictures.set(id, { item, straight: !!slot && Atomics.load(slot.cells, 1) === 1 });
}

async function draw(batch, { pictures }, job, targets) {
  const { width, height, inputs, corners, entry, mipmaps } = job, { made, fault } = await pipeline(job);
  if (fault) throw Object.assign(Error(fault), { program: job.program });
  const { GPUBufferUsage: usage } = flags, views = [];
  for (const id of inputs) {
    const from = pictures.get(id);
    views.push(seen(from?.item ? await (mipmaps ? filtered : joined)(batch, from) : blank));
  }
  for (const { format } of job.targets) targets.push(await surface(width, height, storage(format)));
  const encoder = device.createCommandEncoder();
  if (entry) {
    const buffers = [];
    for (const data of job.buffers) buffers.push(await filled(data, usage.STORAGE));
    for (const { item } of buffers) batch.spent.push(item);
    for (const { fresh, thing } of targets) if (!fresh) encoder.beginRenderPass(painting(thing.createView())).end();
    const run = encoder.beginComputePass();
    bind(run, made, [...buffers.map(({ binding }) => binding), ...targets.map(({ thing }) => thing.createView()),
      ...(mipmaps ? [smoothly] : []), ...views]);
    run.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
    run.end();
    return encoder.finish();
  }
  const values = await filled(job.numbers, usage.UNIFORM), [{ thing }] = targets;
  batch.spent.push(values.item);
  let goal = painting(thing.createView());
  if (corners) {
    if (corners.data) pictures.set(corners.id, await filled(corners.data, usage.VERTEX));
    const color = await surface(width, height, thing.format, { sampleCount: samples });
    const depth = await surface(width, height, "depth32float", { sampleCount: samples });
    give(color, depth);
    goal = {
      ...painting(color.thing.createView(), { resolveTarget: thing.createView(), storeOp: "discard" }),
      depthStencilAttachment: { view: depth.thing.createView(), depthClearValue: 1, depthLoadOp: "clear", depthStoreOp: "discard" },
    };
  }
  const run = encoder.beginRenderPass(goal);
  bind(run, made, [values.binding, smoothly, ...views]);
  if (corners) run.setVertexBuffer(0, pictures.get(corners.id).item.thing);
  if (corners?.count !== 0) run.draw(corners?.count ?? 3);
  run.end();
  return encoder.finish();
}

function settle({ cells, note }, status, error) {
  if (error?.message === full.message) status = -3;
  if (error) {
    write(note, String(error.message ?? error));
    Atomics.store(cells, 1, error.program ?? 0);
  }
  Atomics.store(cells, 0, status);
  Atomics.notify(cells, 0);
}

async function copy(batch, { thing }, slot) {
  const { width, height, format } = thing, line = depths[format] * width, row = Math.ceil(line / 256) * 256;
  const { COPY_DST, MAP_READ } = flags.GPUBufferUsage, item = await memory(row * height, COPY_DST | MAP_READ);
  const encoder = device.createCommandEncoder(), buffer = item.thing;
  encoder.copyTextureToBuffer({ texture: thing }, { buffer, bytesPerRow: row }, [width, height]);
  batch.commands.push(encoder.finish());
  return async () => {
    try {
      await buffer.mapAsync(flags.GPUMapMode.READ, 0, row * height);
      const data = new Uint8Array(buffer.getMappedRange(0, row * height));
      if (row === line) slot.data.set(data);
      else for (let y = 0; y < height; y++) slot.data.set(data.subarray(y * row, y * row + line), y * line);
      buffer.unmap();
      give(item);
      settle(slot, 1);
    } catch {
      settle(slot, -4);
    }
  };
}

async function read(batch, { pictures }, { id, slot, width, height, format }) {
  const picture = pictures.get(id);
  if (!picture) return () => settle(slot, -4);
  if (picture.fault) return () => settle(slot, -1, picture.fault);
  if (!slot.data.length) return () => settle(slot, 1);
  const { item, straight } = picture, { thing } = item, whole = thing.width === width && thing.height === height;
  if (whole && (straight || format === "r32f")) return copy(batch, item, slot);
  const small = await surface(width, height, storage(format));
  const name = format === "r32f" ? "pick" : !whole ? "shrink" : format === "rgba16f" ? "part" : "show";
  await convert(batch, name, whole ? thing : await joined(batch, picture), small.thing);
  batch.spent.push(small);
  return copy(batch, small, slot);
}

async function spill(batch, { pictures, spills }, { id, slot }) {
  const picture = pictures.get(id);
  pictures.delete(id);
  if (!picture?.item) return () => settle(slot, -4);
  batch.spent.push(picture.item, picture.twin, picture.pyramid);
  const finish = await copy(batch, picture.item, slot);
  Atomics.store(slot.cells, 1, Number(!!picture.straight));
  return () => { spills.set(id, finish().then(() => spills.delete(id))); };
}

async function perform(client, { drop, spills, uploads, jobs, reads }) {
  const { pictures } = client, batch = { commands: [], spent: [] }, after = [];
  round++;
  for (const id of drop) forget(client, id);
  if (!device && kind >= 0) await open();
  if (kind < 0) {
    for (const { slot } of [...spills, ...reads]) settle(slot, -1, refusal);
    return;
  }
  const attempt = async (slot, run) => {
    try { after.push(await checked(run)); }
    catch (error) { settle(slot, -1, error); }
  };
  for (const item of spills) await attempt(item.slot, () => spill(batch, client, item));
  for (const item of uploads) {
    try { await checked(() => upload(batch, client, item)); }
    catch ({ message }) { pictures.set(item.id, { fault: { message } }); }
  }
  for (const job of jobs) {
    const targets = [];
    let fault = job.inputs.map(id => pictures.get(id)?.fault).find(fault => fault?.spreads);
    if (!fault) try {
      batch.commands.push(await checked(() => draw(batch, client, job, targets)));
    } catch (error) {
      fault = { message: error.message, program: error.program, spreads: error !== full };
      batch.spent.push(...targets);
    }
    job.targets.forEach(({ id, format }, i) => {
      forget(client, id);
      pictures.set(id, fault ? { fault } : { item: targets[i], straight: !!job.entry && format === "rgba8" });
    });
  }
  for (const item of reads) await attempt(item.slot, () => read(batch, client, item));
  device.queue.submit(batch.commands);
  give(...batch.spent);
  for (const finish of after) finish();
}

const count = () => tell(HELD, Math.round(allocated / MB));

async function answer(client, message) {
  if (client.closed) return;
  try {
    await perform(client, message);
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
  while (free.length && round - free[0].round > rounds) shed(1);
  count();
  clearTimeout(resting);
  resting = setTimeout(() => {
    shed(Infinity);
    count();
  }, pause);
}

function listen(port) {
  const client = { port, pictures: new Map(), spills: new Map(), closed: false };
  port.onmessage = ({ data }) => {
    if (data.port) return listen(data.port);
    if (!data.signals) {
      turn = turn.then(() => answer(client, data));
      return;
    }
    Object.assign(client, data);
    ({ card, light } = data);
    clients.add(client);
    if (kind > 0) tell(KIND, kind);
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
