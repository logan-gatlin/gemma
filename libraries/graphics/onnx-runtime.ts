import { cached, transfer } from "@gemma/core/transfer.ts";
import type { Table } from "@gemma/core";
import { existsSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { availableParallelism } from "node:os";
import { dirname, join } from "node:path";
import { setImmediate as rest } from "node:timers/promises";
import type { Fetched } from "./model-card.ts";
import { folder, make, megabytes, turn, unpack, type Part, type Report, type Source } from "./onnx-files.ts";

type Values = Float32Array | Uint16Array;
export interface Session {
  readonly inputMetadata: readonly { readonly name: string; readonly shape: readonly number[]; readonly type: number }[];
  readonly outputMetadata: readonly { readonly name: string }[];
  loadModel(file: string, options: object): void;
  loadModel(bytes: ArrayBufferLike, from: number, length: number, options: object): void;
  run(given: Table<Tensor<Values | BigInt64Array>>, wanted: Table<null>, options: object): Table<Tensor>;
  dispose(): void;
}
interface Binding { readonly InferenceSession: new () => Session; initOrtOnce(level: number, tensor: typeof Tensor, more: boolean): void }
interface Piece { readonly model: Uint8Array; readonly inputs: readonly string[]; readonly outputs: readonly string[] }

const { platform, arch } = process, machine = `${platform}-${arch}`;
const machines = ["linux-x64", "linux-arm64", "darwin-arm64", "win32-x64", "win32-arm64"];
const runtime = {
  resume: true, url: "https://registry.npmjs.org/onnxruntime-node/-/onnxruntime-node-1.31.1.tgz",
  size: 115391311, sha256: "d7a3de2b1bba92614abc74af909cc0ba4f4dd5347735418794edeb58cfef2d22",
  file: folder("onnxruntime-node-1.31.1.tgz"),
};
const library = folder("runtime", `1.31.1-${machine}`);
export const portable = platform === "linux" && (arch === "arm64" || /lvp|swrast/.test(process.env.VK_DRIVER_FILES ?? process.env.VK_ICD_FILENAMES ?? "")
  || !existsSync("/dev/nvidiactl") && !(existsSync("/dev/dri") && readdirSync("/dev/dri").some(name => name.startsWith("renderD"))));
export const parts = (files: readonly Part[]) => [{ file: library, size: runtime.size }, ...files];

export function missing(files: readonly Source[]) {
  if (!files.length) return [];
  const absent = files.filter(({ file, size: total }) => !cached(file, total));
  return existsSync(library) ? absent : [runtime, ...absent];
}

export async function obtain(files: readonly Source[], report: Report, signal?: AbortSignal) {
  const absent = missing(files), total = megabytes(absent);
  if (!absent.length) return;
  if (!machines.includes(machine)) throw `This node does not work on this kind of computer (${machine})`;
  let before = 0;
  for (const file of absent) {
    signal?.throwIfAborted();
    const release = await turn(() => report("Waiting its turn"), file.file, signal);
    try {
      if (file !== runtime || !existsSync(library)) {
        report("Downloading", before, total);
        await transfer(file, have => report("Downloading", before + have / 1e6, total), signal);
        if (file === runtime) {
          const place = `package/bin/napi-v6/${platform}/${arch}/`;
          unpack(runtime.file, name => name.startsWith(place), library);
          rmSync(runtime.file, { force: true });
        }
      }
    } finally {
      release();
    }
    before += megabytes([file]);
  }
}

export const fetched = (name: string, files: readonly Source[]): Fetched => ({ name, missing: () => missing(files), async open(report) {
  await obtain(files, report);
  return true;
} });

export function sweep() {
  for (const name of readdirSync(make(folder("models")))) if (name.endsWith(".graph")) rmSync(folder("models", name), { force: true });
}

class Tensor<T extends Values | BigInt64Array = Values> {
  readonly type: string;
  readonly data: T;
  readonly dims: readonly number[];
  readonly location = "cpu";

  constructor(type: string, data: T, dims: readonly number[]) {
    this.type = type;
    this.data = data;
    this.dims = dims;
  }
}

let binding: Binding;

export function start() {
  if (binding) return;
  binding = createRequire(import.meta.url)(join(library, "onnxruntime_binding.node"));
  binding.initOrtOnce(4, Tensor, true);
}

export const tensor = (data: Float32Array, ...dims: number[]) => new Tensor("float32", data, dims);
export const halfTensor = (data: Float32Array, ...dims: number[]) => new Tensor("float16", new Uint16Array(Float16Array.from(data).buffer), dims);
export const floats = ({ data, type }: Tensor) => type === "float16"
  ? Float32Array.from(new Float16Array(data.buffer, data.byteOffset, data.byteLength / 2)) : data;
export const integers = (data: BigInt64Array, ...dims: number[]) => new Tensor("int64", data, dims);

const plain = ({ type, data, dims }: Tensor) => new Tensor(type, type === "float16" ? new Uint16Array(data.buffer, data.byteOffset, data.byteLength / 2) : data, dims);

const placed = (gpu: boolean) => ({ executionProviders: gpu ? [{ name: "webgpu", storageBufferCacheMode: "lazyRelease" }] : ["cpu"] });

export class Model {
  readonly parts: readonly Piece[];
  readonly weights: string;
  readonly options: object;
  #session: Session | undefined;

  constructor({ parts, weights, gpu }: { readonly parts: readonly Piece[]; readonly weights: string; readonly gpu: boolean }) {
    this.parts = parts;
    this.weights = weights;
    this.options = { ...placed(gpu), logSeverityLevel: 4, enableMemPattern: false, enableCpuMemArena: false };
  }

  #open(part: Piece) {
    const file = join(dirname(this.weights), `${process.pid}.graph`), last = this.#session, session = new binding.InferenceSession();
    this.#session = session;
    try {
      writeFileSync(file, part.model);
      session.loadModel(file, this.options);
    } finally {
      rmSync(file, { force: true });
      last?.dispose();
    }
    return session;
  }

  async run(given: Table<Tensor>, step: (part: number) => void = () => {}) {
    const { parts } = this, have: { [name: string]: Tensor } = { ...given }, wanted = parts[parts.length - 1].outputs;
    for (const [n, part] of parts.entries()) {
      step(n);
      await rest();
      const session = parts.length > 1 || !this.#session ? this.#open(part) : this.#session;
      const made = session.run(Object.fromEntries(part.inputs.map(name => [name, have[name]])), Object.fromEntries(part.outputs.map(name => [name, null])), {});
      for (const name of part.outputs) have[name] = plain(made[name]);
      for (const name of Object.keys(have)) if (!wanted.includes(name) && !parts.slice(n + 1).some(part => part.inputs.includes(name))) delete have[name];
    }
    return have[wanted[0]].data;
  }

  close() {
    this.#session?.dispose();
    this.#session = undefined;
  }
}

const threads = availableParallelism() > 3 ? 2 : 1;
const calm = { force_spinning_stop: "1", intra_op: { spin_duration_us: "50" } };

export class Net {
  readonly shape: readonly number[];
  readonly wanted: Table<null>;
  #session = new binding.InferenceSession();

  constructor({ model, shape, outputs }: Piece & { readonly shape: readonly number[] }) {
    this.shape = shape;
    this.wanted = Object.fromEntries(outputs.map(name => [name, null]));
    const { buffer, byteOffset, byteLength } = model;
    this.#session.loadModel(buffer, byteOffset, byteLength, { executionProviders: ["cpu"], intraOpNumThreads: threads, logSeverityLevel: 4, extra: { session: calm } });
  }

  run(data: Float32Array) {
    const made = this.#session.run({ image: tensor(data, ...this.shape) }, this.wanted, {});
    return Object.keys(this.wanted).map(name => made[name].data);
  }
}

export function open(file: string | Uint8Array, gpu: boolean): Session {
  const session = new binding.InferenceSession();
  const options = { ...placed(gpu), intraOpNumThreads: Math.max(1, Math.min(4, availableParallelism() >> 1)), logSeverityLevel: 4, extra: { session: calm } };
  if (typeof file === "string") session.loadModel(file, options);
  else session.loadModel(file.buffer, file.byteOffset, file.byteLength, options);
  return session;
}
