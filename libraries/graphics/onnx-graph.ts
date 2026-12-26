import type { Numbers, Table } from "@gemma/core";

type Attribute = string | number | Real | Numbers;
type Real = ReturnType<typeof real>;
interface Entry { readonly dtype: keyof typeof types; readonly shape: readonly number[]; readonly data_offsets: readonly [number, number] }
interface Part {
  readonly nodes: Message; readonly tensors: Message; readonly ports: Message; readonly weights: Map<string, string>; readonly constants: Map<string, string>;
  readonly made: Set<string>; readonly inputs: Set<string>; readonly outputs: Set<string>; size: number;
}

const types = { F32: 1, F16: 10, I64: 7 };
const FLOAT = 1, INT32 = 6, INT64 = 7, HALF = 10;
const budget = 67108864;

export const range = (n: number) => Array.from({ length: n }, (_, i) => i);
export const chunk = (values: number) => Math.max(1, Math.floor(budget / values));
export const cuts = (size: number, step: number) => range(Math.ceil(size / step)).map(i => [i * step, Math.min(size, (i + 1) * step)]);

const text = new TextEncoder();

class Message {
  parts: Uint8Array[] = [];
  size = 0;

  bytes(data: Uint8Array) {
    this.parts.push(data);
    this.size += data.length;
    return this;
  }

  varint(value: number | bigint) {
    const out: number[] = [];
    let n = BigInt.asUintN(64, BigInt(value));
    for (; n > 127n; n >>= 7n) out.push(Number(n & 127n) | 128);
    out.push(Number(n));
    return this.bytes(Uint8Array.from(out));
  }

  int(field: number, value: number | bigint) {
    return this.varint(field << 3).varint(value);
  }

  float(field: number, value: number) {
    return this.varint(field << 3 | 5).bytes(new Uint8Array(new Float32Array([value]).buffer));
  }

  data(field: number, data: Uint8Array) {
    return this.varint(field << 3 | 2).varint(data.length).bytes(data);
  }

  string(field: number, value: string) {
    return this.data(field, text.encode(value));
  }

  nested(field: number, message: Message) {
    this.varint(field << 3 | 2).varint(message.size);
    this.parts.push(...message.parts);
    this.size += message.size;
    return this;
  }

  finish() {
    const out = new Uint8Array(this.size);
    let at = 0;
    for (const part of this.parts) {
      out.set(part, at);
      at += part.length;
    }
    return out;
  }
}

function attribute(name: string, value: Attribute) {
  const message = new Message().string(1, name);
  if (typeof value === "string") return message.string(4, value).int(20, 3);
  if (typeof value === "number" && Number.isInteger(value)) return message.int(3, value).int(20, 2);
  if (typeof value === "number") return message.float(2, value).int(20, 1);
  if ("real" in value) return message.float(2, value.real).int(20, 1);
  for (const n of value) message.int(8, n);
  return message.int(20, 7);
}

export const real = (value: number) => ({ real: value });

function port(name: string, type: number, shape: readonly number[]) {
  const dims = new Message();
  for (const n of shape) dims.nested(1, new Message().int(1, n));
  return new Message().string(1, name).nested(2, new Message().nested(1, new Message().int(1, type).nested(2, dims)));
}

const fresh = (): Part => ({
  nodes: new Message(), tensors: new Message(), ports: new Message(), weights: new Map(), constants: new Map(), made: new Set(), size: 0, inputs: new Set(), outputs: new Set(),
});

export class Graph {
  readonly entries: Table<Entry>;
  readonly start: number;
  readonly file: string;
  readonly half: boolean;
  readonly limit: number;
  readonly type: number;
  shared: { [name: string]: string } = {};
  #part = fresh();
  #parts = [this.#part];
  #known = new Map<string, { readonly part: Part; readonly shape: readonly number[] }>();
  #count = 0;

  constructor({ entries, start = 0, file = "", half = false, limit }: { readonly entries: Table<Entry>; readonly start?: number; readonly file?: string; readonly half?: boolean; readonly limit: number }) {
    this.entries = entries;
    this.start = start;
    this.file = file;
    this.half = half;
    this.limit = limit;
    this.type = half ? HALF : FLOAT;
  }

  cut() {
    this.shared = {};
    this.#part = fresh();
    this.#parts.push(this.#part);
  }

  keep(x: string, ...shape: number[]) {
    this.#known.set(x, { part: this.#part, shape });
    if (this.#part.size > this.limit) this.cut();
    return x;
  }

  #use(name: string) {
    const { made, inputs, ports } = this.#part;
    if (made.has(name) || inputs.has(name)) return name;
    const known = this.#known.get(name);
    if (!known) throw Error(`The graph does not keep ${name}`);
    const { part, shape } = known;
    if (!part.outputs.has(name)) {
      part.outputs.add(name);
      part.ports.nested(12, port(name, this.type, shape));
    }
    inputs.add(name);
    ports.nested(11, port(name, this.type, shape));
    return name;
  }

  #name() {
    const name = "t" + this.#count++;
    this.#part.made.add(name);
    return name;
  }

  op(kind: string, inputs: readonly (string | null)[], attributes: Table<Attribute> = {}) {
    const out = this.#name(), node = new Message();
    for (const name of inputs) node.string(1, name ? this.#use(name) : "");
    const [type, domain] = kind.split("@");
    node.string(2, out).string(3, out).string(4, type);
    if (domain) node.string(7, domain);
    for (const [name, value] of Object.entries(attributes)) node.nested(5, attribute(name, value));
    this.#part.nodes.nested(1, node);
    this.#part.size++;
    return out;
  }

  settle(x: string) {
    if (!this.half) return x;
    const start = this.op("Mul", [this.cast(this.slice(this.reshape(x, -1), 0, 0, 1), INT32), this.constant(Int32Array.of(0))]);
    return this.op("Slice", [x, start, this.constant(Int32Array.of(2 ** 31 - 1)), this.constant(Int32Array.of(0))]);
  }

  cast(x: string, type = this.type) {
    return this.op("Cast", [x], { to: type });
  }

  float(x: string) {
    return this.half ? this.cast(x, FLOAT) : x;
  }

  gelu(x: string) {
    return this.op("Gelu@com.microsoft", [x]);
  }

  weight(name: string, raw = false) {
    const { weights, tensors, made } = this.#part;
    let own = weights.get(name);
    if (!own) {
      const entry = this.entries[name];
      if (!entry) throw Error(`The model has no ${name}`);
      const { dtype, shape, data_offsets: [from, to] } = entry, tensor = new Message();
      for (const n of shape) tensor.int(1, n);
      tensor.int(2, types[dtype]).string(8, name);
      for (const [key, value] of Object.entries({ location: this.file, offset: this.start + from, length: to - from }))
        tensor.nested(13, new Message().string(1, key).string(2, String(value)));
      tensors.nested(5, tensor.int(14, 1));
      made.add(name);
      own = types[dtype] === this.type ? name : this.cast(name);
      weights.set(name, own);
    }
    return raw ? name : own;
  }

  shape(name: string) {
    return this.entries[name].shape;
  }

  constant(data: Float32Array | Int32Array | BigInt64Array, shape: readonly number[] = [data.length]) {
    const key = shape.join() + ":" + data.constructor.name + ":" + (data.length > 64 ? this.#count : data.join());
    const { constants, tensors } = this.#part;
    let name = constants.get(key);
    if (!name) {
      name = this.#name();
      const tensor = new Message();
      for (const n of shape) tensor.int(1, n);
      tensor.int(2, data instanceof BigInt64Array ? INT64 : data instanceof Int32Array ? INT32 : FLOAT).string(8, name);
      tensor.data(9, new Uint8Array(data.buffer, data.byteOffset, data.byteLength));
      tensors.nested(5, tensor);
      constants.set(key, name);
    }
    return name;
  }

  ints(...values: number[]) {
    return this.constant(BigInt64Array.from(values, BigInt));
  }

  numbers(values: Numbers | Float32Array, shape: readonly number[]) {
    const name = this.constant(Float32Array.from(values), shape);
    return this.half ? this.cast(name) : name;
  }

  reshape(x: string, ...shape: number[]) {
    return this.op("Reshape", [x, this.ints(...shape)]);
  }

  transpose(x: string, ...perm: number[]) {
    return this.op("Transpose", [x], { perm });
  }

  slice(x: string, axis: number, from: number, to: number, step = 1) {
    return this.op("Slice", [x, this.ints(from), this.ints(to), this.ints(axis), this.ints(step)]);
  }

  concat(parts: readonly string[], axis: number) {
    return parts.length === 1 ? parts[0] : this.op("Concat", parts, { axis });
  }

  conv(x: string, name: string, { pad = 0, stride = 1 }: { readonly pad?: number | Numbers; readonly stride?: number } = {}) {
    const [, , height, width] = this.shape(name + ".weight");
    const inputs = [x, this.weight(name + ".weight")];
    if (this.entries[name + ".bias"]) inputs.push(this.weight(name + ".bias"));
    const pads = typeof pad === "number" ? [pad, pad, pad, pad] : pad;
    return this.op("Conv", inputs, { kernel_shape: [height, width], pads, strides: [stride, stride] });
  }

  norm(x: string, name: string, epsilon: number) {
    return this.op("LayerNormalization", [x, this.weight(name + ".weight"), this.weight(name + ".bias")], { axis: -1, epsilon: real(epsilon) });
  }

  batchNorm(x: string, name: string) {
    const fields = ["weight", "bias", "running_mean", "running_var"];
    return this.op("BatchNormalization", [x, ...fields.map(field => this.weight(name + "." + field))], { epsilon: real(1e-5) });
  }

  linear(x: string, name: string) {
    const out = this.op("MatMul", [x, this.op("Transpose", [this.weight(name + ".weight")], { perm: [1, 0] })]);
    return this.entries[name + ".bias"] ? this.op("Add", [out, this.weight(name + ".bias")]) : out;
  }

  resize(x: string, channels: number, [height, width]: Numbers, corners = true) {
    return this.op("Resize", [x, null, null, this.ints(1, channels, height, width)], {
      mode: "linear", coordinate_transformation_mode: corners ? "align_corners" : "half_pixel",
    });
  }

  input(name: string, shape: readonly number[]) {
    const { inputs, ports } = this.#part;
    ports.nested(11, port(name, FLOAT, shape));
    inputs.add(name);
    return this.keep(this.half ? this.cast(name) : this.op("Identity", [name]), ...shape);
  }

  output(name: string, x: string, shape: readonly number[]) {
    const { nodes, ports, outputs } = this.#part, node = new Message().string(1, this.#use(x)).string(2, name).string(3, name).string(4, "Cast");
    nodes.nested(1, node.nested(5, attribute("to", FLOAT)));
    ports.nested(12, port(name, FLOAT, shape));
    outputs.add(name);
  }

  finish() {
    return this.#parts.map(({ nodes, tensors, ports, inputs, outputs }) => {
      const graph = new Message();
      for (const part of [nodes, tensors, ports]) {
        graph.parts.push(...part.parts);
        graph.size += part.size;
      }
      graph.string(2, "matte");
      const model = new Message().int(1, 9).string(2, "gemma").nested(7, graph).nested(8, new Message().string(1, "").int(2, 19))
        .nested(8, new Message().string(1, "com.microsoft").int(2, 1)).finish();
      return { model, inputs: [...inputs], outputs: [...outputs] };
    });
  }
}

export function readHeader(bytes: Uint8Array): { readonly entries: Table<Entry>; readonly start: number } {
  const size = Number(new DataView(bytes.buffer, bytes.byteOffset).getBigUint64(0, true));
  return { entries: JSON.parse(new TextDecoder().decode(bytes.subarray(8, 8 + size))), start: 8 + size };
}
