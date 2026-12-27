import { Graph } from "./onnx-graph.ts";

const { ceil, max } = Math;

type Fixed = Float32Array | Int32Array;
interface Laid { last?: string; first?: string }

export function unzip(bytes: Uint8Array) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), short = (at: number) => view.getUint16(at, true), long = (at: number) => view.getUint32(at, true);
  const end = bytes.length - 22, found: { [name: string]: Uint8Array } = {};
  for (let at = long(end + 16); at < end;) {
    const letters = short(at + 28), place = long(at + 42), start = place + 30 + short(place + 26) + short(place + 28);
    found[new TextDecoder().decode(bytes.subarray(at + 46, at + 46 + letters))] = bytes.subarray(start, start + long(at + 20));
    at += 46 + letters + short(at + 30) + short(at + 32);
  }
  return found;
}

class Table {
  readonly file: DataView;
  readonly at: number;

  constructor(file: DataView, at: number) {
    this.file = file;
    this.at = at;
  }

  #place(i: number) {
    const { file, at } = this, fields = at - file.getInt32(at, true), slot = 4 + 2 * i;
    const offset = slot < file.getUint16(fields, true) ? file.getUint16(fields + slot, true) : 0;
    return offset && at + offset;
  }

  #start(i: number) {
    const place = this.#place(i);
    return place && place + this.file.getUint32(place, true);
  }

  #list<T>(i: number, read: (at: number) => T) {
    const start = this.#start(i);
    return start ? Array.from({ length: this.file.getUint32(start, true) }, (_, k) => read(start + 4 + 4 * k)) : [];
  }

  int(i: number) {
    const place = this.#place(i);
    return place ? this.file.getInt32(place, true) : 0;
  }

  byte(i: number) {
    const place = this.#place(i);
    return place ? this.file.getInt8(place) : 0;
  }

  bytes(i: number) {
    const start = this.#start(i), { buffer, byteOffset } = this.file;
    return start ? buffer.slice(byteOffset + start + 4, byteOffset + start + 4 + this.file.getUint32(start, true)) : null;
  }

  table(i: number) {
    return new Table(this.file, this.#start(i));
  }

  ints(i: number) {
    return this.#list(i, at => this.file.getInt32(at, true));
  }

  counts(i: number) {
    const { file } = this, wide = [4, 4, 2, 1][this.byte(i)], start = this.table(i + 1).#start(0);
    return Array.from({ length: file.getUint32(start, true) }, (_, k) => {
      const at = start + 4 + wide * k;
      return wide === 4 ? file.getInt32(at, true) : wide === 2 ? file.getUint16(at, true) : file.getUint8(at);
    });
  }

  tables(i: number) {
    return this.#list(i, at => new Table(this.file, at + this.file.getUint32(at, true)));
  }
}

function read(bytes: Uint8Array) {
  const file = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength), model = new Table(file, file.getUint32(0, true));
  const codes = model.tables(1).map(code => max(code.byte(0), code.int(3))), data = model.tables(4).map(buffer => buffer.bytes(0));
  const [graph] = model.tables(2);
  return {
    tensors: graph.tables(0).map(tensor => ({ shape: tensor.ints(0), type: tensor.byte(1), data: data[tensor.int(2)], layout: tensor.table(6) })),
    inputs: graph.ints(1), outputs: graph.ints(2),
    steps: graph.tables(3).map(step => ({ code: codes[step.int(0)], inputs: step.ints(1), outputs: step.ints(2), options: step.table(4) })),
  };
}

const kinds: readonly ((data: ArrayBufferLike) => Fixed)[] = [data => new Float32Array(data), data => Float32Array.from(new Float16Array(data)), data => new Int32Array(data)];

function channelsFirst(data: Fixed, [count, height, width, depth]: readonly number[]) {
  const out = new Float32Array(data.length);
  let at = 0;
  for (let k = 0; k < count; k++) for (let y = 0; y < height; y++) for (let x = 0; x < width; x++)
    for (let c = 0; c < depth; c++) out[((k * depth + c) * height + y) * width + x] = data[at++];
  return out;
}

function dense(data: Fixed, shape: readonly number[], layout: Table) {
  const order = layout.ints(0), out = new Float32Array(shape.reduce((all, n) => all * n, 1));
  const levels = layout.tables(2).map(level => level.byte(0) ? { ends: level.counts(2), places: level.counts(4) } : null);
  if (levels.length !== shape.length || order.some((axis, i) => axis !== i)) throw Error("The model stores its values in an unknown order");
  function put(axis: number, from: number, to: number) {
    if (axis === shape.length) return void (out[to] = data[from]);
    const level = levels[axis], size = shape[axis];
    if (level) for (let k = level.ends[from]; k < level.ends[from + 1]; k++) put(axis + 1, k, to * size + level.places[k]);
    else for (let k = 0; k < size; k++) put(axis + 1, from * size + k, to * size + k);
  }
  put(0, 0, 0);
  return out;
}

function around(size: number, kernel: number, stride: number, same: boolean) {
  const total = same ? max(0, (ceil(size / stride) - 1) * stride + kernel - size) : 0;
  return [total >> 1, total - (total >> 1)];
}

export function convert(bytes: Uint8Array) {
  const { tensors, inputs, outputs, steps } = read(bytes), graph = new Graph({ entries: {}, limit: Infinity });
  const fixed = tensors.map(({ type, data }) => data && kinds[type]?.(data)), made = new Map<number, Laid>(), shape = (i: number) => tensors[i].shape;

  function given(i: number) {
    const data = fixed[i];
    if (!data) throw Error(`The model has no values ${i}`);
    return data;
  }
  function value(i: number) {
    let laid = made.get(i);
    if (!laid) made.set(i, laid = { last: graph.constant(given(i), shape(i)) });
    return laid;
  }
  const last = (i: number): string => value(i).last ??= graph.transpose(first(i), 0, 2, 3, 1);
  const first = (i: number): string => value(i).first ??= graph.transpose(last(i), 0, 3, 1, 2);

  function active(x: string, kind: number) {
    if (kind === 0) return x;
    if (kind === 1) return graph.op("Relu", [x]);
    if (kind === 3) return graph.op("Clip", [x, graph.constant(Float32Array.of(0), []), graph.constant(Float32Array.of(6), [])]);
    throw Error(`The model has an unknown activation ${kind}`);
  }

  function window(i: number, options: Table, [height, width]: readonly number[]) {
    const [, tall, wide] = shape(i), same = options.byte(0) === 0, [down, across] = [options.int(2), options.int(1)];
    const [top, bottom] = around(tall, height, down, same), [left, right] = around(wide, width, across, same);
    return { kernel_shape: [height, width], strides: [down, across], pads: [top, left, bottom, right] };
  }

  function convolve([a, b, c]: readonly number[], options: Table, group: number, kind: number) {
    const [count, height, width, depth] = shape(b), weights = graph.constant(channelsFirst(given(b), shape(b)), group > 1 ? [depth, 1, height, width] : [count, depth, height, width]);
    return { first: active(graph.op("Conv", [first(a), weights, last(c)], { ...window(a, options, [height, width]), group }), kind) };
  }

  function scaled(x: string, scales: Fixed) {
    return graph.op("Conv", [x, graph.constant(scales, [scales.length, 1, 1, 1])], { kernel_shape: [1, 1], strides: [1, 1], pads: [0, 0, 0, 0], group: scales.length });
  }

  const known: { readonly [code: number]: (parts: readonly number[], options: Table, to: number) => Laid } = {
    0: ([a, b], options) => ({ first: active(graph.op("Add", [first(a), first(b)]), options.byte(0)) }),
    2: (parts, options, to) => ({ last: graph.concat(parts.map(last), (options.int(0) + shape(to).length) % shape(to).length) }),
    3: (parts, options) => convolve(parts, options, 1, options.byte(3)),
    4: (parts, options) => convolve(parts, options, shape(parts[0])[3], options.byte(4)),
    5: ([a], options) => ({ first: graph.op("DepthToSpace", [first(a)], { blocksize: options.int(0) }) }),
    9: ([a, b, c], options) => ({ last: active(graph.op("Gemm", [graph.reshape(last(a), -1, shape(b)[1]), last(b), last(c)], { transB: 1 }), options.byte(0)) }),
    14: ([a]) => ({ last: graph.op("Sigmoid", [last(a)]) }),
    17: ([a], options) => ({ first: graph.op("MaxPool", [first(a)], window(a, options, [options.int(4), options.int(3)])) }),
    19: ([a]) => ({ first: graph.op("Relu", [first(a)]) }),
    22: ([a], _, to) => ({ last: graph.reshape(last(a), ...shape(to)) }),
    23([a], options, to) {
      const [count, height, width, depth] = shape(to), mode = options.byte(2) ? "align_corners" : options.byte(3) ? "half_pixel" : "asymmetric";
      return { first: graph.op("Resize", [first(a), null, null, graph.ints(count, depth, height, width)], { mode: "linear", coordinate_transformation_mode: mode }) };
    },
    34([a, b]) {
      const pads = [0, 3, 1, 2].map(axis => given(b).slice(2 * axis, 2 * axis + 2));
      return { first: graph.op("Pad", [first(a), graph.ints(...pads.map(([before]) => before), ...pads.map(([, after]) => after))]) };
    },
    40: ([a, b], _, to) => ({ last: graph.reshape(graph.op("ReduceMean", [last(a), graph.ints(...given(b))]), ...shape(to)) }),
    54([a, b]) {
      const x = first(a);
      return { first: graph.op("Add", [scaled(x, given(b)), scaled(graph.op("Relu", [x]), given(b).map(n => 1 - n))]) };
    },
  };

  made.set(inputs[0], { last: graph.input("image", shape(inputs[0])) });
  for (const { code, inputs, outputs: [to], options } of steps) {
    if (code === 6) fixed[to] = fixed[inputs[0]];
    else if (code === 124) fixed[to] = dense(given(inputs[0]), shape(to), tensors[inputs[0]].layout);
    else if (known[code]) made.set(to, known[code](inputs, options, to));
    else throw Error(`The model has an unknown step ${code}`);
  }
  outputs.forEach((i, n) => graph.output("out" + n, last(i), shape(i)));
  return { ...graph.finish()[0], shape: shape(inputs[0]) };
}
