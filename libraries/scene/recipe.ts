import type { Bounds, Mesh, Transform, Vector3 } from "@gemma/core";
import { number, spaces, vector } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { numbersOf, originOf } from "./moved.ts";
import { row } from "./on-card.ts";
import { colorWidth, globeOf } from "./surface.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { eachFrame, eachName, isFrames, type Frames, type Settled } from "./places.ts";
import type { Recipe } from "./laid.ts";
import { checkTriangles, expand } from "./expand.ts";
export { facing, transformAt } from "./expand.ts";

const { abs, max, min } = Math;
export const added = { copy: number(), color: vector(4) };

export function rowsOf(places: Settled | Frames, [a, b, c]: Vector3) {
  if (isFrames(places)) {
    const rows = new Float64Array(row * places.length);
    eachFrame(places, (i, frame) => {
      const at = row * i;
      for (let n = 0; n < 3; n++) {
        const x = rows[at + n] = frame[n], y = rows[at + 4 + n] = frame[3 + n], z = rows[at + 8 + n] = frame[6 + n];
        rows[at + 12 + n] = frame[9 + n] - x * a - y * b - z * c;
      }
      rows[at + 3] = 1;
    });
    return rows;
  }
  const rows = new Float64Array(row * places.length), { position, rotation, scale, color, opacity } = eachName(name => numbersOf(places, name));
  const way = new Float64Array(9);
  for (let i = 0; i < places.length; i++) {
    const at = row * i, k = 3 * i, u = scale[k], v = scale[k + 1], w = scale[k + 2];
    spaces.axes(rotation[k], rotation[k + 1], rotation[k + 2], way);
    for (let n = 0; n < 3; n++) {
      const x = way[n] * u, y = way[3 + n] * v, z = way[6 + n] * w;
      rows[at + n] = x;
      rows[at + 4 + n] = y;
      rows[at + 8 + n] = z;
      rows[at + 12 + n] = position[k + n] - x * a - y * b - z * c;
    }
    rows[at + 3] = opacity[i];
    for (let n = 0; n < 4; n++) rows[at + 16 + n] = color[4 * i + n];
  }
  return rows;
}

export function rowOf(transform: Transform) {
  const { x, y, z, origin } = spaces.solid(transform);
  return Float64Array.of(...x, 1, ...y, 0, ...z, 0, ...origin, 0, 0, 0, 0, 0);
}
export const still = rowOf(spaces.identity(3));

export function product(outer: Float64Array, inner: Float64Array) {
  const rows = new Float64Array(outer.length * inner.length / row);
  for (let o = 0, at = 0; o < outer.length; o += row) for (let i = 0; i < inner.length; i += row, at += row) {
    for (let n = 0; n < 3; n++) for (let k = 0; k < 16; k += 4)
      rows[at + k + n] = outer[o + n] * inner[i + k] + outer[o + 4 + n] * inner[i + k + 1] + outer[o + 8 + n] * inner[i + k + 2] + (k === 12 ? outer[o + 12 + n] : 0);
    rows[at + 3] = outer[o + 3] * inner[i + 3];
    const over = outer[o + 19], all = over + inner[i + 19] * (1 - over), share = all && over / all;
    for (let n = 16; n < 19; n++) rows[at + n] = inner[i + n] + (outer[o + n] - inner[i + n]) * share;
    rows[at + 19] = all;
  }
  return rows;
}

export function spanOf(box: Bounds | null, rows: Float64Array, position?: Float32Array): Bounds | null {
  if (!box) return null;
  const core = box.map(([low, high]) => (low + high) / 2), half = box.map(([low, high]) => (high - low) / 2);
  return three(n => {
    const [p, q, r] = core, [u, v, w] = half, range: [number, number] = [Infinity, -Infinity], ends = [0, 0];
    const visit = (see: (at: number, middle: number, reach: number) => void) => {
      for (let at = n; at < rows.length; at += row) {
        const a = rows[at], b = rows[at + 4], c = rows[at + 8], middle = a * p + b * q + c * r + rows[at + 12];
        see(at, middle, abs(a) * u + abs(b) * v + abs(c) * w);
      }
    };
    visit((at, middle, reach) => {
      if (middle - reach < range[0]) range[0] = middle - reach, ends[0] = at;
      if (middle + reach > range[1]) range[1] = middle + reach, ends[1] = at;
    });
    if (!position || !rows.length) return range;
    const snug: [number, number] = [Infinity, -Infinity], measure = (at: number) => {
      const a = rows[at], b = rows[at + 4], c = rows[at + 8], o = rows[at + 12];
      for (let i = 0; i < position.length; i += 3) {
        const near = a * position[i] + b * position[i + 1] + c * position[i + 2] + o;
        snug[0] = min(snug[0], near), snug[1] = max(snug[1], near);
      }
    };
    ends.forEach(measure);
    visit((at, middle, reach) => {
      if (middle - reach < snug[0] || middle + reach > snug[1]) measure(at);
    });
    return snug;
  });
}

export const recipes = new WeakMap<object, Recipe<Mesh>>();
export function globeStep(mesh: Mesh): number {
  const source = originOf(mesh), copies = recipes.get(source);
  return copies ? globeStep(copies.base) : globeOf(source)?.step ?? 0;
}

export function needTriangles(mesh: Mesh) {
  if (recipes.has(mesh)) checkTriangles(about(mesh).vertices);
}

export function merged({ base, laid: { rows }, each }: Pick<Recipe<Mesh>, "base" | "laid" | "each">) {
  const { mesh, vertices } = about(base);
  const widths = Object.fromEntries(Object.entries(mesh).map(([name, spec]) => [name, spec.type === "number" ? 1 : spec.length as number]));
  return expand(rows, row, vertices, each, { ...widths, color: colorWidth(base) }, name => numbersOf(base, name));
}
