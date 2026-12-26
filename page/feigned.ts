import type { Canvas } from "../src/types.ts";
import { noted, type Limit, type Pipe, type Told, type Wants } from "./gpu.ts";

const still = <T extends object>(own: object = {}): T => new Proxy(own, { get: (own, key) => key in own ? Reflect.get(own, key) : typeof key === "symbol" || key === "then" || key === "toJSON" ? undefined : () => still() }) as T;
const flags = (...names: string[]) => Object.fromEntries(names.map((name, i) => [name, 1 << i]));
const globals = {
  GPUTextureUsage: flags("COPY_SRC", "COPY_DST", "TEXTURE_BINDING", "STORAGE_BINDING", "RENDER_ATTACHMENT"),
  GPUBufferUsage: flags("MAP_READ", "MAP_WRITE", "COPY_SRC", "COPY_DST", "INDEX", "VERTEX", "UNIFORM", "STORAGE", "INDIRECT", "QUERY_RESOLVE"),
  GPUShaderStage: flags("VERTEX", "FRAGMENT", "COMPUTE"), GPUMapMode: flags("READ", "WRITE"),
};

const limits = { maxTextureDimension2D: 8192, maxBufferSize: 2 ** 28, maxStorageBufferBindingSize: 2 ** 27 };

export function feigned() {
  const pipes: Pipe[] = [], told: { -readonly [K in keyof Told]: Told[K] } = { wish: {}, features: [], limits: [], codes: [], pipes };
  const device = still<GPUDevice>({
    limits,
    lost: new Promise(() => {}), queue: still({ onSubmittedWorkDone: async () => {} }), popErrorScope: async () => null,
    createTexture: ({ size: [width, height = 1], format }: { readonly size: readonly number[]; readonly format: string }) => still({ width, height, format }),
    createBuffer: ({ size }: { readonly size: number }) => still({ size, mapAsync: async () => {}, getMappedRange: (at = 0, long = size - at) => new ArrayBuffer(long) }),
    createRenderPipelineAsync: async () => still(), createComputePipelineAsync: async () => still(),
  });
  noted(device, (kind, said, codes) => {
    pipes.push([kind, JSON.parse(said)]);
    told.codes = [...codes.keys()];
  });
  const adapter = { info: {}, limits, requestDevice: async ({ requiredFeatures, requiredLimits }: Wants) => {
    told.features = requiredFeatures;
    told.limits = Object.keys(requiredLimits) as Limit[];
    return device;
  } };
  return {
    told, onto: { context: still({ canvas: {} }), format: "bgra8unorm" } as Canvas,
    webgpu: () => ({ globals, create: () => ({ requestAdapter: async (wish?: GPURequestAdapterOptions) => {
      told.wish = wish;
      return adapter;
    } }) }),
  };
}
