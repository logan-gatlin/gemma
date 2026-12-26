import { noted } from "./gpu.js";

const still = (own = {}) => new Proxy(own, { get: (own, key) => key in own ? own[key] : typeof key === "symbol" || key === "then" || key === "toJSON" ? undefined : () => still() });
const flags = (...names) => Object.fromEntries(names.map((name, i) => [name, 1 << i]));
const globals = {
  GPUTextureUsage: flags("COPY_SRC", "COPY_DST", "TEXTURE_BINDING", "STORAGE_BINDING", "RENDER_ATTACHMENT"),
  GPUBufferUsage: flags("MAP_READ", "MAP_WRITE", "COPY_SRC", "COPY_DST", "INDEX", "VERTEX", "UNIFORM", "STORAGE", "INDIRECT", "QUERY_RESOLVE"),
  GPUShaderStage: flags("VERTEX", "FRAGMENT", "COMPUTE"), GPUMapMode: flags("READ", "WRITE"),
};

const limits = { maxTextureDimension2D: 8192, maxBufferSize: 2 ** 28, maxStorageBufferBindingSize: 2 ** 27 };

export function feigned() {
  const told = { wish: {}, features: [], limits: [], codes: [], pipes: [] };
  const device = still({
    limits,
    lost: new Promise(() => {}), queue: still({ onSubmittedWorkDone: async () => {} }), popErrorScope: async () => null,
    createTexture: ({ size: [width, height = 1], format }) => still({ width, height, format }),
    createBuffer: ({ size }) => still({ size, mapAsync: async () => {}, getMappedRange: (at = 0, long = size - at) => new ArrayBuffer(long) }),
    createRenderPipelineAsync: async () => still(), createComputePipelineAsync: async () => still(),
  });
  noted(device, (kind, said, codes) => {
    told.pipes.push([kind, JSON.parse(said)]);
    told.codes = [...codes.keys()];
  });
  const adapter = { info: {}, limits, requestDevice: async ({ requiredFeatures, requiredLimits }) => {
    told.features = requiredFeatures;
    told.limits = Object.keys(requiredLimits);
    return device;
  } };
  return {
    told, onto: { context: still({ canvas: {} }), format: "bgra8unorm" },
    webgpu: () => ({ globals, create: () => ({ requestAdapter: async wish => {
      told.wish = wish;
      return adapter;
    } }) }),
  };
}
