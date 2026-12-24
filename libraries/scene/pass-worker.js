let gpu, device, flags, smoothly, blank, lost, software, works = false;
let resident, turn = Promise.resolve();
const pipelines = new Map(), clients = new Set();

const samples = 4;

const corner = `@vertex fn passCorner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@group(0) @binding(0) var source: texture_2d<f32>;`;
const join = `${corner}
@fragment fn passPixel(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let c = textureLoad(source, vec2i(at.xy), 0); return vec4f(c.rgb * c.a, c.a);
}`;
const halve = `${corner}
@fragment fn passPixel(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let last = vec2i(textureDimensions(source)) - 1;
  let p = vec2i(at.xy) * 2;
  return 0.25 * (textureLoad(source, p, 0) + textureLoad(source, min(last, p + vec2i(0, 1)), 0)
    + textureLoad(source, min(last, p + vec2i(1, 0)), 0) + textureLoad(source, min(last, p + vec2i(1)), 0));
}`;
const part = `${corner}
@fragment fn passPixel(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let c = textureLoad(source, vec2i(at.xy), 0); return vec4f(c.rgb / max(c.a, 1e-5), c.a);
}`;

async function open() {
  const { create, globals } = await import("webgpu");
  gpu = create([]);
  const adapter = await gpu.requestAdapter({ powerPreference: "high-performance" });
  if (!adapter) throw Error("There is no WebGPU adapter");
  software = !!adapter.info?.isFallbackAdapter;
  device = await adapter.requestDevice();
  const opened = device;
  device.lost.then(info => {
    if (device !== opened) return;
    lost = info.message || "GPU device lost";
    for (const client of clients) {
      client.stale = client.resident.size > 0;
      client.resident.clear();
    }
    pipelines.clear();
  });
  flags = globals;
  works = true;
  smoothly = device.createSampler({ magFilter: "linear", minFilter: "linear", mipmapFilter: "linear" });
  blank = target(1, 1);
}

const storage = format => format === "r32f" ? "r32float" : format === "rgba16f" ? "rgba16float" : "rgba8unorm";
const sampled = format => ({ texture: { sampleType: format === "r32f" ? "unfilterable-float" : "float" } });

async function pipeline(code, job) {
  const { entry, formats = [], targets = [], corners } = job ?? {};
  const mesh = !!corners;
  const key = JSON.stringify([code, entry, job?.buffers?.length, job?.mipmaps, mesh, formats, targets.map(t => t.format)]);
  const hit = pipelines.get(key);
  if (hit) {
    pipelines.delete(key);
    pipelines.set(key, hit);
    return hit;
  }
  device.pushErrorScope("validation");
  let made;
  try {
    const module = device.createShaderModule({ code });
    const { VERTEX, FRAGMENT, COMPUTE } = flags.GPUShaderStage;
    const bindings = entry ? [
      ...job.buffers.map(() => ({ buffer: { type: "read-only-storage" } })),
      ...targets.map(t => ({ storageTexture: { format: storage(t.format) } })),
      ...(job.mipmaps ? [{ sampler: {} }] : []), ...formats.map(sampled),
    ] : job ? [{ buffer: { type: "uniform" } }, { sampler: {} }, ...formats.map(sampled)] : [sampled("rgba8")];
    const layout = device.createBindGroupLayout({ entries: bindings.map((spec, binding) => ({
      binding, visibility: entry ? COMPUTE : binding === 0 && job ? VERTEX | FRAGMENT : FRAGMENT, ...spec,
    })) });
    const groups = device.createPipelineLayout({ bindGroupLayouts: [layout] });
    if (entry) {
      made = device.createComputePipeline({ layout: groups, compute: { module, entryPoint: entry } });
    } else made = device.createRenderPipeline({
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
      fragment: { module, entryPoint: "passPixel", targets: [{ format: "rgba8unorm" }] },
    });
  } finally {
    const error = await device.popErrorScope();
    if (error) throw Error("WGSL: " + error.message.replace(/\bgemma\d+_/g, ""));
  }
  if (pipelines.size === 128) pipelines.delete(pipelines.keys().next().value);
  pipelines.set(key, made);
  return made;
}

function target(width, height, more = {}) {
  const { GPUTextureUsage: usage } = flags;
  return device.createTexture({
    size: [width, height], format: "rgba8unorm", ...more,
    usage: more.sampleCount ? usage.RENDER_ATTACHMENT : usage.TEXTURE_BINDING | usage.RENDER_ATTACHMENT | usage.STORAGE_BINDING | usage.COPY_SRC | usage.COPY_DST,
  });
}

function paint(encoder, to, program, resources, mesh) {
  const entries = resources.map((resource, binding) => ({ binding, resource }));
  const group = device.createBindGroup({ layout: program.getBindGroupLayout(0), entries });
  const run = encoder.beginRenderPass(mesh ? {
    colorAttachments: [{ view: mesh.color.createView(), resolveTarget: to.createView(), loadOp: "clear", storeOp: "discard" }],
    depthStencilAttachment: { view: mesh.depth.createView(), depthClearValue: 1, depthLoadOp: "clear", depthStoreOp: "discard" },
  } : { colorAttachments: [{ view: to.createView ? to.createView() : to, loadOp: "clear", storeOp: "store" }] });
  run.setPipeline(program);
  run.setBindGroup(0, group);
  if (mesh) run.setVertexBuffer(0, mesh.corners);
  if (!mesh || mesh.count) run.draw(mesh ? mesh.count : 3);
  run.end();
}

const refused = Error("No hardware WebGPU adapter"), forgotten = Error("The GPU device was lost");
const full = Error("The graphics card has too little free memory for this picture.");
async function render(job) {
  if (lost) device = lost = undefined;
  if (!device) await open();
  if (job.hardware && software) throw refused;
  device.pushErrorScope("out-of-memory");
  device.pushErrorScope("validation");
  const spent = [];
  try {
    await encode(job, spent);
  } finally {
    const error = await device.popErrorScope(), short = await device.popErrorScope();
    for (const item of spent) item.destroy();
    if (short) throw full;
    if (error || lost) throw Error(error?.message ?? lost);
  }
}

function forget(ids) {
  for (const id of ids) {
    resident.get(id)?.data.destroy();
    resident.delete(id);
  }
}

async function encode({ jobs, uploads, drop, read, pixels, bytes }, spent) {
  forget(drop);
  const { GPUBufferUsage: usage, GPUMapMode } = flags, encoder = device.createCommandEncoder();
  const joined = new Map(), pyramids = new Map();
  function put(id, data, straight = false) {
    const old = resident.get(id);
    if (old) spent.push(old.data);
    resident.set(id, { data, straight });
  }
  function buffer(data, kind, keep = false) {
    const resource = device.createBuffer({ size: Math.max(4, data.byteLength), usage: kind | usage.COPY_DST });
    device.queue.writeBuffer(resource, 0, data);
    if (!keep) spent.push(resource);
    return resource;
  }
  for (const { id, width, height, format, data } of uploads) {
    const raw = target(width, height, { format: storage(format) });
    let rgba = format === "rgba16f" ? Float16Array.from(data) : data;
    if (format === "r8") {
      rgba = new Uint8Array(4 * width * height).fill(255);
      data.forEach((n, i) => { rgba[4 * i] = rgba[4 * i + 1] = rgba[4 * i + 2] = n; });
    }
    device.queue.writeTexture({ texture: raw }, rgba, { bytesPerRow: rgba.byteLength / height }, [width, height]);
    put(id, raw, format === "rgba8");
  }
  for (const job of jobs) {
    const { width, height, code, numbers, inputs, corners, targets, entry } = job;
    const program = await pipeline(code, job), views = [];
    for (const id of inputs) {
      if (id === null) {
        views.push(blank.createView());
        continue;
      }
      const { data, straight } = resident.get(id);
      if (straight && !joined.has(id)) {
        const converted = target(data.width, data.height);
        paint(encoder, converted, await pipeline(join), [data.createView()]);
        joined.set(id, converted);
        spent.push(converted);
      }
      const source = joined.get(id) ?? data;
      const filtered = job.mipmaps && source.format === "rgba8unorm";
      if (filtered && !pyramids.has(id)) {
        const mipLevelCount = 1 + Math.floor(Math.log2(Math.max(data.width, data.height)));
        const pyramid = target(data.width, data.height, { mipLevelCount });
        encoder.copyTextureToTexture({ texture: source }, { texture: pyramid }, [data.width, data.height]);
        const level = baseMipLevel => pyramid.createView({ baseMipLevel, mipLevelCount: 1 });
        const shrink = await pipeline(halve);
        for (let i = 1; i < mipLevelCount; i++) paint(encoder, level(i), shrink, [level(i - 1)]);
        spent.push(pyramid);
        pyramids.set(id, pyramid);
      }
      views.push((filtered ? pyramids.get(id) : source).createView());
    }
    if (entry) {
      const resources = job.buffers.map(data => ({ buffer: buffer(data, usage.STORAGE) }));
      for (const { id, format } of targets) {
        const data = target(width, height, { format: storage(format) });
        put(id, data, format === "rgba8");
        resources.push(data.createView());
      }
      if (job.mipmaps) resources.push(smoothly);
      const group = device.createBindGroup({
        layout: program.getBindGroupLayout(0),
        entries: resources.concat(views).map((resource, binding) => ({ binding, resource })),
      });
      const run = encoder.beginComputePass();
      run.setPipeline(program);
      run.setBindGroup(0, group);
      run.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
      run.end();
      continue;
    }
    const to = target(width, height), values = buffer(numbers, usage.UNIFORM);
    let mesh;
    if (corners) {
      const [color, depth] = ["rgba8unorm", "depth32float"].map(format => target(width, height, { format, sampleCount: samples }));
      if (corners.data) put(corners.id, buffer(corners.data, usage.VERTEX, true));
      mesh = { corners: resident.get(corners.id).data, count: corners.count, color, depth };
      spent.push(color, depth);
    }
    paint(encoder, to, program, [{ buffer: values }, smoothly, ...views], mesh);
    put(targets[0].id, to);
  }
  const { data: from, straight } = resident.get(read), { width, height } = from;
  const line = bytes / height, row = Math.ceil(line / 256) * 256;
  let out = from;
  if (!straight && from.format === "rgba8unorm") {
    out = target(width, height);
    paint(encoder, out, await pipeline(part), [from.createView()]);
    spent.push(out);
  }
  const copy = device.createBuffer({ size: row * height, usage: usage.COPY_DST | usage.MAP_READ });
  encoder.copyTextureToBuffer({ texture: out }, { buffer: copy, bytesPerRow: row }, [width, height]);
  device.queue.submit([encoder.finish()]);
  spent.push(copy);
  await copy.mapAsync(GPUMapMode.READ);
  const data = new Uint8Array(copy.getMappedRange());
  if (row === line) pixels.set(data.subarray(0, bytes));
  else for (let y = 0; y < height; y++) pixels.set(data.subarray(y * row, y * row + line), y * line);
  copy.unmap();
}

async function answer(client, data) {
  if (client.closed) return;
  ({ resident } = client);
  if (data.release) return forget(data.release);
  const { flag, message } = data, { stale } = client;
  client.stale = false;
  let status = 1;
  try {
    if (stale) throw forgotten;
    await render(data);
    if (software) status = 2;
  } catch (error) {
    message.fill(0);
    new TextEncoder().encodeInto(String(error.message ?? error), message);
    status = error === refused ? -3 : error === forgotten ? -4 : error === full ? -5 : works ? -1 : -2;
    for (const { data } of resident.values()) data.destroy();
    resident.clear();
    client.stale = false;
  }
  Atomics.store(flag, 0, status);
  Atomics.notify(flag, 0);
  if (Atomics.load(flag, 1)) client.port.postMessage(null);
}

function listen(port) {
  const client = { port, resident: new Map(), stale: false, closed: false };
  clients.add(client);
  port.onmessage = ({ data }) => {
    if (data.port) return listen(data.port);
    turn = turn.then(() => answer(client, data));
  };
  port.addEventListener("close", () => {
    client.closed = true;
    turn = turn.then(() => {
      for (const { data } of client.resident.values()) data.destroy();
      clients.delete(client);
    });
  });
}
listen(self);
