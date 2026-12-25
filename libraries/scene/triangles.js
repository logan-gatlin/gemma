import { createMesh, number, vector } from "@gemma/core";
import { boundsOf, sealed } from "./surface.js";

const { sqrt } = Math;
const most = 10_000_000;
const metre = 100;
export const metres = data => data.map(n => metre * n);
const types = { position: vector(3), normal: vector(3), uv: vector(2), point: number() };

function spread({ data, width, index }, count) {
  if (!index) return data.length === width * count && data instanceof Float32Array ? data : Float32Array.from(data.length > width * count ? data.slice(0, width * count) : data);
  const out = new Float32Array(width * count), known = data.length / width;
  for (let i = 0, at = 0; i < count; i++) {
    const from = index[i];
    if (!(from < known)) throw "This file is damaged";
    for (let k = 0; k < width; k++) out[at++] = data[width * from + k];
  }
  return out;
}

function swap(data, width, i) {
  for (let k = 0; k < width; k++) [data[width * (i + 1) + k], data[width * (i + 2) + k]] = [data[width * (i + 2) + k], data[width * (i + 1) + k]];
}

function sidesOf(position) {
  const out = new Float32Array(position.length);
  for (let i = 0; i < position.length; i += 9) {
    const x = position[i], y = position[i + 1], z = position[i + 2];
    const a = position[i + 3] - x, b = position[i + 4] - y, c = position[i + 5] - z, d = position[i + 6] - x, e = position[i + 7] - y, f = position[i + 8] - z;
    const u = b * f - c * e, v = c * d - a * f, w = a * e - b * d;
    for (let k = i; k < i + 9; k += 3) out[k] = u, out[k + 1] = v, out[k + 2] = w;
  }
  return out;
}

function smoothed(sides, index, groups) {
  const sums = new Map(), keyOf = i => (groups ? groups[i] : 1) * 2 ** 32 + index[i];
  for (let i = 0; i < index.length; i++) {
    if (groups && !groups[i]) continue;
    const key = keyOf(i), sum = sums.get(key) ?? sums.set(key, [0, 0, 0]).get(key);
    for (let k = 0; k < 3; k++) sum[k] += sides[3 * i + k];
  }
  return Float32Array.from(sides, (n, at) => sums.get(keyOf(at / 3 | 0))?.[at % 3] ?? n);
}

function finish(normal, sides) {
  for (let i = 0; i < normal.length; i += 3) {
    let x = normal[i], y = normal[i + 1], z = normal[i + 2], long = sqrt(x * x + y * y + z * z);
    if (!(long > 0 && long < Infinity)) {
      x = sides[i], y = sides[i + 1], z = sides[i + 2];
      long = sqrt(x * x + y * y + z * z);
    }
    const found = long > 0;
    normal[i] = found ? x / long : 0, normal[i + 1] = found ? y / long : 1, normal[i + 2] = found ? z / long : 0;
  }
  return normal;
}

export function triangles(count, given, { smooth, groups, unit = metre } = {}) {
  count -= count % 3;
  if (!count) return null;
  if (count > 3 * most) throw `This holds more than ${most.toLocaleString("en")} triangles`;
  const columns = {};
  for (const [name, column] of Object.entries(given)) if (column) columns[name] = spread(column, count);
  if (unit !== 1) columns.position = columns.position.map(n => unit * n);
  const { position, normal, color } = columns;
  for (let i = 0; i < position.length; i++) if (!Number.isFinite(position[i])) throw "This file is damaged";
  const sides = sidesOf(position);
  if (normal) for (let i = 0; i < count; i += 3) {
    let same = 0;
    for (let k = 3 * i; k < 3 * i + 9; k++) same += normal[k] * sides[k];
    if (same >= 0) continue;
    for (const [name, column] of Object.entries(columns)) swap(column, given[name].width, i);
    for (let k = 3 * i; k < 3 * i + 9; k++) sides[k] = -sides[k];
  }
  if (color?.length === 4 * count && color.every((n, i) => i % 4 < 3 || n >= 1)) columns.color = color.filter((_, i) => i % 4 < 3);
  columns.normal = finish(normal ?? (smooth && given.position.index ? smoothed(sides, given.position.index, groups) : sides.slice()), sides);
  const attributes = Object.fromEntries(Object.keys(columns).map(name => [name, types[name] ?? vector(columns[name].length / count)]));
  return createMesh(attributes, columns, count, [], { box: boundsOf(position), closed: sealed(position) });
}
