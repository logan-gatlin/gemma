const SWIZZLE = "texture-component-swizzle", makers = ["createRenderPipelineAsync", "createComputePipelineAsync"], steps = ["vertex", "fragment", "compute"];
let first;

function plain(device) {
  if (device.features.has(SWIZZLE)) return device;
  const make = device.createTexture.bind(device);
  device.createTexture = what => {
    const thing = make(what), view = thing.createView.bind(thing);
    thing.createView = ({ swizzle, ...rest } = {}) => view(rest);
    return thing;
  };
  return device;
}

export function noted(device, note = () => {}) {
  const about = new WeakMap(), codes = new Map(), begun = new Map(), makes = makers.map(name => device[name].bind(device));
  const numbered = code => codes.get(code) ?? codes.set(code, codes.size).size - 1;
  for (const name of ["createShaderModule", "createBindGroupLayout", "createPipelineLayout"]) {
    const make = device[name].bind(device);
    device[name] = spec => {
      const thing = make(spec);
      about.set(thing, name === "createShaderModule" ? numbered(spec.code) : spec);
      return thing;
    };
  }
  makers.forEach((name, kind) => {
    device[name] = spec => {
      const said = JSON.stringify(spec, (_, value) => about.get(value) ?? value), key = kind + said, ready = begun.get(key);
      if (!begun.has(key)) note(kind, said, codes);
      begun.set(key, null);
      return ready ? ready.catch(() => makes[kind](spec)) : makes[kind](spec);
    };
  });
  return ({ codes: texts, pipes }) => {
    const modules = [], firsts = new Map();
    for (const [kind, spec] of pipes) {
      const own = steps.filter(step => spec[step]), given = moduleOf => Object.fromEntries(own.map(step => [step, { ...spec[step], module: moduleOf(spec[step].module) }]));
      const key = kind + JSON.stringify({ ...spec, ...given(i => numbered(texts[i])) });
      if (begun.has(key)) continue;
      const layout = spec.layout === "auto" ? "auto" : device.createPipelineLayout({ bindGroupLayouts: spec.layout.bindGroupLayouts.map(layout => device.createBindGroupLayout(layout)) });
      const made = { ...spec, layout, ...given(i => modules[i] ??= device.createShaderModule({ code: texts[i] })) };
      const same = own.map(step => `${step} ${spec[step].module} ${spec[step].entryPoint}`).join(), before = firsts.get(same), work = before ? before.then(() => makes[kind](made)) : makes[kind](made);
      firsts.set(same, work.catch(() => {}));
      begun.set(key, work);
    }
  };
}

async function open(adapter, requiredFeatures) {
  const device = await adapter.requestDevice({ requiredFeatures: requiredFeatures.filter(name => adapter.features.has(name)) });
  device.lost.then(() => {
    first = undefined;
    setTimeout(() => dispatchEvent(new Event("lost")));
  });
  return { info: adapter.info, limits: adapter.limits, device: plain(device), begin: noted(device) };
}

export async function warm({ wish, features, ...shaders }) {
  if (!navigator.gpu) return;
  try {
    const { begin } = await (first ??= navigator.gpu.requestAdapter(wish).then(adapter => open(adapter, features)));
    begin(shaders);
  } catch {
    first = undefined;
  }
}

export function webgpu() {
  if (!navigator.gpu) throw new Error("This browser has no WebGPU");
  const { GPUTextureUsage, GPUBufferUsage, GPUShaderStage, GPUMapMode } = globalThis;
  return {
    globals: { GPUTextureUsage, GPUBufferUsage, GPUShaderStage, GPUMapMode },
    create: () => ({
      async requestAdapter(wish) {
        const ready = await first?.catch(() => null);
        if (ready) return { info: ready.info, limits: ready.limits, requestDevice: async () => ready.device };
        const adapter = await navigator.gpu.requestAdapter(wish);
        return adapter && { info: adapter.info, limits: adapter.limits, requestDevice: async ({ requiredFeatures }) => (await (first = open(adapter, requiredFeatures))).device };
      },
    }),
  };
}
