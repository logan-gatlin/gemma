import type { Vector2, Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";

export type Rows = readonly [Vector3, Vector3, Vector3];
export type Corners = readonly [Vector2, Vector2, Vector2];
export const three = <T>(make: (i: number) => T): [T, T, T] => [make(0), make(1), make(2)];
const { cross, dot } = vectors;

export const each = (rows: Rows, change: (n: number, row: number, column: number) => number): Rows => three(i => three(k => change(rows[i][k], i, k)));
export const flipped = (rows: Rows): Rows => three(i => three(k => rows[k][i]));
export const applied = (rows: Rows, v: Vector3): Vector3 => three(i => dot(rows[i], v));
export function product(a: Rows, b: Rows) {
  const columns = flipped(b);
  return flipped(three(i => applied(a, columns[i])));
}

export function inverse([a, b, c]: Rows) {
  const rows: Rows = [cross(b, c), cross(c, a), cross(a, b)], whole = dot(a, rows[0]);
  return flipped(each(rows, n => n / whole));
}

export const xyzOf = ([x, y]: Vector2): Vector3 => [x / y, 1, (1 - x - y) / y];

export function toXyz(primaries: Corners, white: Vector2) {
  const colors = flipped(three(i => xyzOf(primaries[i]))), shares = applied(inverse(colors), xyzOf(white));
  return each(colors, (n, _, i) => n * shares[i]);
}

export function lab([r, g, b]: Vector3): Vector3 {
  const f = (v: number) => v > (6 / 29) ** 3 ? Math.cbrt(v) : (841 / 108) * v + 4 / 29;
  const x = f((0.4124564 * r + 0.3575761 * g + 0.1804375 * b) / 0.95047);
  const y = f(0.2126729 * r + 0.7151522 * g + 0.072175 * b);
  const z = f((0.0193339 * r + 0.119192 * g + 0.9503041 * b) / 1.08883);
  return [116 * y - 16, 500 * (x - y), 200 * (y - z)];
}
