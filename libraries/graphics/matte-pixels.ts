import type { Size } from "@gemma/core";

export interface Image extends Size { readonly data: Uint8Array }
export interface Tile { readonly x: number; readonly y: number; readonly size: number; readonly margin: number }
interface Plane extends Size { readonly data: ArrayLike<number>; readonly step?: number; readonly offset?: number }
type Look<T> = (i: number) => T;

const cubic = (x: number) => x < 1 ? (1.5 * x - 2.5) * x * x + 1 : x < 2 ? ((-0.5 * x + 2.5) * x - 4) * x + 2 : 0;

function kernels(size: number, target: number, filter?: number) {
  const scale = size / target, stretch = Math.max(1, scale), reach = (filter === 2 ? 1 : 2) * stretch;
  return Array.from({ length: target }, (_, i) => {
    const middle = (i + 0.5) * scale, from = Math.max(0, Math.floor(middle - reach + 0.5)), to = Math.min(size, Math.floor(middle + reach + 0.5));
    const weights = Array.from({ length: to - from }, (_, n) => {
      const x = Math.abs(from + n + 0.5 - middle) / stretch;
      return filter === 2 ? Math.max(0, 1 - x) : filter ? cubic(x) : Math.fround(cubic(x));
    });
    const sum = weights.reduce((a, b) => a + b, 0);
    return { from, weights: Float32Array.from(weights, weight => filter ? Math.round(weight / sum * 2 ** 22) / 2 ** 22 : weight / sum) };
  });
}

export function resample({ data, width, height, step = 1, offset = 0 }: Plane, wide: number, high: number, filter?: 2 | 3) {
  const across = kernels(width, wide, filter), down = kernels(height, high, filter);
  const byte = (value: number) => Math.max(0, Math.min(255, Math.round(value)));
  const ring = new Map<number, Float32Array>(), out = new Float32Array(wide * high);
  const line = (y: number) => {
    const row = new Float32Array(wide), start = y * width * step + offset;
    for (let x = 0; x < wide; x++) {
      const { from, weights } = across[x];
      let sum = 0;
      for (let n = 0, i = start + from * step; n < weights.length; n++, i += step) sum += weights[n] * data[i];
      row[x] = filter ? byte(sum) : sum;
    }
    return row;
  };
  const sums = filter && new Float64Array(wide);
  for (let y = 0; y < high; y++) {
    sums?.fill(0);
    const { from, weights } = down[y], at = y * wide;
    for (const key of ring.keys()) if (key < from) ring.delete(key);
    for (let n = 0; n < weights.length; n++) {
      let row = ring.get(from + n);
      if (!row) ring.set(from + n, row = line(from + n));
      const weight = weights[n];
      if (sums) for (let x = 0; x < wide; x++) sums[x] += weight * row[x];
      else for (let x = 0; x < wide; x++) out[at + x] += weight * row[x];
    }
    if (sums) for (let x = 0; x < wide; x++) out[at + x] = byte(sums[x]);
  }
  return out;
}

export function flatten({ data }: Pick<Image, "data">) {
  let i = 3;
  while (i < data.length && data[i] === 255) i += 4;
  if (i >= data.length) return data;
  const out = new Uint8Array(data);
  for (i = 0; i < out.length; i += 4) {
    const alpha = out[i + 3];
    if (alpha === 255) continue;
    for (let c = 0; c < 3; c++) out[i + c] = (out[i + c] * alpha + 128 * (255 - alpha)) / 255 + 0.5;
    out[i + 3] = 255;
  }
  return out;
}

const mean = [0.485, 0.456, 0.406], spread = [0.229, 0.224, 0.225];

export function overview({ width, height, data }: Image, size: number) {
  const out = new Float32Array(3 * size * size);
  for (let c = 0; c < 3; c++) {
    const plane = resample({ data, width, height, step: 4, offset: c }, size, size), at = c * size * size;
    for (let i = 0; i < plane.length; i++) out[at + i] = (Math.min(1, Math.max(0, plane[i] / 255)) - mean[c]) / spread[c];
  }
  return out;
}

export function matte(alpha: ArrayLike<number>, size: number, { width, height }: Size) {
  return Uint8Array.from(resample({ data: alpha, width: size, height: size }, width, height), level => Math.min(1, Math.max(0, level)) * 255 + 0.5);
}

export const unsure = 128, loose = 129, drawn = 130;
const open = (level: number) => level >= unsure && level <= drawn;
const fine = 8, solid = 0.12;

export function distance(inside: Look<unknown>, width: number, height: number, reach: number) {
  const far = reach + 1, rows = new Uint16Array(width * height), out = new Uint16Array(width * height).fill(far * fine);
  for (let x = 0; x < width; x++) rows[x] = inside(x) ? 0 : far;
  for (let i = width; i < rows.length; i++) rows[i] = inside(i) ? 0 : Math.min(far, rows[i - width] + 1);
  for (let i = rows.length - width - 1; i >= 0; i--) rows[i] = Math.min(rows[i], rows[i + width] + 1);
  const spots = new Int32Array(width), starts = new Float64Array(width + 1);
  for (let y = 0; y < height; y++) {
    const row = y * width;
    let count = 0;
    for (let x = 0; x < width; x++) {
      const g = rows[row + x];
      if (g >= far) continue;
      let start = 0;
      while (count) {
        const p = spots[count - 1], h = rows[row + p];
        start = (x * x + g * g - p * p - h * h) / (2 * (x - p));
        if (start > starts[count - 1]) break;
        count--;
      }
      spots[count] = x;
      starts[count++] = count === 1 ? -Infinity : start;
    }
    for (let x = 0, n = 0; count && x < width; x++) {
      while (n + 1 < count && starts[n + 1] < x) n++;
      const g = rows[row + spots[n]], d = Math.hypot(x - spots[n], g);
      if (d < far) out[row + x] = d * fine + 0.5;
    }
  }
  return out;
}

function around(width: number, height: number, reach: number, value: Look<number>) {
  const cell = Math.max(1, Math.round(reach / 8)), columns = Math.ceil(width / cell), rows = Math.ceil(height / cell);
  let field = new Float32Array(columns * rows);
  for (let y = 0, i = 0; y < height; y++) {
    const row = Math.floor(y / cell) * columns;
    for (let x = 0; x < width; x++, i++) field[row + Math.floor(x / cell)] += value(i);
  }
  const radius = Math.max(1, Math.round(reach / cell)), side = 2 * radius + 1;
  for (const [count, length, step, next] of [[rows, columns, 1, columns], [columns, rows, columns, 1]]) {
    const out = new Float32Array(field.length);
    for (let n = 0; n < count; n++) {
      let sum = 0;
      for (let i = -radius; i < length; i++) {
        if (i + radius < length) sum += field[n * next + (i + radius) * step];
        if (i > radius) sum -= field[n * next + (i - radius - 1) * step];
        if (i >= 0) out[n * next + i * step] = sum;
      }
    }
    field = out;
  }
  const at = (x: number, y: number) => field[Math.min(rows - 1, Math.max(0, y)) * columns + Math.min(columns - 1, Math.max(0, x))] / (side * cell);
  return (i: number) => {
    const x = (i % width + 0.5) / cell - 0.5, y = (Math.floor(i / width) + 0.5) / cell - 0.5, left = Math.floor(x), top = Math.floor(y), u = x - left, v = y - top;
    return (1 - v) * ((1 - u) * at(left, top) + u * at(left + 1, top)) + v * ((1 - u) * at(left, top + 1) + u * at(left + 1, top + 1));
  };
}

function sharp(matte: Uint8Array, width: number, height: number) {
  const step = (i: number) => {
    const level = matte[i], across = i % width < width - 1 ? matte[i + 1] - level : 0, down = i + width < matte.length ? matte[i + width] - level : 0;
    return across || down ? Math.hypot(across, down) : 0;
  };
  const steps = around(width, height, 4, step), blur = around(width, height, 4, i => matte[i] * (255 - matte[i]) / 63.75);
  const side = (i: number) => matte[i] > 127, marks = new Uint8Array(matte.length);
  let edges = 0, found = 0;
  for (let i = 0; i < matte.length; i++) {
    if (!(i % width < width - 1 && side(i) !== side(i + 1) || i + width < matte.length && side(i) !== side(i + width))) continue;
    edges++;
    if (blur(i) < steps(i)) found += marks[i] = 1;
  }
  return 2 * found > edges ? marks : null;
}

export function trimap(matte: Uint8Array, { width, height }: Size, edge: number, first: boolean) {
  const long = Math.max(width, height), widest = Math.max(4, Math.min(1024, Math.round(long * edge))), narrow = Math.max(2, widest / 10);
  const outside = distance(i => matte[i] > 12, width, height, widest), inside = distance(i => matte[i] < 243, width, height, widest);
  const marks = first ? sharp(matte, width, height) : null, hard = marks && distance(i => marks[i], width, height, widest);
  const soft = around(width, height, widest, i => matte[i] * (255 - matte[i]) / 16256.25), usual = long * 0.0012, out = new Uint8Array(matte.length);
  for (let i = 0; i < out.length; i++) {
    const level = matte[i];
    if (hard && hard[i] <= widest * fine) {
      out[i] = drawn;
      continue;
    }
    if (level > 12 && level < 243) {
      out[i] = soft(i) > 1.5 * usual ? loose : unsure;
      continue;
    }
    const near = level < 128 ? outside[i] : inside[i];
    out[i] = level < 128 ? 0 : 255;
    if (near > widest * fine) continue;
    const excess = soft(i) / usual - 1, limit = narrow + Math.min(1, Math.max(0, excess)) * ((level < 128 ? widest : widest / 3) - narrow);
    if (near <= Math.max(narrow, limit) * fine) out[i] = excess > 0.5 ? loose : unsure;
  }
  return out;
}

export function tiles(map: Uint8Array, { width, height }: Size, close: boolean, size: number, margin: number) {
  const cell = 32, columns = Math.ceil(width / cell), rows = Math.ceil(height / cell), cells = new Uint8Array(columns * rows);
  for (let i = 0; i < map.length; i++) if (open(map[i]) && map[i] === loose === close) cells[Math.floor(Math.floor(i / width) / cell) * columns + Math.floor(i % width / cell)] = 1;
  const core = Math.floor((size - 2 * margin) / cell), out: Tile[] = [];
  const place = (count: number, from: number, length: number) => Math.max(0, Math.min(length - size, Math.round((from + count / 2) * cell - size / 2)));
  for (let top = 0; top < rows; top++) {
    if (!cells.subarray(top * columns, (top + 1) * columns).includes(1)) continue;
    const bottom = Math.min(rows, top + core), used = (x: number) => {
      for (let y = top; y < bottom; y++) if (cells[y * columns + x]) return true;
      return false;
    };
    for (let left = 0; left < columns; left++) {
      if (!used(left)) continue;
      const right = Math.min(columns, left + core);
      let first = bottom, last = top, end = left;
      for (let y = top; y < bottom; y++) for (let x = left; x < right; x++) if (cells[y * columns + x]) {
        first = Math.min(first, y);
        last = Math.max(last, y + 1);
        end = Math.max(end, x + 1);
      }
      out.push({ x: place(end - left, left, width), y: place(last - first, first, height), size, margin });
      left = right - 1;
    }
    top = bottom - 1;
  }
  return out;
}

export function crop({ width, height, data }: Image, map: Uint8Array, { x, y, size }: Tile, target: number) {
  const area = size * size, small = new Float32Array(3 * area), out = new Float32Array(4 * target * target), right = Math.min(size, width - x), bottom = Math.min(size, height - y);
  for (let v = 0; v < bottom; v++) for (let u = 0, i = (y + v) * width + x, j = v * size; u < right; u++, i++, j++)
    for (let c = 0; c < 3; c++) small[c * area + j] = data[4 * i + c] / 127.5 - 1;
  for (let c = 0; c < 3; c++) {
    const plane = small.subarray(c * area, (c + 1) * area), at = c * target * target;
    if (size === target) out.set(plane, at);
    else out.set(resample({ data: plane, width: size, height: size }, target, target).map(level => Math.min(1, Math.max(-1, level))), at);
  }
  const scale = size / target, at = 3 * target * target;
  for (let v = 0, j = at; v < target; v++) for (let u = 0; u < target; u++, j++) {
    const left = Math.floor(u * scale), top = Math.floor(v * scale);
    if (left >= right || top >= bottom) continue;
    const level = map[(y + top) * width + x + left];
    out[j] = open(level) ? 0.5 : level / 255;
  }
  return out;
}

export class Blend {
  readonly width: number;
  readonly height: number;
  readonly sums: Float32Array;
  readonly weights: Float32Array;

  constructor({ width, height }: Size) {
    this.width = width;
    this.height = height;
    this.sums = new Float32Array(width * height);
    this.weights = new Float32Array(width * height);
  }

  add(alpha: ArrayLike<number>, target: number, { x, y, size, margin }: Tile) {
    const { width, height } = this, levels = size === target ? alpha : resample({ data: alpha, width: target, height: target }, size, size), trust = (target / size) ** 6;
    const ramp = (n: number, from: number, length: number) => {
      const before = from > 0 ? (n + 0.5) / margin : 1, after = from + size < length ? (size - n - 0.5) / margin : 1;
      return Math.min(1, before, after);
    };
    for (let v = 0; v < Math.min(size, height - y); v++) {
      const down = trust * ramp(v, y, height);
      for (let u = 0, i = (y + v) * width + x, j = v * size; u < Math.min(size, width - x); u++, i++, j++) {
        const weight = down * ramp(u, x, width);
        this.sums[i] += weight * levels[j];
        this.weights[i] += weight;
      }
    }
  }

  finish(map: Uint8Array, matte: Uint8Array) {
    const { width, height, sums, weights } = this, reach = Math.max(8, Math.max(width, height) * 0.025);
    const found = map.map((level, i) => {
      if (!open(level)) return level;
      if (!weights[i]) return matte[i];
      const sure = Math.max(0, matte[i] - 230) / 25;
      return Math.min(255, Math.max(0, 255 * sums[i] / weights[i]) * (1 + solid * sure) + 0.5);
    });
    const drift = around(width, height, reach, i => found[i] - matte[i]);
    return found.map((level, i) => {
      if (!open(map[i]) || map[i] === drawn) return level;
      const doubt = Math.min(1, Math.max(0, Math.abs(drift(i)) / (510 * reach) - 0.08) / 0.12);
      return level + doubt * (matte[i] - level) + 0.5;
    });
  }
}

export const tidy = (matte: Uint8Array) => matte.map(level => level < 6 ? 0 : level > 249 ? 255 : level);

const largest = 16e6;

function foreground({ width, height, data }: Image, matte: Uint8Array) {
  const shrink = Math.min(1, Math.sqrt(largest / (width * height))), finest = [Math.max(1, Math.round(width * shrink)), Math.max(1, Math.round(height * shrink))];
  const start = [0, 0, 0, 0, 0, 0], counts = [1e-5, 1e-5];
  for (let i = 0; i < matte.length; i++) {
    const side = matte[i] > 229 ? 0 : matte[i] < 26 ? 1 : -1;
    if (side < 0 || !data[4 * i + 3]) continue;
    counts[side]++;
    for (let c = 0; c < 3; c++) start[3 * side + c] += data[4 * i + c];
  }
  const levels = Math.max(1, Math.ceil(Math.log2(Math.max(...finest))));
  let last = { w: 1, h: 1, colors: Float32Array.from(start, (sum, i) => sum / 255 / counts[i < 3 ? 0 : 1]) };
  for (let level = 0; level <= levels; level++) {
    const w = Math.round(finest[0] ** (level / levels)), h = Math.round(finest[1] ** (level / levels));
    const image = new Float32Array(3 * w * h), alpha = new Float32Array(w * h), colors = new Float32Array(6 * w * h);
    for (let y = 0, i = 0; y < h; y++) {
      const row = Math.floor(y * height / h) * width, before = Math.floor(y * last.h / h) * last.w;
      for (let x = 0; x < w; x++, i++) {
        const from = row + Math.floor(x * width / w), old = 6 * (before + Math.floor(x * last.w / w));
        alpha[i] = matte[from] / 255;
        for (let c = 0; c < 3; c++) image[3 * i + c] = data[4 * from + 3] ? data[4 * from + c] / 255 : 0.5;
        for (let c = 0; c < 6; c++) colors[6 * i + c] = last.colors[old + c];
      }
    }
    for (let turn = w <= 32 && h <= 32 ? 10 : 2; turn > 0; turn--) {
      for (let y = 0, i = 0; y < h; y++) {
        for (let x = 0; x < w; x++, i++) {
          const a = alpha[i], b = 1 - a, west = x ? i - 1 : i, east = x < w - 1 ? i + 1 : i, north = y ? i - w : i, south = y < h - 1 ? i + w : i;
          const dw = 1e-5 + Math.abs(a - alpha[west]), de = 1e-5 + Math.abs(a - alpha[east]), dn = 1e-5 + Math.abs(a - alpha[north]), ds = 1e-5 + Math.abs(a - alpha[south]);
          const pull = dw + de + dn + ds, aa = a * a + pull, bb = b * b + pull, ab = a * b, scale = 1 / (aa * bb - ab * ab), at = 6 * i;
          for (let c = 0; c < 3; c++) {
            const seen = image[3 * i + c];
            const f = a * seen + dw * colors[6 * west + c] + de * colors[6 * east + c] + dn * colors[6 * north + c] + ds * colors[6 * south + c];
            const g = b * seen + dw * colors[6 * west + c + 3] + de * colors[6 * east + c + 3] + dn * colors[6 * north + c + 3] + ds * colors[6 * south + c + 3];
            colors[at + c] = Math.min(1, Math.max(0, scale * (bb * f - ab * g)));
            colors[at + c + 3] = Math.min(1, Math.max(0, scale * (aa * g - ab * f)));
          }
        }
      }
    }
    last = { w, h, colors };
  }
  return last;
}

export function cutout({ width, height, data }: Image, matte: Uint8Array) {
  const found = matte.some(level => level && level < 255) ? foreground({ width, height, data }, matte) : null;
  const out = new Uint8Array(data), mask = new Uint8Array(matte.length), exact = found?.w === width && found.h === height;
  for (let y = 0, i = 0, at = 0; y < height; y++) {
    for (let x = 0; x < width; x++, i++, at += 4) {
      const level = mask[i] = (matte[i] * data[at + 3] / 255 + 0.5) | 0;
      if (!level) {
        out[at] = out[at + 1] = out[at + 2] = out[at + 3] = 0;
        continue;
      }
      out[at + 3] = level;
      if (!found || matte[i] === 255) continue;
      const from = 6 * (exact ? i : Math.floor(y * found.h / height) * found.w + Math.floor(x * found.w / width)), a = matte[i] / 255;
      for (let c = 0; c < 3; c++) {
        let color = found.colors[from + c];
        if (!exact) color += a * (data[at + c] / 255 - a * color - (1 - a) * found.colors[from + c + 3]);
        out[at + c] = Math.min(1, Math.max(0, color)) * 255 + 0.5;
      }
    }
  }
  return { data: out, mask };
}
