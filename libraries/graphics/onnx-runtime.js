import { existsSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { availableParallelism } from "node:os";
import { dirname, join } from "node:path";
import { setImmediate as rest } from "node:timers/promises";
import { download, folder, make, megabytes, size, unpack } from "./onnx-files.js";

const { platform, arch } = process, machine = `${platform}-${arch}`;
const machines = ["linux-x64", "linux-arm64", "darwin-arm64", "win32-x64", "win32-arm64"];
const runtime = {
  url: "https://registry.npmjs.org/onnxruntime-node/-/onnxruntime-node-1.31.1.tgz",
  size: 115391311, sha256: "d7a3de2b1bba92614abc74af909cc0ba4f4dd5347735418794edeb58cfef2d22",
  file: folder("onnxruntime-node-1.31.1.tgz"),
};
const library = folder("runtime", `1.31.1-${machine}`);
export const parts = files => [{ file: library, size: runtime.size }, ...files];

export function missing(files) {
  if (!files.length) return [];
  const absent = files.filter(({ file, size: total }) => size(file) !== total);
  return existsSync(library) ? absent : [runtime, ...absent];
}

export async function install(files, report) {
  if (!machines.includes(machine)) throw `This node does not work on this kind of computer (${machine})`;
  const absent = missing(files), total = megabytes(absent);
  let before = 0;
  for (const file of absent) {
    report("Downloading", before, total);
    await download(file, have => report("Downloading", before + have / 1e6, total));
    before += megabytes([file]);
  }
  if (!existsSync(library)) {
    const place = `package/bin/napi-v6/${platform}/${arch}/`;
    unpack(runtime.file, name => name.startsWith(place), library);
  }
  rmSync(runtime.file, { force: true });
}

export function sweep() {
  for (const name of readdirSync(make(folder("models")))) if (name.endsWith(".onnx")) rmSync(folder("models", name), { force: true });
}

class Tensor {
  constructor(type, data, dims) {
    Object.assign(this, { type, data, dims, location: "cpu" });
  }
}

let binding;

export function start() {
  if (binding) return;
  binding = createRequire(import.meta.url)(join(library, "onnxruntime_binding.node"));
  binding.initOrtOnce(4, Tensor, true);
}

export const tensor = (data, ...dims) => new Tensor("float32", data, dims);

const plain = ({ type, data, dims }) => new Tensor(type, type === "float16" ? new Uint16Array(data.buffer, data.byteOffset, data.byteLength / 2) : data, dims);

export class Model {
  #session;

  constructor({ parts, weights, gpu }) {
    Object.assign(this, { parts, weights });
    this.options = { executionProviders: gpu ? [{ name: "webgpu", storageBufferCacheMode: "lazyRelease" }] : ["cpu"], logSeverityLevel: 4, enableMemPattern: false, enableCpuMemArena: false };
  }

  #open(part) {
    const file = join(dirname(this.weights), `${process.pid}.onnx`), last = this.#session;
    this.#session = new binding.InferenceSession();
    try {
      writeFileSync(file, part.model);
      this.#session.loadModel(file, this.options);
    } finally {
      rmSync(file, { force: true });
      last?.dispose();
    }
  }

  async run(given, step = () => {}) {
    const { parts } = this, have = { ...given }, wanted = parts.at(-1).outputs;
    for (const [n, part] of parts.entries()) {
      step(n);
      await rest();
      if (parts.length > 1 || !this.#session) this.#open(part);
      const made = this.#session.run(Object.fromEntries(part.inputs.map(name => [name, have[name]])), Object.fromEntries(part.outputs.map(name => [name, null])), {});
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
  #session = new binding.InferenceSession();

  constructor({ model, shape, outputs }) {
    Object.assign(this, { shape, wanted: Object.fromEntries(outputs.map(name => [name, null])) });
    const { buffer, byteOffset, byteLength } = model;
    this.#session.loadModel(buffer, byteOffset, byteLength, { executionProviders: ["cpu"], intraOpNumThreads: threads, logSeverityLevel: 4, extra: { session: calm } });
  }

  run(data) {
    const made = this.#session.run({ image: tensor(data, ...this.shape) }, this.wanted, {});
    return Object.keys(this.wanted).map(name => made[name].data);
  }
}
