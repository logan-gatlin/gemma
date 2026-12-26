import type { Canvas } from "../src/types.ts";
import { noted, type Limit, type Pipe, type Told, type Wants } from "./gpu.ts";

const still = <T extends object>(own: object = {}): T => new Proxy(own, { get: (own, key) => key in own ? Reflect.get(own, key) : typeof key === "symbol" || key === "then" || key === "toJSON" ? undefined : () => still() }) as T;
const flags = (...names: string[]) => Object.fromEntries(names.map((name, i) => [name, 1 << i]));
const globals = {
  GPUTextureUsage: flags("COPY_SRC", "COPY_DST", "TEXTURE_BINDING", "STORAGE_BINDING", "RENDER_ATTACHMENT"),
  GPUBufferUsage: flags("MAP_READ", "MAP_WRITE", "COPY_SRC", "COPY_DST", "INDEX", "VERTEX", "UNIFORM", "STORAGE", "INDIRECT", "QUERY_RESOLVE"),
  GPUShaderStage: flags("VERTEX", "FRAGMENT", "COMPUTE"), GPUMapMode: flags("READ", "WRITE"),
};

function wideBoxes(long: number) {
  const bytes = new ArrayBuffer(long), numbers = new Float32Array(bytes, 0, long >> 2).fill(1000);
  for (let i = 0; i < numbers.length; i += 6) numbers.fill(-1000, i, i + 3);
  numbers[0] = 0;
  return bytes;
}

const limits = { maxTextureDimension2D: 8192, maxBufferSize: 2 ** 28, maxStorageBufferBindingSize: 2 ** 27, maxSampledTexturesPerShaderStage: 16 };

export function feigned(format: GPUTextureFormat, own?: Readonly<Partial<Record<Limit, number>>>) {
  const pipes: Pipe[] = [], told: { -readonly [K in keyof Told]: Told[K] } = { wish: {}, features: [], limits: [], codes: [], pipes }, reach = { ...limits, ...own };
  const device = still<GPUDevice>({
    limits: reach,
    lost: new Promise(() => {}), queue: still({ onSubmittedWorkDone: async () => {} }), popErrorScope: async () => null,
    createTexture: ({ size: [width, height = 1], format, mipLevelCount = 1 }: { readonly size: readonly number[]; readonly format: string; readonly mipLevelCount?: number }) => still({ width, height, format, mipLevelCount }),
    createBuffer: ({ size }: { readonly size: number }) => still({ size, mapAsync: async () => {}, getMappedRange: (at = 0, long = size - at) => wideBoxes(long) }),
    createRenderPipelineAsync: async () => still(), createComputePipelineAsync: async () => still(),
  });
  noted(device, (kind, said, codes) => {
    pipes.push([kind, JSON.parse(said)]);
    told.codes = [...codes.keys()];
  });
  const codes = new Set<string>(), make = device.createShaderModule.bind(device);
  device.createShaderModule = spec => {
    codes.add(spec.code);
    return make(spec);
  };
  const adapter = { info: {}, limits: reach, requestDevice: async ({ requiredFeatures, requiredLimits }: Wants) => {
    told.features = requiredFeatures;
    told.limits = Object.keys(requiredLimits) as Limit[];
    return device;
  } };
  return {
    told, codes, onto: { context: still({ canvas: {} }), format } as Canvas,
    webgpu: () => ({ globals, create: () => ({ requestAdapter: async (wish?: GPURequestAdapterOptions) => {
      told.wish = wish;
      return adapter;
    } }) }),
  };
}
