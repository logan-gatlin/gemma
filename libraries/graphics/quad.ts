import type { Size, Vector2, Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";

export type Points = readonly Vector2[];
const { abs } = Math, { cross, dot, minus, mix, plus, times } = vectors;
const signs = [[-1, 1], [1, 1], [1, -1], [-1, -1]];
export const own = ({ width, height }: Size): Points => signs.map(([x, y]) => [x * width / 2, y * height / 2]);
const turnOf = (a: Vector2, b: Vector2, c: Vector2) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);

export function sideOf(points: Points) {
  const turns = points.map((p, i) => turnOf(p, points[(i + 1) % 4], points[(i + 2) % 4])).filter(turn => abs(turn) > 0.01), left = turns.filter(turn => turn > 0).length;
  if (turns.length % 4) throw "Three corners lie on one line";
  if (left % 4) throw left === 2 ? "The sides cross" : "One corner points inward";
  return turns.length && (left ? 1 : -1);
}

export function fromSquare([a, b, c, d]: Points) {
  const e = minus(b, c), f = minus(d, c), g = minus(plus(minus(a, b), c), d);
  const det = e[0] * f[1] - f[0] * e[1], u = (g[0] * f[1] - f[0] * g[1]) / det, v = (e[0] * g[1] - g[0] * e[1]) / det;
  const x: Vector3 = [b[0] - a[0] + u * b[0], b[1] - a[1] + u * b[1], u], y: Vector3 = [d[0] - a[0] + v * d[0], d[1] - a[1] + v * d[1], v], z: Vector3 = [...a, 1];
  return [x, y, z];
}

export function through(points: Points) {
  const [x, y, z] = fromSquare(points), [a, , c] = points;
  const rows = [cross(y, z), cross(z, x), cross(x, y)], scale = 1 / dot(rows[2], [...mix(a, c, 0.5), 1]);
  return rows.map(row => times(row, scale));
}

export function projection(source: Points, destination: Points) {
  if (!sideOf(source) || !sideOf(destination)) throw "The corners collapse onto one line";
  const [u, v, w] = through(source), [x, y, z] = fromSquare(destination);
  const row = (i: number) => plus(plus(times(u, x[i]), v, y[i]), w, z[i]);
  const across = row(0), up = row(1), depth = row(2);
  return (point: Vector2): Vector2 | null => {
    const p: Vector3 = [...point, 1], d = dot(depth, p);
    if (d <= 1e-12 * (abs(depth[0] * p[0]) + abs(depth[1] * p[1]) + abs(depth[2]))) return null;
    const result: Vector2 = [dot(across, p) / d, dot(up, p) / d];
    return result.every(Number.isFinite) ? result : null;
  };
}
