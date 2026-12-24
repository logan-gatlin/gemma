import { rmSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { setImmediate as turn } from "node:timers/promises";

class Tensor {
  constructor(type, data, dims) {
    Object.assign(this, { type, data, dims, location: "cpu" });
  }
}

let binding;

export function start(file) {
  if (binding) return;
  binding = createRequire(import.meta.url)(file);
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
      await turn();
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
