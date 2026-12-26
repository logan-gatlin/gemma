const SWIZZLE = "texture-component-swizzle", FILTERS = "float32-filterable", makers = ["createRenderPipelineAsync", "createComputePipelineAsync"] as const, steps = ["vertex", "fragment", "compute"] as const;
export const none = "This browser has no WebGPU and no WebGL 2, so this scene is a still picture.";

interface Part { readonly module: number; readonly entryPoint?: string }
type Spec = Readonly<Partial<Record<typeof steps[number], Part>>> & { readonly layout: "auto" | { readonly bindGroupLayouts: readonly GPUBindGroupLayoutDescriptor[] } };
export type Pipe = readonly [kind: number, spec: Spec];
interface Shaders { readonly codes: readonly string[]; readonly pipes: readonly Pipe[] }
export interface Told extends Shaders { readonly wish?: GPURequestAdapterOptions; readonly features: readonly GPUFeatureName[]; readonly limits: readonly Limit[] }
export type Limit = Exclude<keyof GPUSupportedLimits, "__brand">;
export interface Wants { readonly requiredFeatures: readonly GPUFeatureName[]; readonly requiredLimits: Readonly<Partial<Record<Limit, number>>> }
interface Goal { readonly texture: GPUTexture; readonly mipLevel?: number }
type Swizzled = GPUTextureViewDescriptor & { readonly swizzle?: string };
type Given<F> = F extends (...given: infer G) => unknown ? G : never;
type Gives<F> = F extends (...given: never) => infer R ? R extends undefined ? void : R : never;
interface Ready { readonly info: GPUAdapterInfo; readonly limits: GPUSupportedLimits; readonly device: GPUDevice; begin(shaders: Shaders): Promise<unknown> }
type Make = (spec: object) => object;
type Begin = (spec: object) => Promise<object>;
let first: Promise<Ready> | undefined;

export function bare(code: string) {
  const marks = /"[^"\n]*"|\/\/|\/\*|\*\//g, end = /[\n\v\f\r\u0085\u2028\u2029]|$/g;
  let out = "", from = 0, deep = 0;
  for (let found = marks.exec(code); found; found = marks.exec(code)) {
    const [mark] = found, { index } = found;
    if (mark.startsWith('"')) marks.lastIndex = deep ? index + 1 : marks.lastIndex;
    else if (mark === "*/") {
      if (deep && !--deep) {
        out += " " + code.slice(from, index).replace(/[^\n]/g, "");
        from = index + 2;
      }
    } else if (mark === "/*") {
      if (!deep++) {
        out += code.slice(from, index);
        from = index;
      }
    } else if (deep) marks.lastIndex--;
    else {
      out += code.slice(from, index);
      end.lastIndex = index;
      from = marks.lastIndex = end.exec(code)?.index ?? code.length;
    }
  }
  return deep ? out : out + code.slice(from);
}

const spreading = (value: string) => `@group(0) @binding(0) var narrow: texture_2d<f32>;
@vertex fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(4 * f32(i & 1) - 1, 4 * f32(i >> 1) - 1, 0, 1); }
@fragment fn spread(@builtin(position) at: vec4f) -> @location(0) vec4f { let c = textureLoad(narrow, vec2u(at.xy), 0); return ${value}; }`;

function wrap<T extends object, K extends keyof T>(owner: T, name: K, more: (own: T[K], ...given: Given<T[K]>) => Gives<T[K]>) {
  const own = Reflect.get<T, K>(owner, name) as T[K] & Function, bound: T[K] = own.bind(owner);
  Reflect.set(owner, name, (...given: Given<T[K]>) => more(bound, ...given));
}

function widened(device: GPUDevice) {
  const free = device.features.has(SWIZZLE), smooth = device.features.has(FILTERS), wide = smooth ? "rgba32float" : "rgba16float";
  const kinds: Partial<Record<GPUTextureFormat, GPUTextureFormat>> = { ...!free && { r8unorm: "rgba8unorm" }, ...!(free && smooth) && { r32float: wide }, ...!smooth && { rg32float: wide } };
  if (free && smooth) return device;
  const { queue } = device, twins = new WeakMap<GPUTexture, GPUTexture>(), views = new WeakMap<object, Goal>(), groups = new WeakMap<GPUBindGroup, readonly Goal[]>(), pipes: Partial<Record<GPUTextureFormat, GPURenderPipeline>> = {};
  const pipeOf = (from: GPUTextureFormat, format: GPUTextureFormat) => pipes[from] ??= (module => device.createRenderPipeline({ layout: "auto", vertex: { module }, fragment: { module, targets: [{ format }] } }))(
    device.createShaderModule({ code: spreading(from.startsWith("rg") ? "vec4f(c.rg, 0, 1)" : "vec4f(c.rrr, 1)") }));
  function spread(encoder: GPUCommandEncoder, { texture, mipLevel = 0 }: Goal) {
    const twin = twins.get(texture);
    if (!twin) return;
    const pipe = pipeOf(texture.format, twin.format), at = { baseMipLevel: mipLevel, mipLevelCount: 1 };
    const pass = encoder.beginRenderPass({ colorAttachments: [{ view: twin.createView(at), loadOp: "clear", storeOp: "store" }] });
    pass.setPipeline(pipe);
    pass.setBindGroup(0, device.createBindGroup({ layout: pipe.getBindGroupLayout(0), entries: [{ binding: 0, resource: texture.createView(at) }] }));
    pass.draw(3);
    pass.end();
  }
  const spreads = (encoder: GPUCommandEncoder, pass: GPURenderPassEncoder | GPUComputePassEncoder, written: ReadonlySet<Goal | undefined>) => wrap(pass, "end", end => {
    end();
    for (const goal of written) if (goal) spread(encoder, goal);
  });
  wrap(device, "createTexture", (make, what) => {
    const texture = make(what), { TEXTURE_BINDING, RENDER_ATTACHMENT } = GPUTextureUsage, format = kinds[what.format], twin = format && make({ ...what, format, usage: TEXTURE_BINDING | RENDER_ATTACHMENT });
    if (twin) twins.set(texture, twin);
    wrap(texture, "createView", (look, { swizzle, ...rest }: Swizzled = {}) => {
      if (!twin) return look({ ...rest, ...free && swizzle && { swizzle } });
      if (swizzle) return twin.createView(rest);
      const view = look(rest);
      views.set(view, { texture, mipLevel: rest.baseMipLevel });
      return view;
    });
    wrap(texture, "destroy", end => {
      twin?.destroy();
      end();
    });
    return texture;
  });
  wrap(device, "createBindGroup", (make, spec) => {
    const group = make(spec);
    groups.set(group, Array.from(spec.entries, ({ resource }) => views.get(resource)).filter(goal => !!goal));
    return group;
  });
  wrap(device, "createCommandEncoder", make => {
    const encoder = make();
    wrap(encoder, "beginRenderPass", (begin, spec) => {
      const pass = begin(spec);
      spreads(encoder, pass, new Set(Array.from(spec.colorAttachments, part => part ? views.get(part.view) : undefined)));
      return pass;
    });
    wrap(encoder, "beginComputePass", (begin, spec) => {
      const pass = begin(spec), written = new Set<Goal>();
      wrap(pass, "setBindGroup", (set, at, group) => {
        for (const goal of group && groups.get(group) || []) written.add(goal);
        set(at, group);
      });
      spreads(encoder, pass, written);
      return pass;
    });
    wrap(encoder, "copyTextureToTexture", (copy, from, to, size) => {
      copy(from, to, size);
      spread(encoder, to);
    });
    return encoder;
  });
  wrap(queue, "writeTexture", (write, to, ...rest) => {
    write(to, ...rest);
    if (!twins.has(to.texture)) return;
    const encoder = device.createCommandEncoder();
    spread(encoder, to);
    queue.submit([encoder.finish()]);
  });
  return device;
}

export function noted(device: GPUDevice, note: (kind: number, said: string, codes: ReadonlyMap<string, number>) => void = () => {}) {
  const about = new WeakMap<object, unknown>(), codes = new Map<string, number>(), begun = new Map<string, Promise<object> | null>(), makes: Begin[] = makers.map(name => Reflect.get<object, string>(device, name).bind(device));
  const numbered = (code: string) => codes.get(code) ?? codes.set(code, codes.size).size - 1;
  for (const name of ["createShaderModule", "createBindGroupLayout", "createPipelineLayout"]) {
    const make: Make = Reflect.get(device, name).bind(device);
    Reflect.set(device, name, (given: { readonly code: string }) => {
      const shader = name === "createShaderModule", spec = shader ? { ...given, code: bare(given.code) } : given, thing = make(spec);
      about.set(thing, shader ? numbered(spec.code) : spec);
      return thing;
    });
  }
  makers.forEach((name, kind) => Reflect.set(device, name, (spec: object) => {
    const said = JSON.stringify(spec, (_, value) => about.get(value) ?? value), key = kind + said, ready = begun.get(key);
    if (!begun.has(key)) note(kind, said, codes);
    begun.set(key, null);
    return ready ? ready.catch(() => makes[kind](spec)) : makes[kind](spec);
  }));
  return ({ codes: texts, pipes }: Shaders) => {
    const modules: GPUShaderModule[] = [], firsts = new Map<string, Promise<unknown>>(), keys: string[] = [];
    for (const [kind, spec] of pipes) {
      const own = steps.flatMap(step => {
        const part = spec[step];
        return part ? [[step, part] as const] : [];
      }), given = (moduleOf: (i: number) => unknown) => Object.fromEntries(own.map(([step, part]) => [step, { ...part, module: moduleOf(part.module) }]));
      const key = kind + JSON.stringify({ ...spec, ...given(i => numbered(texts[i])) });
      keys.push(key);
      if (begun.has(key)) continue;
      const layout = spec.layout === "auto" ? "auto" : device.createPipelineLayout({ bindGroupLayouts: spec.layout.bindGroupLayouts.map(layout => device.createBindGroupLayout(layout)) });
      const made = { ...spec, layout, ...given(i => modules[i] ??= device.createShaderModule({ code: texts[i] })) };
      const same = own.map(([step, { module, entryPoint }]) => `${step} ${module} ${entryPoint}`).join(), before = firsts.get(same), work = before ? before.then(() => makes[kind](made)) : makes[kind](made);
      firsts.set(same, work.catch(() => {}));
      begun.set(key, work);
    }
    return Promise.allSettled(keys.map(key => begun.get(key)));
  };
}

async function open(adapter: GPUAdapter | null, features: readonly GPUFeatureName[], limits: readonly Limit[]): Promise<Ready> {
  if (!adapter) throw new Error("This browser found no graphics card");
  const device = await adapter.requestDevice({ requiredFeatures: features.filter(name => adapter.features.has(name)), requiredLimits: Object.fromEntries(limits.map(name => [name, adapter.limits[name]])) });
  device.lost.then(() => {
    first = undefined;
    setTimeout(() => dispatchEvent(new Event("lost")));
  });
  return { info: adapter.info, limits: adapter.limits, device: widened(device), begin: noted(device) };
}

export async function warm({ wish, features, limits, ...shaders }: Told) {
  if (!navigator.gpu) return null;
  try {
    const { begin } = await (first ??= navigator.gpu.requestAdapter(wish).then(adapter => open(adapter, features, limits)));
    return { ready: begin(shaders) };
  } catch {
    first = undefined;
    return null;
  }
}

export function webgpu() {
  if (!navigator.gpu) throw new Error("This browser has no WebGPU");
  const { GPUTextureUsage, GPUBufferUsage, GPUShaderStage, GPUMapMode } = globalThis;
  return {
    globals: { GPUTextureUsage, GPUBufferUsage, GPUShaderStage, GPUMapMode },
    create: () => ({
      async requestAdapter(wish?: GPURequestAdapterOptions) {
        const ready = await first?.catch(() => null);
        if (ready) return { info: ready.info, limits: ready.limits, requestDevice: async () => ready.device };
        const adapter = await navigator.gpu.requestAdapter(wish);
        return adapter && { info: adapter.info, limits: adapter.limits, requestDevice: async ({ requiredFeatures, requiredLimits }: Wants) => (await (first = open(adapter, requiredFeatures, Object.keys(requiredLimits) as Limit[]))).device };
      },
    }),
  };
}
