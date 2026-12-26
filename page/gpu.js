const SWIZZLE = "texture-component-swizzle", FILTERS = "float32-filterable", makers = ["createRenderPipelineAsync", "createComputePipelineAsync"], steps = ["vertex", "fragment", "compute"];
let first;

const spreading = value => `@group(0) @binding(0) var narrow: texture_2d<f32>;
@vertex fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f { return vec4f(4 * f32(i & 1) - 1, 4 * f32(i >> 1) - 1, 0, 1); }
@fragment fn spread(@builtin(position) at: vec4f) -> @location(0) vec4f { let c = textureLoad(narrow, vec2u(at.xy), 0); return ${value}; }`;

function widened(device) {
  const free = device.features.has(SWIZZLE), smooth = device.features.has(FILTERS), wide = smooth ? "rgba32float" : "rgba16float";
  const kinds = { ...!free && { r8unorm: "rgba8unorm" }, ...!(free && smooth) && { r32float: wide }, ...!smooth && { rg32float: wide } };
  if (free && smooth) return device;
  const { queue } = device, twins = new WeakMap(), views = new WeakMap(), groups = new WeakMap(), pipes = {};
  const wrap = (owner, name, more) => {
    const own = owner[name].bind(owner);
    owner[name] = (...given) => more(own, ...given);
  };
  const pipeOf = format => pipes[format] ??= (module => device.createRenderPipeline({ layout: "auto", vertex: { module }, fragment: { module, targets: [{ format: kinds[format] }] } }))(
    device.createShaderModule({ code: spreading(format.startsWith("rg") ? "vec4f(c.rg, 0, 1)" : "vec4f(c.rrr, 1)") }));
  function spread(encoder, { texture, mipLevel = 0 }) {
    const pipe = pipeOf(texture.format), at = { baseMipLevel: mipLevel, mipLevelCount: 1 };
    const pass = encoder.beginRenderPass({ colorAttachments: [{ view: twins.get(texture).createView(at), loadOp: "clear", storeOp: "store" }] });
    pass.setPipeline(pipe);
    pass.setBindGroup(0, device.createBindGroup({ layout: pipe.getBindGroupLayout(0), entries: [{ binding: 0, resource: texture.createView(at) }] }));
    pass.draw(3);
    pass.end();
  }
  wrap(device, "createTexture", (make, what) => {
    const texture = make(what), { TEXTURE_BINDING, RENDER_ATTACHMENT } = GPUTextureUsage, twin = what.format in kinds && make({ ...what, format: kinds[what.format], usage: TEXTURE_BINDING | RENDER_ATTACHMENT });
    if (twin) twins.set(texture, twin);
    wrap(texture, "createView", (look, { swizzle, ...rest } = {}) => {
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
    groups.set(group, spec.entries.map(({ resource }) => views.get(resource)).filter(Boolean));
    return group;
  });
  wrap(device, "createCommandEncoder", make => {
    const encoder = make();
    for (const name of ["beginRenderPass", "beginComputePass"]) wrap(encoder, name, (begin, spec) => {
      const pass = begin(spec), written = new Set(spec?.colorAttachments?.map(({ view }) => views.get(view)));
      if (name === "beginComputePass") wrap(pass, "setBindGroup", (set, at, group) => {
        for (const goal of groups.get(group)) written.add(goal);
        set(at, group);
      });
      wrap(pass, "end", end => {
        end();
        for (const goal of written) if (goal) spread(encoder, goal);
      });
      return pass;
    });
    wrap(encoder, "copyTextureToTexture", (copy, from, to, size) => {
      copy(from, to, size);
      if (twins.has(to.texture)) spread(encoder, to);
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

async function open(adapter, features, limits) {
  const device = await adapter.requestDevice({ requiredFeatures: features.filter(name => adapter.features.has(name)), requiredLimits: Object.fromEntries(limits.map(name => [name, adapter.limits[name]])) });
  device.lost.then(() => {
    first = undefined;
    setTimeout(() => dispatchEvent(new Event("lost")));
  });
  return { info: adapter.info, limits: adapter.limits, device: widened(device), begin: noted(device) };
}

export async function warm({ wish, features, limits, ...shaders }) {
  if (!navigator.gpu) return;
  try {
    const { begin } = await (first ??= navigator.gpu.requestAdapter(wish).then(adapter => open(adapter, features, limits)));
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
        return adapter && { info: adapter.info, limits: adapter.limits, requestDevice: async ({ requiredFeatures, requiredLimits }) => (await (first = open(adapter, requiredFeatures, Object.keys(requiredLimits)))).device };
      },
    }),
  };
}
