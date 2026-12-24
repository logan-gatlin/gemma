const types = { F32: 1, F16: 10, I64: 7 };
const FLOAT = 1, INT32 = 6, INT64 = 7, HALF = 10;
const budget = 67108864;

export const range = (n, from = 0) => Array.from({ length: n }, (_, i) => from + i);
export const chunk = values => Math.max(1, Math.floor(budget / values));
export const cuts = (size, step) => range(Math.ceil(size / step)).map(i => [i * step, Math.min(size, (i + 1) * step)]);

const text = new TextEncoder();

class Message {
  parts = [];
  size = 0;

  bytes(data) {
    this.parts.push(data);
    this.size += data.length;
    return this;
  }

  varint(value) {
    const out = [];
    let n = BigInt.asUintN(64, BigInt(value));
    for (; n > 127n; n >>= 7n) out.push(Number(n & 127n) | 128);
    out.push(Number(n));
    return this.bytes(Uint8Array.from(out));
  }

  int(field, value) {
    return this.varint(field << 3).varint(value);
  }

  float(field, value) {
    return this.varint(field << 3 | 5).bytes(new Uint8Array(new Float32Array([value]).buffer));
  }

  data(field, data) {
    return this.varint(field << 3 | 2).varint(data.length).bytes(data);
  }

  string(field, value) {
    return this.data(field, text.encode(value));
  }

  nested(field, message) {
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

function attribute(name, value) {
  const message = new Message().string(1, name);
  if (typeof value === "string") return message.string(4, value).int(20, 3);
  if (Array.isArray(value)) {
    for (const n of value) message.int(8, n);
    return message.int(20, 7);
  }
  return Number.isInteger(value) ? message.int(3, value).int(20, 2) : message.float(2, value.valueOf()).int(20, 1);
}

export const real = value => Object(value);

function port(name, type, shape) {
  const dims = new Message();
  for (const n of shape) dims.nested(1, new Message().int(1, n));
  return new Message().string(1, name).nested(2, new Message().nested(1, new Message().int(1, type).nested(2, dims)));
}

export class Graph {
  #parts = [];
  #part;
  #known = new Map();
  #count = 0;

  constructor({ entries, start, file, half, limit }) {
    Object.assign(this, { entries, start, file, half, limit });
    this.type = half ? HALF : FLOAT;
    this.cut();
  }

  cut() {
    this.shared = {};
    this.#part = { nodes: new Message(), tensors: new Message(), ports: new Message(), weights: new Map(), constants: new Map(), made: new Set(), size: 0, inputs: new Set(), outputs: new Set() };
    this.#parts.push(this.#part);
  }

  keep(x, ...shape) {
    this.#known.set(x, { part: this.#part, shape });
    if (this.#part.size > this.limit) this.cut();
    return x;
  }

  #use(name) {
    const { made, inputs, ports } = this.#part;
    if (made.has(name) || inputs.has(name)) return name;
    const { part, shape } = this.#known.get(name);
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

  op(kind, inputs, attributes = {}, outputs = 1) {
    const names = Array.from({ length: outputs }, () => this.#name()), node = new Message();
    for (const name of inputs) node.string(1, name ? this.#use(name) : "");
    for (const name of names) node.string(2, name);
    const [type, domain] = kind.split("@");
    node.string(3, names[0]).string(4, type);
    if (domain) node.string(7, domain);
    for (const [name, value] of Object.entries(attributes)) node.nested(5, attribute(name, value));
    this.#part.nodes.nested(1, node);
    this.#part.size++;
    return outputs === 1 ? names[0] : names;
  }

  settle(x) {
    if (!this.half) return x;
    const start = this.op("Mul", [this.cast(this.slice(this.reshape(x, -1), 0, 0, 1), INT32), this.constant(Int32Array.of(0))]);
    return this.op("Slice", [x, start, this.constant(Int32Array.of(2 ** 31 - 1)), this.constant(Int32Array.of(0))]);
  }

  cast(x, type = this.type) {
    return this.op("Cast", [x], { to: type });
  }

  float(x) {
    return this.half ? this.cast(x, FLOAT) : x;
  }

  gelu(x) {
    return this.op("Gelu@com.microsoft", [x]);
  }

  weight(name, raw = false) {
    const { weights, tensors, made } = this.#part;
    if (!weights.has(name)) {
      const entry = this.entries[name];
      if (!entry) throw Error(`The model has no ${name}`);
      const { dtype, shape, data_offsets: [from, to] } = entry, tensor = new Message();
      for (const n of shape) tensor.int(1, n);
      tensor.int(2, types[dtype]).string(8, name);
      for (const [key, value] of Object.entries({ location: this.file, offset: this.start + from, length: to - from }))
        tensor.nested(13, new Message().string(1, key).string(2, String(value)));
      tensors.nested(5, tensor.int(14, 1));
      made.add(name);
      weights.set(name, types[dtype] === this.type ? name : this.cast(name));
    }
    return raw ? name : weights.get(name);
  }

  shape(name) {
    return this.entries[name].shape;
  }

  constant(data, shape = [data.length]) {
    const key = shape.join() + ":" + data.constructor.name + ":" + (data.length > 64 ? this.#count : data.join());
    const { constants, tensors } = this.#part;
    if (!constants.has(key)) {
      const name = this.#name(), tensor = new Message();
      for (const n of shape) tensor.int(1, n);
      tensor.int(2, data instanceof BigInt64Array ? INT64 : data instanceof Int32Array ? INT32 : FLOAT).string(8, name);
      tensor.data(9, new Uint8Array(data.buffer, data.byteOffset, data.byteLength));
      tensors.nested(5, tensor);
      constants.set(key, name);
    }
    return constants.get(key);
  }

  ints(...values) {
    return this.constant(BigInt64Array.from(values, BigInt));
  }

  numbers(values, shape) {
    const name = this.constant(Float32Array.from(values), shape);
    return this.half ? this.cast(name) : name;
  }

  reshape(x, ...shape) {
    return this.op("Reshape", [x, this.ints(...shape)]);
  }

  transpose(x, ...perm) {
    return this.op("Transpose", [x], { perm });
  }

  slice(x, axis, from, to, step = 1) {
    return this.op("Slice", [x, this.ints(from), this.ints(to), this.ints(axis), this.ints(step)]);
  }

  concat(parts, axis) {
    return parts.length === 1 ? parts[0] : this.op("Concat", parts, { axis });
  }

  conv(x, name, { pad = 0, stride = 1 } = {}) {
    const [, , height, width] = this.shape(name + ".weight");
    const inputs = [x, this.weight(name + ".weight")];
    if (this.entries[name + ".bias"]) inputs.push(this.weight(name + ".bias"));
    const pads = Array.isArray(pad) ? pad : [pad, pad, pad, pad];
    return this.op("Conv", inputs, { kernel_shape: [height, width], pads, strides: [stride, stride] });
  }

  norm(x, name, epsilon) {
    return this.op("LayerNormalization", [x, this.weight(name + ".weight"), this.weight(name + ".bias")], { axis: -1, epsilon: real(epsilon) });
  }

  batchNorm(x, name) {
    const fields = ["weight", "bias", "running_mean", "running_var"];
    return this.op("BatchNormalization", [x, ...fields.map(field => this.weight(name + "." + field))], { epsilon: real(1e-5) });
  }

  linear(x, name) {
    const out = this.op("MatMul", [x, this.op("Transpose", [this.weight(name + ".weight")], { perm: [1, 0] })]);
    return this.entries[name + ".bias"] ? this.op("Add", [out, this.weight(name + ".bias")]) : out;
  }

  resize(x, channels, [height, width], corners = true) {
    return this.op("Resize", [x, null, null, this.ints(1, channels, height, width)], {
      mode: "linear", coordinate_transformation_mode: corners ? "align_corners" : "half_pixel",
    });
  }

  input(name, shape) {
    const { inputs, ports } = this.#part;
    ports.nested(11, port(name, FLOAT, shape));
    inputs.add(name);
    return this.keep(this.half ? this.cast(name) : this.op("Identity", [name]), ...shape);
  }

  output(name, x, shape) {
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

export function readHeader(bytes) {
  const size = Number(new DataView(bytes.buffer, bytes.byteOffset).getBigUint64(0, true));
  return { entries: JSON.parse(new TextDecoder().decode(bytes.subarray(8, 8 + size))), start: 8 + size };
}
