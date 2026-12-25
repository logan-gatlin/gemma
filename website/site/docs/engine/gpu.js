const SWIZZLE = "texture-component-swizzle";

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

export function webgpu() {
  if (!navigator.gpu) throw new Error("This browser has no WebGPU");
  const { GPUTextureUsage, GPUBufferUsage, GPUShaderStage, GPUMapMode } = globalThis;
  return {
    globals: { GPUTextureUsage, GPUBufferUsage, GPUShaderStage, GPUMapMode },
    create: () => ({
      async requestAdapter(wish) {
        const adapter = await navigator.gpu.requestAdapter(wish);
        return adapter && { info: adapter.info, requestDevice: async ({ requiredFeatures }) => plain(await adapter.requestDevice({ requiredFeatures: requiredFeatures.filter(name => adapter.features.has(name)) })) };
      },
    }),
  };
}
