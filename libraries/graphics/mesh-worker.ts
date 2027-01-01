import type { Table, Vector2, Vector4 } from "@gemma/core";
import { corner } from "./corner.ts";
import { foresee } from "./foresee.ts";
import { sizesOf } from "./plan.ts";
import { smoothing } from "./smoothing.ts";
import type { Batch, Client, Item, Painting, Placing, Tools } from "./pass-worker.ts";

export interface View { readonly values: Float32Array; readonly area?: Vector4; readonly layer?: number; readonly levels?: number; readonly kept?: boolean }
export type Run = readonly [first: number, many: number, coarse?: number];
interface Stages { readonly over?: string; readonly ahead?: string | null; readonly solid?: string | null; readonly lay?: string | null; readonly peel?: string | null; readonly blend?: string | null; readonly thin?: string | null }
export interface Part<C = number> extends Stages {
  readonly code: number; readonly vertex: string; readonly constants?: Table<number>; readonly own?: number;
  readonly columns: readonly (C | null)[]; readonly levels?: readonly { readonly index: C; readonly count: number }[]; readonly spots?: C | null; readonly args?: C | null; readonly wires?: readonly (C | null)[] | null;
  readonly images: readonly (number | null)[]; readonly wide?: boolean; readonly wrapped?: boolean | "across"; readonly each?: boolean; readonly copied?: boolean;
  readonly count: number; readonly instances: number; readonly runs: readonly Run[];
}
export interface Own<C = number> { readonly numbers: Float32Array; readonly images: readonly (number | null)[]; readonly lists: readonly C[] }
export interface Meshing<C = number> {
  readonly codes: readonly string[]; readonly tables: readonly C[]; readonly parts: readonly Part<C>[]; readonly own: readonly Own<C>[]; readonly views: readonly View[]; readonly picks: Uint32Array;
  readonly samples: number; readonly clear: readonly number[]; readonly sheet: number | null; readonly around?: readonly [number | null, number | null];
  readonly gather?: string; readonly corners?: string | null; readonly layers?: number;
}
type Spec = Omit<GPUBindGroupLayoutEntry, "binding" | "visibility"> & { readonly visibility?: number };
interface Scene { readonly area?: Vector4; readonly view: GPUBufferBinding; readonly scene: GPUBindGroup }
interface Tile { readonly left: number; readonly top: number; readonly own: Vector4; readonly last: Vector2; readonly scenes: Scene[] }
interface Step extends Pick<Part, "count" | "instances" | "runs" | "copied"> {
  readonly pipe: GPURenderPipeline | undefined; readonly skin: GPUBindGroup | undefined; readonly own: GPUBindGroup | undefined; readonly args: GPUBuffer | undefined; readonly buffers: readonly GPUBuffer[];
  readonly levels?: readonly { readonly index: GPUBuffer; readonly count: number }[];
}
const columns = [["float32x3", 12], ["float32x3", 12], ["float32x2", 8], ["float32", 4], ["float32x3", 12]] as const, tints = 4, wires = 6;
const [node, least, most] = [16, 2 ** 18, 2 ** 23], format = "depth32float";
const largest = 4096 * 2400, smallest = 2 ** 20, rim = 2, weights = { plain: 48, hazy: 84 };
const { ceil, floor, log2, max, min } = Math, kits = new WeakMap<GPUDevice, ReturnType<typeof makeKit>>(), serials = new WeakMap<GPUShaderModule, number>(), sheets = new WeakMap<GPUTexture, GPUTextureView>();
let serial = 0, room = least;
export const nearestLevels = 10;
const thinning: GPUColorTargetState = { format: "r16float", blend: { color: { srcFactor: "zero", dstFactor: "one-minus-src" }, alpha: { srcFactor: "zero", dstFactor: "one" } } };
const ranks = 4, over: GPUBlendComponent = { srcFactor: "one", dstFactor: "one-minus-src-alpha" };
const listsLayers = (device: GPUDevice, model: string) => device.limits.maxStorageBuffersInFragmentStage !== 0 && model !== "apple-paravirtual-device";
export const ownTextures = (device: GPUDevice, model: string) => device.limits.maxSampledTexturesPerShaderStage - (listsLayers(device, model) ? 8 : 13);
const nearestCode = `${corner}@group(0) @binding(0) var above: texture_depth_2d;
@fragment fn nearest(@builtin(position) at: vec4f) -> @builtin(frag_depth) f32 {
  let p = 2u * vec2u(at.xy);
  return max(max(textureLoad(above, p, 0), textureLoad(above, p + vec2u(1, 0), 0)), max(textureLoad(above, p + vec2u(0, 1), 0), textureLoad(above, p + 1u, 0)));
}`;

function makeKit({ device, flags }: Tools) {
  foresee(() => [nearestCode, smoothing]);
  const { GPUShaderStage: { VERTEX, FRAGMENT }, GPUBufferUsage: usage, GPUTextureUsage: use } = flags;
  const layout = (...list: readonly Spec[]) => device.createBindGroupLayout({ entries: list.map((spec, binding) => ({ binding, visibility: FRAGMENT, ...spec })) });
  const read: Spec = { buffer: { type: "read-only-storage" } }, write: Spec = { buffer: { type: "storage" } }, visibility = VERTEX | FRAGMENT;
  const fine: GPUSamplerDescriptor = { magFilter: "linear", minFilter: "linear", mipmapFilter: "linear", maxAnisotropy: 16 };
  const owns = new Map<string, GPUBindGroupLayout>();
  const kit = {
    view: layout({ visibility, buffer: { type: "uniform" } }, { visibility, ...read }, read, read,
      { sampler: {} }, { sampler: { type: "comparison" } }, { texture: { sampleType: "depth", viewDimension: "2d-array" } }, { sampler: {} }, { texture: {} }, { texture: {} }, { texture: { sampleType: "unfilterable-float" } }),
    skin: layout({ texture: {} }, ...Array.from({ length: 1 + wires }, () => ({ visibility: VERTEX, ...read })), { texture: {} }, { texture: {} }, { sampler: {} }, { sampler: {} }),
    layers: layout(write, write, { texture: { sampleType: "depth", multisampled: true } }),
    peels: layout({ buffer: { type: "uniform" } }, { texture: { sampleType: "depth", multisampled: true } }, { texture: { sampleType: "depth" } }, { texture: { sampleType: "depth" } }),
    level: layout({ texture: { sampleType: "depth" } }),
    veils: layout({ texture: { sampleType: "depth" } }, { texture: { sampleType: "unfilterable-float" } }),
    gather: layout({ buffer: { type: "uniform" } }, read, read, { texture: { sampleType: "depth", multisampled: true } }),
    smooth: layout({ texture: { sampleType: "unfilterable-float", multisampled: true } }, { texture: { sampleType: "depth", multisampled: true } }, { buffer: { type: "uniform" } }),
    samplers: [device.createSampler(fine), device.createSampler({ compare: "greater-equal", magFilter: "linear", minFilter: "linear" })],
    across: device.createSampler({ ...fine, addressModeU: "repeat" }),
    tiled: device.createSampler({ ...fine, addressModeU: "repeat", addressModeV: "repeat" }),
    open: device.createTexture({ size: [1, 1], format, usage: use.TEXTURE_BINDING | use.RENDER_ATTACHMENT }).createView({ dimension: "2d-array" }),
    unpeeled: device.createTexture({ size: [1, 1], format, usage: use.TEXTURE_BINDING | use.RENDER_ATTACHMENT }).createView(),
    zeros: device.createBuffer({ size: 16, usage: usage.VERTEX }),
    ones: device.createBuffer({ size: 16, usage: usage.VERTEX | usage.STORAGE | usage.COPY_DST }),
    still: device.createBuffer({ size: 80, usage: usage.STORAGE | usage.COPY_DST }),
    ownOf(own: Own) {
      const key = sizesOf(own), { images, lists } = own;
      let made = owns.get(key);
      if (!made) owns.set(key, made = layout({ buffer: { type: "uniform" } }, ...images.map(() => ({ texture: {} })), ...lists.map(() => read)));
      return made;
    },
  };
  device.queue.writeBuffer(kit.ones, 0, Float32Array.of(1, 1, 1, 1));
  device.queue.writeBuffer(kit.still, 0, Float32Array.of(1, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0));
  return kit;
}
function kitOf(tools: Tools) {
  let kit = kits.get(tools.device);
  if (!kit) kits.set(tools.device, kit = makeKit(tools));
  return kit;
}

function layersOf(thing: GPUTexture) {
  let view = sheets.get(thing);
  if (!view) sheets.set(thing, view = thing.createView({ dimension: "2d-array" }));
  return view;
}

function tilesOf(width: number, height: number, most: number) {
  const counts = [1, 1], step = (whole: number, count: number) => count === 1 ? whole : 8 * ceil(whole / count / 8), side = (whole: number, count: number) => count === 1 ? whole : min(whole, step(whole, count) + 2 * rim);
  const sides = () => [side(width, counts[0]), side(height, counts[1])];
  for (let [wide, high] = sides(); wide * high > most; [wide, high] = sides()) counts[Number(high > wide)]++;
  const [wide, high] = sides(), [right, down] = [step(width, counts[0]), step(height, counts[1])], tiles: Tile[] = [];
  for (let y = 0; y < height; y += down) for (let x = 0; x < width; x += right) {
    const left = max(0, x - rim), top = max(0, y - rim);
    tiles.push({ left, top, own: [x, y, min(right, width - x), min(down, height - y)], last: [min(wide, width - left) - 1, min(high, height - top) - 1], scenes: [] });
  }
  return { wide, high, tiles };
}

export async function drawMeshes(card: Tools, batch: Batch, { pictures }: Client, job: Placing & Painting & Meshing, targets: readonly Item<GPUTexture>[], again: boolean) {
  const { device, flags, known, ready, surface, memory, filled, numbers, filtered, flat, look, face, group, fit, blank, cut, back, full, tight } = card, kit = kitOf(card);
  const { width, height, inputs, views, parts, samples, gather = "", corners: cornering } = job, { MAP_READ, COPY_DST, COPY_SRC, STORAGE, VERTEX } = flags.GPUBufferUsage;
  const listed = !parts.some(part => part.over) && listsLayers(device, card.model), stages = ["ahead", "solid", "over", "thin", ...listed ? ["lay"] as const : ["peel", "blend"] as const] as const;
  const many = samples > 1, hazy = parts.some(part => "lay" in part && part.runs.some(([, many]) => many));
  let share = many ? largest : Infinity;
  while (many && share > smallest && tight(weights[hazy ? "hazy" : "plain"] * min(share, width * height))) share /= 2;
  const { wide, high, tiles } = tilesOf(width, height, share), tiled = tiles.length > 1;
  const goals = targets.map(({ thing }) => thing), colors = goals.filter(goal => goal.format !== format), early = !job.layers && parts.some(part => "ahead" in part), veiled = parts.some(part => "thin" in part);
  const stored = (id: number) => {
    const found = pictures.get(id);
    if (!found?.binding) throw found?.fault ?? full;
    return found.item.thing;
  };

  const made = <T extends GPURenderPipeline | GPUComputePipeline | GPUShaderModule>(key: string, make: () => Promise<T> | T) => ready(known(key, make), job.program);
  async function moduleOf(code: string) {
    const module = await made(code, () => device.createShaderModule({ code }));
    if (!serials.has(module)) serials.set(module, ++serial);
    return module;
  }

  function pipeOf(part: Part, module: GPUShaderModule, stage: keyof Stages) {
    const between = stage === "over" && hazy;
    const entry = between ? "between" : part[stage], count = stage === "peel" ? 1 : samples, after = early && stage === "solid", writes = stage === "ahead" || stage === "peel" || stage === "solid" && !(after && "ahead" in part);
    const formats: GPUColorTargetState[] = stage === "thin" ? [thinning] : stage === "solid" ? colors.map(({ format }) => ({ format })) : stage === "blend" || stage === "over" ? [{ format: tint, blend: { color: over, alpha: over } }] : [];
    const buffers = columns.map(([format, arrayStride], shaderLocation): GPUVertexBufferLayout => {
      const [kind, stride] = part.wide && shaderLocation === tints ? ["float32x4", 16] as const : [format, arrayStride];
      return { arrayStride: part.columns[shaderLocation] ? stride : 0, ...(part.each && { stepMode: "instance" }), attributes: [{ shaderLocation, offset: 0, format: kind }] };
    });
    buffers.push({ arrayStride: part.copied ? 0 : 4, stepMode: "instance", attributes: [{ shaderLocation: columns.length, offset: 0, format: "uint32" }] });
    const key = ["mesh", serials.get(module), part.vertex, entry, count, writes, after, part.wide, part.each, part.own === undefined ? "" : sizesOf(job.own[part.own]), ...buffers.map(b => b.arrayStride), ...formats.map(f => f.format), JSON.stringify(part.constants)], { constants } = part;
    return made(key.join(), () => device.createRenderPipelineAsync({
      layout: device.createPipelineLayout({ bindGroupLayouts: [kit.view, kit.skin, ...(part.own === undefined ? [] : [kit.ownOf(job.own[part.own])]), ...(stage === "lay" ? [kit.layers] : stage === "peel" || stage === "blend" || between ? [kit.peels] : [])] }),
      vertex: { module, entryPoint: part.vertex, buffers, constants },
      ...(entry && { fragment: { module, entryPoint: entry, targets: formats, constants } }),
      multisample: { count },
      depthStencil: { format, depthWriteEnabled: writes, depthCompare: stage === "lay" ? "always" : after ? "greater-equal" : "greater" },
    }));
  }

  const modules = await Promise.all(job.codes.map(moduleOf)), skins = new Map<string, GPUBindGroup>(), pipes = new Map<string, Promise<GPURenderPipeline>>(), { format: tint } = goals[0];
  const nameOf = (part: Part, stage: keyof Stages) => [part.code, stage, part.vertex, part[stage], part.wide, part.copied, JSON.stringify(part.constants), ...part.columns.map(Boolean)].join();
  for (const stage of stages) for (const part of parts) {
    const name = nameOf(part, stage);
    if (stage in part && !pipes.has(name)) pipes.set(name, pipeOf(part, modules[part.code], stage));
  }
  async function cornerOf(entryPoint: string) {
    const module = await moduleOf(cornering ?? "");
    return made([entryPoint, serials.get(module)].join(), () => device.createComputePipelineAsync({ layout: "auto", compute: { module, entryPoint } }));
  }
  async function sheetOf(code: string, entryPoint: string, layout: GPUBindGroupLayout, target?: Partial<GPUColorTargetState> | null, rest?: Partial<GPURenderPipelineDescriptor>) {
    const module = await moduleOf(code);
    return made([entryPoint, serials.get(module), tint].join(), () => device.createRenderPipelineAsync({
      layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }), vertex: { module, entryPoint: "gemmaCorner" },
      fragment: { module, entryPoint, targets: target === null ? [] : [{ format: tint, ...target }] }, ...rest,
    }));
  }
  const softer = () => sheetOf(smoothing, "soften", kit.smooth);
  const laying = (entry: string, depthWriteEnabled: boolean, depthCompare: GPUCompareFunction) => sheetOf(corner + gather, entry, kit.gather, { blend: { color: over, alpha: over } },
    { multisample: { count: samples }, depthStencil: { format, depthWriteEnabled, depthCompare } });
  const evenly = () => laying("gather", true, "always"), each = () => laying("gatherEach", false, "equal");
  Promise.allSettled([...pipes.values(), ...(cornering ? ["deepen", "darken", "calm"].map(cornerOf) : []), ...(many ? [softer()] : []), ...(listed && parts.some(part => "lay" in part) ? [evenly(), each()] : [])]);
  async function viewsOf(places: readonly (number | null)[], sharp = false) {
    const views = [];
    for (const place of places) {
      const id = place === null ? null : inputs[place], from = id === null ? null : flat(pictures.get(id));
      views.push(!from ? look(blank) : sharp ? look(from.item.thing) : await filtered(batch, from));
    }
    return views;
  }
  async function skinOf({ images: [art, fine = null, relief = null], wrapped, spots, wires: given }: Part) {
    const [first, ...more] = await viewsOf([art, fine, relief]), lookup = wrapped === "across" ? kit.across : kit.samplers[0];
    return group(kit.skin, [first, { buffer: spots ? stored(spots) : kit.still }, ...Array.from({ length: wires }, (_, i) => {
      const wire = given?.[i];
      return { buffer: wire ? stored(wire) : kit.ones };
    }), ...more, wrapped === true ? kit.tiled : lookup, lookup]);
  }
  const owns: GPUBindGroup[] = [];
  for (const own of job.own)
    owns.push(group(kit.ownOf(own), [await numbers(batch, own.numbers), ...await viewsOf(own.images), ...own.lists.map(id => ({ buffer: stored(id) }))]));
  async function stepsOf(stage: keyof Stages) {
    const steps: Step[] = [];
    for (const part of parts) {
      if (!(stage in part) || !part.runs.some(([, many]) => many)) continue;
      const skin = [part.wrapped, part.spots, ...part.images, ...part.wires ?? []].join();
      if (!skins.has(skin)) skins.set(skin, await skinOf(part));
      steps.push({ ...part, skin: skins.get(skin), own: part.own === undefined ? undefined : owns[part.own], args: part.args ? stored(part.args) : undefined, levels: part.levels?.map(({ index, count }) => ({ index: stored(index), count })), pipe: await pipes.get(nameOf(part, stage)),
        buffers: part.columns.map((id, i) => id ? stored(id) : i === tints || part.each ? kit.ones : kit.zeros) });
    }
    return steps;
  }

  const shared = async <T extends GPUTexture | GPUBuffer>(key: string, make: () => Promise<Item<T>>) => {
    let thing = batch.shared.get(key) as T | undefined;
    if (!thing) {
      const item = await make();
      batch.spent.push(item);
      batch.shared.set(key, thing = item.thing);
    }
    return thing;
  };
  const half: Vector2 = [ceil(width / 2), ceil(height / 2)], halved = (name: string, format: GPUTextureFormat) => shared([name, half].join(), () => surface(...half, format, { computed: true }));
  const dark = cornering ? await halved("dark", "rg32float") : blank;
  const tables = job.tables.map(id => ({ buffer: stored(id) })), sheet = job.sheet === null ? null : inputs[job.sheet], cast = sheet === null ? null : flat(pictures.get(sheet));
  const [sky, haze] = job.around ?? [null, null], around = [...await viewsOf([sky]), ...await viewsOf([haze], true)];
  const { item: picks } = await filled(job.picks, VERTEX);
  batch.spent.push(picks);
  for (const tile of tiles) {
    for (const { values, area } of views) {
      const placed = values.slice();
      if (tiled) placed.set([wide, tile.left, tile.top], values.length - 3);
      const view = await numbers(batch, placed);
      tile.scenes.push({ area, view, scene: group(kit.view, [view, ...tables, ...kit.samplers, cast ? layersOf(cast.item.thing) : kit.open, kit.tiled, ...around, face(dark)]) });
    }
  }
  function within([x, y, w, h]: Vector4): Vector4 {
    const left = max(0, floor(x)), top = max(0, floor(y));
    return [left, top, min(width, ceil(x + w)) - left, min(height, ceil(y + h)) - top];
  }
  function trace(pass: GPURenderPassEncoder, { scenes, left, top }: Tile, steps: readonly Step[], { from = 0, rows = high, shown = [0] }: { readonly from?: number; readonly rows?: number; readonly shown?: readonly number[] } = {}) {
    for (const at of shown) {
      const { area, scene } = scenes[at], port: Vector4 = area ?? [-left, -top, width, height], clip: Vector4 = area ? within(area) : [0, from, wide, rows];
      pass.setBindGroup(0, scene);
      if (area || tiled) pass.setViewport(...port, 0, 1);
      pass.setScissorRect(...clip);
      let last;
      for (const { pipe, skin, own, args, levels, buffers, count, instances, runs, copied } of steps) {
        const [first, seen, coarse] = runs[at], times = copied ? instances : seen, level = coarse === undefined ? undefined : levels?.[coarse];
        if (!seen || !pipe) continue;
        if (pipe !== last) pass.setPipeline(last = pipe);
        pass.setBindGroup(1, skin);
        if (own) pass.setBindGroup(2, own);
        buffers.forEach((buffer, i) => pass.setVertexBuffer(i, buffer));
        pass.setVertexBuffer(columns.length, picks.thing, 4 * first);
        if (level) pass.setIndexBuffer(level.index, "uint32");
        if (args) pass.drawIndirect(args, 0);
        else if (level) pass.drawIndexed(level.count, times);
        else pass.draw(count, times);
      }
    }
  }
  function run(pass: GPURenderPassEncoder, ...given: [Tile, readonly Step[], Parameters<typeof trace>[3]?]) {
    trace(pass, ...given);
    pass.end();
  }

  async function castViews(layers: number) {
    const depthStencil: GPUDepthStencilState = { format, depthWriteEnabled: true, depthCompare: "always" };
    const nearest = await sheetOf(nearestCode, "nearest", kit.level, null, { depthStencil }), fronts = await stepsOf("ahead"), veils = await stepsOf("thin");
    const begin = (view: GPUTextureView) => batch.encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: { view, depthClearValue: 0, depthLoadOp: "clear", depthStoreOp: "store" } });
    function fill(view: GPUTextureView, pipe: GPURenderPipeline, layout: GPUBindGroupLayout, from: readonly GPUTextureView[]) {
      const pass = begin(view);
      pass.setPipeline(pipe);
      pass.setBindGroup(0, group(layout, from));
      pass.draw(3);
      pass.end();
    }
    async function veil(layer: number, shown: readonly number[]) {
      const [front, through] = [await shared("front", () => surface(width, height, format)), await shared("through", () => surface(width, height, thinning.format))].map(thing => face(thing));
      run(begin(front), tiles[0], fronts, { shown });
      run(batch.encoder.beginRenderPass({
        colorAttachments: [{ view: through, loadOp: "clear", clearValue: [1, 1, 1, 1], storeOp: "store" }], depthStencilAttachment: { view: face(goals[0], 0, layer), depthReadOnly: true },
      }), tiles[0], veils, { shown });
      fill(face(goals[0], 0, layer + layers / 2), await sheetOf(corner + gather, "gather", kit.veils, null, { depthStencil }), kit.veils, [front, through]);
    }
    for (const [layer, shown] of Map.groupBy(views.keys(), at => views[at].layer ?? 0)) {
      if (again && shown.every(at => views[at].kept)) continue;
      run(begin(face(goals[0], 0, layer)), tiles[0], solids, { shown });
      if (veiled) await veil(layer, shown);
      for (const own of veiled ? [layer, layer + layers / 2] : [layer])
        for (let i = 1; i < max(...shown.map(at => views[at].levels ?? 1)); i++) fill(face(goals[0], i, own), nearest, kit.level, [face(goals[0], i - 1, own)]);
    }
  }

  async function darken() {
    const deep = await halved("deep", "r32float"), rough = await halved("rough", "rg32float");
    async function plan(entryPoint: string, { scenes: [{ view }] }: Tile, [across, down]: Vector2, ...bound: readonly (GPUTextureView | null)[]) {
      const pipe = await cornerOf(entryPoint), pass = batch.encoder.beginComputePass();
      pass.setPipeline(pipe);
      pass.setBindGroup(0, fit(pipe, [view, ...bound]));
      pass.dispatchWorkgroups(ceil(across / 8), ceil(down / 8));
      pass.end();
    }
    for (const tile of tiles) {
      await ahead(tile);
      await plan("deepen", tile, [ceil(wide / 2), ceil(high / 2)], face(depth), null, face(deep));
    }
    await plan("darken", tiles[0], half, null, face(deep), null, face(rough));
    await plan("calm", tiles[0], half, null, face(rough), null, face(dark));
    if (!tiled) return;
    cut(batch);
    back(batch, [deep, rough]);
  }

  const clouds = await stepsOf("over"), solids = [...await stepsOf("solid"), ...hazy ? [] : clouds];
  if (job.layers) return castViews(job.layers);
  const veils = await stepsOf(listed ? "lay" : "blend"), heralds = await stepsOf("ahead");
  const own = (format: GPUTextureFormat, sampleCount?: number) => shared([format, wide, high, sampleCount].join(), () => surface(wide, high, format, { sampleCount }));
  const drawn = many ? [await own(colors[0].format, samples)] : colors, depth = await own(format, samples);
  const ahead = (tile: Tile) => run(batch.encoder.beginRenderPass({ colorAttachments: [],
    depthStencilAttachment: { view: face(depth), depthClearValue: 0, depthLoadOp: "clear", depthStoreOp: "store" } }), tile, heralds);
  const fill = (tile: Tile) => run(batch.encoder.beginRenderPass({
    colorAttachments: drawn.map((thing, i) => ({ view: face(thing), loadOp: "clear", clearValue: [job.clear[i], 0, 0, 0], storeOp: "store" })),
    depthStencilAttachment: { view: face(depth), depthClearValue: 0, depthLoadOp: early ? "load" : "clear", depthStoreOp: "store" },
  }), tile, solids);
  if (cornering) await darken();
  if (!many) {
    if (early) ahead(tiles[0]);
    return fill(tiles[0]);
  }
  async function smooth(tile: Tile) {
    const pass = batch.encoder.beginRenderPass({ colorAttachments: [{ view: face(goals[0]), loadOp: tile === tiles[0] ? "clear" : "load", storeOp: "store" }] });
    pass.setPipeline(await softer());
    pass.setBindGroup(0, group(kit.smooth, [face(drawn[0]), face(depth), await numbers(batch, Int32Array.of(tile.left, tile.top, ...tile.last))]));
    pass.setScissorRect(...tile.own);
    pass.draw(3);
    pass.end();
  }
  async function overlay() {
    const line = await numbers(batch, Uint32Array.of(wide)), under = await shared("under" + [wide, high], () => surface(wide, high, format, { sampleCount: samples }));
    const length = 4 * (wide * high + 1);
    const heads = await shared("heads" + length, () => memory(length, STORAGE | COPY_SRC | COPY_DST));
    const tally = await shared("tally", () => memory(4, MAP_READ | COPY_DST));
    let heap: GPUBuffer;
    async function widen(size: number) {
      for (; ; size /= 2) try {
        heap = await shared("heap" + size, () => memory(node * size, STORAGE, size > least));
        return room = size;
      } catch (error) {
        if (error !== full || size <= least) throw error;
      }
    }
    async function count(tile: Tile, top: number, rows: number) {
      batch.encoder.clearBuffer(heads);
      const pass = batch.encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: { view: face(depth), depthReadOnly: true } });
      pass.setBindGroup(3, group(kit.layers, [{ buffer: heads, size: length }, { buffer: heap }, face(depth)]));
      run(pass, tile, veils, { from: top, rows });
      batch.encoder.copyBufferToBuffer(heads, 0, tally, 0, 4);
      cut(batch);
      await tally.mapAsync(flags.GPUMapMode.READ);
      const [found] = new Uint32Array(tally.getMappedRange(0, 4));
      tally.unmap();
      return found;
    }
    async function pile(tile: Tile, top: number, rows: number): Promise<number> {
      const had = room, found = await count(tile, top, rows);
      if (found > had) {
        if (had < most) await widen(min(most, 2 ** ceil(log2(found))));
        if (room > had) return pile(tile, top, rows);
        if (rows > 1) {
          const half = rows >> 1;
          await pile(tile, top, half);
          return pile(tile, top + half, rows - half);
        }
      }
      const pass = batch.encoder.beginRenderPass({ colorAttachments: [{ view: face(drawn[0]), loadOp: "load", storeOp: "store" }],
        depthStencilAttachment: { view: face(depth), depthLoadOp: "load", depthStoreOp: "store" } });
      pass.setBindGroup(0, group(kit.gather, [line, { buffer: heads, size: length }, { buffer: heap }, face(under)]));
      pass.setScissorRect(0, top, wide, rows);
      pass.setPipeline(await evenly());
      pass.draw(3);
      pass.setViewport(0, 0, wide, high, 1, 1);
      pass.setPipeline(await each());
      pass.draw(3);
      pass.end();
      return found;
    }
    return async (tile: Tile) => {
      batch.encoder.copyTextureToTexture({ texture: depth }, { texture: under }, [wide, high]);
      await widen(room);
      const found = await pile(tile, 0, high);
      if (found < room / 4) room = max(least, room / 2);
    };
  }
  async function peeling() {
    const outlines = await stepsOf("peel"), turns: GPUBufferBinding[] = [], peels: GPUTextureView[] = [];
    for (let rank = 0; rank <= ranks; rank++) turns.push(await numbers(batch, Uint32Array.of(rank, 0, 0, 0)));
    for (let rank = 0; rank < ranks; rank++) peels.push(face(await shared(["peel", rank, wide, high].join(), () => surface(wide, high, format))));
    const turn = (rank: number, known: number) => group(kit.peels, [turns[rank], face(depth), ...[rank - 1, rank].map(k => k < known && peels[k] || kit.unpeeled)]);
    return (tile: Tile) => {
      peels.forEach((view, rank) => {
        const pass = batch.encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: { view, depthClearValue: 0, depthLoadOp: "clear", depthStoreOp: "store" } });
        pass.setBindGroup(3, turn(rank, rank));
        run(pass, tile, outlines);
      });
      const pass = batch.encoder.beginRenderPass({ colorAttachments: [{ view: face(drawn[0]), loadOp: "load", storeOp: "store" }], depthStencilAttachment: { view: face(depth), depthReadOnly: true } });
      for (let rank = ranks; rank >= 0; rank--) {
        const layer = turn(rank, ranks);
        pass.setBindGroup(3, layer);
        trace(pass, tile, veils);
        if (clouds.length) {
          pass.setBindGroup(2, layer);
          trace(pass, tile, clouds);
        }
      }
      pass.end();
    };
  }
  const lay = hazy ? await (listed ? overlay : peeling)() : null;
  for (const tile of tiles) {
    if (early && (tiled || !cornering)) ahead(tile);
    fill(tile);
    await lay?.(tile);
    await smooth(tile);
    if (tiled) cut(batch);
  }
  if (tiled) back(batch, [...batch.shared.values()]);
}
