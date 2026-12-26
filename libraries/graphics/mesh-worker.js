import { corner } from "./corner.js";
import { smoothing } from "./smoothing.js";

const columns = [["float32x3", 12], ["float32x3", 12], ["float32x2", 8], ["float32", 4], ["float32x3", 12]], tints = 4, wires = 6;
const [node, least, most] = [16, 2 ** 18, 2 ** 23], format = "depth32float";
const { ceil, floor, log2, max, min } = Math, kits = new WeakMap(), serials = new WeakMap(), sheets = new WeakMap();
let serial = 0, room = least;
export const nearestLevels = 8;
const nearestCode = `${corner}@group(0) @binding(0) var above: texture_depth_2d;
@fragment fn nearest(@builtin(position) at: vec4f) -> @builtin(frag_depth) f32 {
  let p = 2u * vec2u(at.xy);
  return max(max(textureLoad(above, p, 0), textureLoad(above, p + vec2u(1, 0), 0)), max(textureLoad(above, p + vec2u(0, 1), 0), textureLoad(above, p + 1u, 0)));
}`;

function kitOf({ device, flags, smoothly }) {
  if (kits.has(device)) return kits.get(device);
  const { GPUShaderStage: { VERTEX, FRAGMENT }, GPUBufferUsage: usage, GPUTextureUsage: use } = flags;
  const layout = (...list) => device.createBindGroupLayout({ entries: list.map((spec, binding) => ({ binding, visibility: FRAGMENT, ...spec })) });
  const read = { buffer: { type: "read-only-storage" } }, write = { buffer: { type: "storage" } }, visibility = VERTEX | FRAGMENT;
  const kit = {
    view: layout({ visibility, buffer: { type: "uniform" } }, { visibility, ...read }, read, read,
      { sampler: {} }, { sampler: { type: "comparison" } }, { texture: { sampleType: "depth", viewDimension: "2d-array" } }, { sampler: {} }, { texture: {} }, { texture: {} }, { texture: { sampleType: "unfilterable-float" } }),
    skin: layout({ texture: {} }, ...Array(1 + wires).fill({ visibility: VERTEX, ...read })),
    layers: layout(write, write, { texture: { sampleType: "depth", multisampled: true } }),
    level: layout({ texture: { sampleType: "depth" } }),
    gather: layout({ buffer: { type: "uniform" } }, read, read, { texture: { sampleType: "depth", multisampled: true } }),
    smooth: layout({ texture: { sampleType: "unfilterable-float", multisampled: true } }, { texture: { sampleType: "depth", multisampled: true } }),
    samplers: [smoothly, device.createSampler({ compare: "greater-equal", magFilter: "linear", minFilter: "linear" })],
    tiled: device.createSampler({ magFilter: "linear", minFilter: "linear", mipmapFilter: "linear", addressModeU: "repeat", addressModeV: "repeat" }),
    open: device.createTexture({ size: [1, 1], format, usage: use.TEXTURE_BINDING | use.RENDER_ATTACHMENT }).createView({ dimension: "2d-array" }),
    zeros: device.createBuffer({ size: 16, usage: usage.VERTEX }),
    ones: device.createBuffer({ size: 16, usage: usage.VERTEX | usage.STORAGE | usage.COPY_DST }),
    still: device.createBuffer({ size: 80, usage: usage.STORAGE | usage.COPY_DST }),
    owns: new Map(),
    ownOf({ images, lists }) {
      const key = images.length + "," + lists.length;
      if (!kit.owns.has(key)) kit.owns.set(key, layout({ buffer: { type: "uniform" } }, ...images.map(() => ({ texture: {} })), ...lists.map(() => read)));
      return kit.owns.get(key);
    },
  };
  device.queue.writeBuffer(kit.ones, 0, Float32Array.of(1, 1, 1, 1));
  device.queue.writeBuffer(kit.still, 0, Float32Array.of(1, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0));
  kits.set(device, kit);
  return kit;
}

function layersOf(thing) {
  if (!sheets.has(thing)) sheets.set(thing, thing.createView({ dimension: "2d-array" }));
  return sheets.get(thing);
}

export async function drawMeshes(card, batch, { pictures }, job, targets, again) {
  const { device, flags, known, surface, memory, filled, numbers, filtered, look, face, group, fit, blank, cut, full } = card, kit = kitOf(card);
  const { width, height, inputs, views, parts, samples } = job, { MAP_READ, COPY_DST, COPY_SRC, STORAGE, VERTEX } = flags.GPUBufferUsage;
  const goals = targets.map(({ thing }) => thing), colors = goals.filter(goal => goal.format !== format), early = parts.some(part => "ahead" in part);
  const stored = id => {
    const { item, fault = full } = pictures.get(id);
    if (!item) throw fault;
    return item.thing;
  };

  async function made(key, make) {
    const { made, fault } = await known(key, make);
    if (fault) throw { message: fault, program: job.program };
    return made;
  }
  async function moduleOf(code) {
    const module = await made(code, () => device.createShaderModule({ code }));
    if (!serials.has(module)) serials.set(module, ++serial);
    return module;
  }

  function pipeOf(part, module, stage) {
    const entry = part[stage], layered = stage === "layer", biased = early && stage === "solid";
    const formats = stage === "solid" ? colors.map(({ format }) => ({ format })) : [];
    const buffers = columns.map(([format, arrayStride], shaderLocation) => {
      const [kind, stride] = part.wide && shaderLocation === tints ? ["float32x4", 16] : [format, arrayStride];
      return { arrayStride: part.columns[shaderLocation] ? stride : 0, ...(part.each && { stepMode: "instance" }), attributes: [{ shaderLocation, offset: 0, format: kind }] };
    });
    buffers.push({ arrayStride: part.copied ? 0 : 4, stepMode: "instance", attributes: [{ shaderLocation: columns.length, offset: 0, format: "uint32" }] });
    const key = ["mesh", serials.get(module), part.vertex, entry, samples, layered, biased, part.wide, part.each, ...buffers.map(b => b.arrayStride), ...formats.map(f => f.format)];
    return made(key.join(), () => device.createRenderPipelineAsync({
      layout: device.createPipelineLayout({ bindGroupLayouts: [kit.view, kit.skin, ...(part.own === undefined ? [] : [kit.ownOf(job.own[part.own])]), ...(layered ? [kit.layers] : [])] }),
      vertex: { module, entryPoint: part.vertex, buffers },
      ...(entry && { fragment: { module, entryPoint: entry, targets: formats } }),
      multisample: { count: samples },
      depthStencil: { format, depthWriteEnabled: !layered, depthCompare: layered ? "always" : "greater", depthBias: Number(biased) },
    }));
  }

  const modules = [], skins = new Map(), pipes = new Map();
  for (const code of job.codes) modules.push(await moduleOf(code));
  async function viewsOf(places, sharp = false) {
    const views = [];
    for (const place of places) {
      const from = place === null ? null : pictures.get(inputs[place]);
      views.push(look(!from?.item ? blank : sharp ? from.item.thing : await filtered(batch, from)));
    }
    return views;
  }
  const skinOf = async ({ images, spots, wires: given = [] }) =>
    group(kit.skin, [...await viewsOf(images), { buffer: spots ? stored(spots) : kit.still }, ...Array.from({ length: wires }, (_, i) => ({ buffer: given[i] ? stored(given[i]) : kit.ones }))]);
  const owns = [];
  for (const own of job.own)
    owns.push(group(kit.ownOf(own), [await numbers(batch, own.numbers), ...await viewsOf(own.images), ...own.lists.map(id => ({ buffer: stored(id) }))]));
  async function stepsOf(stage) {
    const steps = [];
    for (const part of parts) {
      if (!(stage in part) || !part.runs.some(([, many]) => many)) continue;
      const skin = [part.spots, ...part.images, ...part.wires ?? []].join(), pipe = [part.code, stage, part.vertex, part[stage], part.wide, part.copied, ...part.columns.map(Boolean)].join();
      if (!skins.has(skin)) skins.set(skin, await skinOf(part));
      if (!pipes.has(pipe)) pipes.set(pipe, await pipeOf(part, modules[part.code], stage));
      steps.push({ ...part, skin: skins.get(skin), own: owns[part.own], args: part.args && stored(part.args), index: part.index && stored(part.index), pipe: pipes.get(pipe),
        buffers: part.columns.map((id, i) => id ? stored(id) : i === tints || part.each ? kit.ones : kit.zeros) });
    }
    return steps;
  }

  const shared = async (key, make) => {
    if (!batch.shared.has(key)) {
      const item = await make();
      batch.spent.push(item);
      batch.shared.set(key, item.thing);
    }
    return batch.shared.get(key);
  };
  const half = [ceil(width / 2), ceil(height / 2)], halved = (name, format) => shared([name, half].join(), () => surface(...half, format, { computed: true }));
  const dark = job.corners ? await halved("dark", "rg32float") : blank;
  const tables = job.tables.map(id => ({ buffer: stored(id) })), cast = pictures.get(inputs[job.sheet])?.item;
  const [sky, haze] = job.around ?? [null, null], around = [...await viewsOf([sky]), ...await viewsOf([haze], true)];
  const { item: picks } = await filled(job.picks, VERTEX), scenes = [];
  batch.spent.push(picks);
  for (const { values, area } of views) {
    const view = await numbers(batch, values);
    scenes.push({ area, view, scene: group(kit.view, [view, ...tables, ...kit.samplers, cast ? layersOf(cast.thing) : kit.open, kit.tiled, ...around, face(dark)]) });
  }
  function within([x, y, w, h]) {
    const left = max(0, floor(x)), top = max(0, floor(y));
    return [left, top, min(width, ceil(x + w)) - left, min(height, ceil(y + h)) - top];
  }
  function run(pass, steps, [x, y, w, h] = [0, 0, width, height], shown = [0]) {
    for (const at of shown) {
      const { area, scene } = scenes[at];
      pass.setBindGroup(0, scene);
      if (area) pass.setViewport(...area, 0, 1);
      pass.setScissorRect(...(area ? within(area) : [x, y, w, h]));
      let last;
      for (const { pipe, skin, own, args, index, buffers, count, instances, runs, copied } of steps) {
        const [from, many] = runs[at], times = copied ? instances : many;
        if (!many) continue;
        if (pipe !== last) pass.setPipeline(last = pipe);
        pass.setBindGroup(1, skin);
        if (own) pass.setBindGroup(2, own);
        buffers.forEach((buffer, i) => pass.setVertexBuffer(i, buffer));
        pass.setVertexBuffer(columns.length, picks.thing, 4 * from);
        if (index) pass.setIndexBuffer(index, "uint32");
        if (args) pass.drawIndirect(args, 0);
        else if (index) pass.drawIndexed(count, times);
        else pass.draw(count, times);
      }
    }
    pass.end();
  }

  async function castViews() {
    const module = await moduleOf(nearestCode), pipeline = await made("nearest", () => device.createRenderPipelineAsync({
      layout: device.createPipelineLayout({ bindGroupLayouts: [kit.level] }), vertex: { module, entryPoint: "passCorner" },
      fragment: { module, entryPoint: "nearest", targets: [] }, depthStencil: { format, depthWriteEnabled: true, depthCompare: "always" },
    }));
    for (const [layer, shown] of Map.groupBy(views.keys(), at => views[at].layer)) {
      if (again && shown.every(at => views[at].kept)) continue;
      const level = i => face(goals[0], i, layer);
      const begin = i => batch.encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: { view: level(i), depthClearValue: 0, depthLoadOp: "clear", depthStoreOp: "store" } });
      run(begin(0), solids, undefined, shown);
      for (let i = 1; i < nearestLevels; i++) {
        const pass = begin(i);
        pass.setPipeline(pipeline);
        pass.setBindGroup(0, group(kit.level, [level(i - 1)]));
        pass.draw(3);
        pass.end();
      }
    }
  }

  async function darken(view) {
    const module = await moduleOf(job.corners), deep = face(await halved("deep", "r32float")), rough = face(await halved("rough", "rg32float")), steps = [];
    async function plan(entryPoint, ...bound) {
      const pipe = await made([entryPoint, serials.get(module)].join(), () => device.createComputePipelineAsync({ layout: "auto", compute: { module, entryPoint } }));
      steps.push({ pipe, group: fit(pipe, [view, ...bound]) });
    }
    await plan("deepen", face(depth), null, deep);
    await plan("darken", null, deep, null, rough);
    await plan("calm", null, rough, null, face(dark));
    const pass = batch.encoder.beginComputePass();
    for (const { pipe, group } of steps) {
      pass.setPipeline(pipe);
      pass.setBindGroup(0, group);
      pass.dispatchWorkgroups(...half.map(n => ceil(n / 8)));
    }
    pass.end();
  }

  const solids = await stepsOf("solid");
  if (job.layers) return castViews();
  const veils = await stepsOf("layer"), hazy = veils.length > 0, many = samples > 1;
  const own = (format, sampleCount) =>
    shared([format, width, height, sampleCount].join(), () => surface(width, height, format, { sampleCount }));
  const drawn = many ? [await own(colors[0].format, samples)] : colors;
  const depth = await own(format, samples);
  if (early) run(batch.encoder.beginRenderPass({ colorAttachments: [],
    depthStencilAttachment: { view: face(depth), depthClearValue: 0, depthLoadOp: "clear", depthStoreOp: "store" } }), await stepsOf("ahead"));
  if (job.corners) await darken(scenes[0].view);
  run(batch.encoder.beginRenderPass({
    colorAttachments: drawn.map((thing, i) => ({ view: face(thing), loadOp: "clear", clearValue: [job.clear[i], 0, 0, 0], storeOp: "store" })),
    depthStencilAttachment: { view: face(depth), depthClearValue: 0, depthLoadOp: early ? "load" : "clear", depthStoreOp: "store" },
  }), solids);
  const { format: tint } = goals[0];
  const sheetOf = (module, entryPoint, layout, target, rest) => made([entryPoint, serials.get(module), tint].join(), () => device.createRenderPipelineAsync({
    layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }), vertex: { module, entryPoint: "passCorner" },
    fragment: { module, entryPoint, targets: [{ format: tint, ...target }] }, ...rest,
  }));
  async function smooth() {
    const pass = batch.encoder.beginRenderPass({ colorAttachments: [{ view: face(goals[0]), loadOp: "clear", storeOp: "store" }] });
    pass.setPipeline(await sheetOf(await moduleOf(smoothing), "soften", kit.smooth));
    pass.setBindGroup(0, group(kit.smooth, [face(drawn[0]), face(depth)]));
    pass.draw(3);
    pass.end();
  }
  if (!hazy) return many && smooth();

  const module = await moduleOf(corner + job.gather), over = { srcFactor: "one", dstFactor: "one-minus-src-alpha" };
  const laying = (entry, depthWriteEnabled, depthCompare) => sheetOf(module, entry, kit.gather, { blend: { color: over, alpha: over } },
    { multisample: { count: samples }, depthStencil: { format, depthWriteEnabled, depthCompare } });
  const evenly = await laying("gather", true, "always"), each = await laying("gatherEach", false, "equal");
  const wide = await numbers(batch, Uint32Array.of(width)), under = await shared("under" + [width, height], () => surface(width, height, format, { sampleCount: samples }));
  batch.encoder.copyTextureToTexture({ texture: depth }, { texture: under }, [width, height]);
  const length = 4 * (width * height + 1);
  const heads = await shared("heads" + length, () => memory(length, STORAGE | COPY_SRC | COPY_DST));
  const tally = await shared("tally", () => memory(4, MAP_READ | COPY_DST));
  let heap;
  async function widen(size) {
    for (; ; size /= 2) try {
      heap = await shared("heap" + size, () => memory(node * size, STORAGE, size > least));
      return room = size;
    } catch (error) {
      if (error !== full || size <= least) throw error;
    }
  }
  async function count(top, rows) {
    batch.encoder.clearBuffer(heads);
    const pass = batch.encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: { view: face(depth), depthReadOnly: true } });
    pass.setBindGroup(3, group(kit.layers, [{ buffer: heads, size: length }, { buffer: heap }, face(depth)]));
    run(pass, veils, [0, top, width, rows]);
    batch.encoder.copyBufferToBuffer(heads, 0, tally, 0, 4);
    cut(batch);
    await tally.mapAsync(flags.GPUMapMode.READ);
    const [found] = new Uint32Array(tally.getMappedRange(0, 4));
    tally.unmap();
    return found;
  }
  async function pile(top, rows) {
    const had = room, found = await count(top, rows);
    if (found > had) {
      if (had < most) await widen(min(most, 2 ** ceil(log2(found))));
      if (room > had) return pile(top, rows);
      if (rows > 1) {
        const half = rows >> 1;
        await pile(top, half);
        return pile(top + half, rows - half);
      }
    }
    const pass = batch.encoder.beginRenderPass({ colorAttachments: [{ view: face(drawn[0]), loadOp: "load", storeOp: "store" }],
      depthStencilAttachment: { view: face(depth), depthLoadOp: "load", depthStoreOp: "store" } });
    pass.setBindGroup(0, group(kit.gather, [wide, { buffer: heads, size: length }, { buffer: heap }, face(under)]));
    pass.setScissorRect(0, top, width, rows);
    pass.setPipeline(evenly);
    pass.draw(3);
    pass.setViewport(0, 0, width, height, 1, 1);
    pass.setPipeline(each);
    pass.draw(3);
    pass.end();
    return found;
  }
  await widen(room);
  const found = await pile(0, height);
  if (found < room / 4) room = max(least, room / 2);
  await smooth();
}
