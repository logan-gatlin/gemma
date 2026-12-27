import { convert } from "../../libraries/graphics/onnx-tflite.ts";
import { faces } from "../../libraries/graphics/tracked-face.ts";
import { inside } from "../../libraries/graphics/tracked-find.ts";

const box = { x: 50, y: 30, size: 40, turn: 2 }, level = Uint8Array.from({ length: 65536 }, (_, i) => i < 32768 ? 255 : 0);
const steps = {
  search: () => [box],
  study: (_, box) => ({ sure: 1, cut: { box, level }, places: Array.from({ length: 35 }, (_, i) => [...inside(box, [0.5, i ? 0.75 : 0.25]), 0]) }),
  next: () => box,
};
const open = steps => ({ missing: () => [], parts: () => [], open: async () => steps });

export const person = body => ({ ...body(open(steps)), display: undefined });

const spots = [[70, 40], [104, 52], [80, 76]], colors = [[1, 0, 0], [0, 1, 0], [0, 0, 1]], head = [88, 56];
const near = (x, y, [u, v], size) => Math.hypot(x + 0.5 - u, y + 0.5 - v) < size;

export function portrait() {
  const color = (x, y) => colors[spots.findIndex(spot => near(x, y, spot, 4))] ?? (near(x, y, head, 40) ? [0.5, 0.5, 0.5] : [0, 0, 0]);
  return { width: 200, height: 120, data: Uint8Array.from({ length: 96000 }, (_, i) => i % 4 === 3 ? 255 : 255 * color((i >> 2) % 200, Math.floor(i / 800))[i % 4]) };
}

function middle(pixels, size, low, fits) {
  let count = 0, across = 0, down = 0;
  for (let i = 0; i < size * size; i++) if (fits(...[0, 1, 2].map(k => (pixels[3 * i + k] - low) / (1 - low)))) {
    count++;
    across += i % size + 0.5;
    down += Math.floor(i / size) + 0.5;
  }
  return count && { count, at: [across / count, down / count] };
}
const dots = (pixels, size, low) => colors.map(color => middle(pixels, size, low, (...own) => own.every((n, k) => Math.abs(n - color[k]) < 0.4))?.at);

const finder = {
  run(pixels) {
    const boxes = new Float32Array(896 * 16), scores = new Float32Array(896).fill(-9), all = middle(pixels, 128, -1, (...own) => Math.max(...own) > 0.3), [right, left] = dots(pixels, 128, -1);
    if (all && right && left) {
      const wide = 2 * Math.sqrt(all.count / Math.PI);
      boxes.set([...all.at.map(n => n - 4), wide, wide, ...right.map(n => n - 4), ...left.map(n => n - 4)]);
      scores[0] = 9;
    }
    return [boxes, scores];
  },
}, points = {
  run(pixels) {
    const [right, left, mouth] = dots(pixels, 256, 0);
    const at = i => i === 33 || i === 468 ? right : i === 263 || i === 473 ? left : i === 13 ? mouth : i % 2 ? [43, 43] : [213, 213];
    return [Array.from({ length: 478 }, (_, i) => [...at(i) ?? [0, 0], 0]).flat(), [right && left && mouth ? 5 : -5]];
  },
};

export const portrayed = face => ({ ...face(open(faces(finder, points))), display: undefined });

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
    1: [{ 0: 5 }, { 0: 124 }, { 0: 9 }, { 0: 19 }],
    2: [{
      0: [{ 0: [1, 1, 1, 8], 1: 0 }, { 0: [1, 2, 2, 2], 1: 0 }, { 0: [2, 8], 1: 0, 2: 1, 6: sparse }, { 0: [2, 8], 1: 0 }, { 0: [2], 1: 0, 2: 2 }, { 0: [1, 2], 1: 0 }, { 0: [1, 2], 1: 0 }],
      1: [0], 2: [6],
      3: [{ 0: 0, 1: [0], 2: [1], 4: { 0: 2 } }, { 0: 1, 1: [2], 2: [3] }, { 0: 2, 1: [1, 3, 4], 2: [5], 4: { 0: 0 } }, { 0: 3, 1: [5], 2: [6] }],
    }],
    4: [{ 1: 0 }, { 0: floats(3, 5, 7) }, { 0: floats(0, 0) }],
  }));
  const found = Buffer.from(model);
  return [found.includes("DepthToSpace"), found.includes("Relu"), found.includes(floats(0, 3, 0, 0, 0, 0, 0, 5, 0, 0, 0, 0, 7, 0, 0, 0))];
}
