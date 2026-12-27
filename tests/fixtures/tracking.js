import { convert } from "../../libraries/graphics/onnx-tflite.ts";
import { inside } from "../../libraries/graphics/tracked-find.ts";

const box = { x: 50, y: 30, size: 40, turn: 2 }, level = Uint8Array.from({ length: 65536 }, (_, i) => i < 32768 ? 255 : 0);
const steps = {
  search: () => [box],
  study: (_, box) => ({ sure: 1, cut: { box, level }, places: Array.from({ length: 35 }, (_, i) => [...inside(box, [0.5, i ? 0.75 : 0.25]), 0]) }),
  next: () => box,
};
const model = { missing: () => [], parts: () => [], open: async () => steps };

export const person = (body, find) => ({ ...body, execute: async (given, last) => find(given, last, model), display: undefined });

function tiny(model) {
  const bytes = new Uint8Array(4096), file = new DataView(bytes.buffer);
  let end = 4;
  function take(size) {
    const at = end;
    end += size + 3 & ~3;
    return at;
  }
  function put(value) {
    if (value instanceof Uint8Array) {
      const at = take(4 + value.length);
      file.setUint32(at, value.length, true);
      bytes.set(value, at + 4);
      return at;
    }
    if (Array.isArray(value)) {
      const at = take(4 + 4 * value.length);
      file.setUint32(at, value.length, true);
      value.forEach((one, i) => set(at + 4 + 4 * i, one));
      return at;
    }
    const count = Math.max(...Object.keys(value)) + 1, fields = take(4 + 2 * count), at = take(4 + 4 * count);
    file.setUint16(fields, 4 + 2 * count, true);
    file.setInt32(at, at - fields, true);
    for (const [key, one] of Object.entries(value)) {
      file.setUint16(fields + 4 + 2 * key, 4 + 4 * key, true);
      set(at + 4 + 4 * key, one);
    }
    return at;
  }
  function set(at, value) {
    if (typeof value === "number") file.setInt32(at, value, true);
    else file.setUint32(at, put(value) - at, true);
  }
  set(0, model);
  return bytes;
}

const floats = (...values) => new Uint8Array(Float32Array.from(values).buffer);

export function net() {
  const small = values => ({ 0: Uint8Array.from(values) });
  const sparse = { 0: [0, 1], 2: [{ 0: 0, 1: 2 }, { 0: 1, 2: 3, 3: small([0, 2, 3]), 4: 3, 5: small([1, 7, 4]) }] };
  const { model } = convert(tiny({
    1: [{ 0: 5 }, { 0: 124 }, { 0: 9 }],
    2: [{
      0: [{ 0: [1, 1, 1, 8], 1: 0 }, { 0: [1, 2, 2, 2], 1: 0 }, { 0: [2, 8], 1: 0, 2: 1, 6: sparse }, { 0: [2, 8], 1: 0 }, { 0: [2], 1: 0, 2: 2 }, { 0: [1, 2], 1: 0 }],
      1: [0], 2: [5],
      3: [{ 0: 0, 1: [0], 2: [1], 4: { 0: 2 } }, { 0: 1, 1: [2], 2: [3] }, { 0: 2, 1: [1, 3, 4], 2: [5], 4: { 0: 0 } }],
    }],
    4: [{ 1: 0 }, { 0: floats(3, 5, 7) }, { 0: floats(0, 0) }],
  }));
  const found = Buffer.from(model);
  return [found.includes("DepthToSpace"), found.includes(floats(0, 3, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 7, 0, 0, 0))];
}
