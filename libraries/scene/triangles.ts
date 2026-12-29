import { number, vector, type Kind, type Numbers } from "@gemma/core";
import { atMost, meshOf } from "@gemma/core/internal.ts";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { boundsOf, sealed } from "./surface.ts";

export interface Listing { readonly data: Numbers | Float32Array | Uint32Array; readonly width: number; readonly index?: ArrayLike<number> | null }
const { sqrt } = Math;
const most = 10_000_000;
const metre = 100;
export function metres(data: Numbers): number[];
export function metres<D extends Float32Array | Uint32Array>(data: D): D;
export function metres(data: Numbers | Float32Array | Uint32Array) {
  return data.map(n => metre * n);
}
const types: Readonly<Record<string, Kind | undefined>> = { position: vector(3), normal: vector(3), uv: vector(2), point: number() };

function spread({ data, width, index }: Listing, count: number) {
  if (!index) return data.length === width * count && data instanceof Float32Array ? data : Float32Array.from(data.length > width * count ? data.slice(0, width * count) : data);
  const out = new Float32Array(width * count), known = data.length / width;
  for (let i = 0, at = 0; i < count; i++) {
    const from = index[i];
    if (!(from < known)) throw "This file is damaged";
    for (let k = 0; k < width; k++) out[at++] = data[width * from + k];
  }
  return out;
}

function swap(data: Float32Array, width: number, i: number) {
  for (let k = 0; k < width; k++) [data[width * (i + 1) + k], data[width * (i + 2) + k]] = [data[width * (i + 2) + k], data[width * (i + 1) + k]];
}

function sidesOf(position: Float32Array) {
  const out = new Float32Array(position.length);
  for (let i = 0; i < position.length; i += 9) {
    const x = position[i], y = position[i + 1], z = position[i + 2];
    const a = position[i + 3] - x, b = position[i + 4] - y, c = position[i + 5] - z, d = position[i + 6] - x, e = position[i + 7] - y, f = position[i + 8] - z;
    const u = b * f - c * e, v = c * d - a * f, w = a * e - b * d;
    for (let k = i; k < i + 9; k += 3) out[k] = u, out[k + 1] = v, out[k + 2] = w;
  }
  return out;
}

function smoothed(sides: Float32Array, index: ArrayLike<number>, groups: ArrayLike<number> | null | undefined) {
  const sums = new Map<number, [number, number, number]>(), keyOf = (i: number) => (groups ? groups[i] : 1) * 2 ** 32 + index[i];
  for (let i = 0; i < index.length; i++) {
    if (groups && !groups[i]) continue;
    const key = keyOf(i);
    let sum = sums.get(key);
    if (!sum) sums.set(key, sum = [0, 0, 0]);
    for (let k = 0; k < 3; k++) sum[k] += sides[3 * i + k];
  }
  return Float32Array.from(sides, (n, at) => sums.get(keyOf(at / 3 | 0))?.[at % 3] ?? n);
}

function finish(normal: Float32Array, sides: Float32Array) {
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

export function triangles(count: number, given: { readonly [name in string]?: Listing | null } & { readonly position: Listing }, { smooth, groups, unit = metre }: { readonly smooth?: boolean; readonly groups?: ArrayLike<number> | null; readonly unit?: number } = {}) {
  count -= count % 3;
  if (!count) return null;
  atMost(count / 3, most, "triangles");
  const columns: Record<string, Float32Array> = {};
  for (const [name, column] of Object.entries(given)) if (column) columns[name] = spread(column, count);
  if (unit !== 1) columns.position = columns.position.map(n => unit * n);
  const { position } = columns, { normal, color }: Partial<typeof columns> = columns;
  for (let i = 0; i < position.length; i++) if (!Number.isFinite(position[i])) throw "This file is damaged";
  const sides = sidesOf(position);
  if (normal) for (let i = 0; i < count; i += 3) {
    let same = 0;
    for (let k = 3 * i; k < 3 * i + 9; k++) same += normal[k] * sides[k];
    if (same >= 0) continue;
    for (const column of Object.values(columns)) swap(column, column.length / count, i);
    for (let k = 3 * i; k < 3 * i + 9; k++) sides[k] = -sides[k];
  }
  if (color?.length === 3 * count) {
    const rgba = columns.color = new Float32Array(4 * count);
    for (let i = 0, j = 0; i < color.length; i += 3, j += 4) {
      rgba[j] = color[i], rgba[j + 1] = color[i + 1], rgba[j + 2] = color[i + 2], rgba[j + 3] = 1;
    }
  }
  columns.normal = finish(normal ?? (smooth && given.position.index ? smoothed(sides, given.position.index, groups) : sides.slice()), sides);
  const attributes = Object.fromEntries(Object.keys(columns).map(name => [name, types[name] ?? vector(columns[name].length / count)]));
  return fromRecord(meshOf(attributes), { ...columns, box: boundsOf(position), closed: sealed(position) });
}
