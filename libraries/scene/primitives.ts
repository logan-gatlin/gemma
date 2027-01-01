import type { Mesh, Numbers, Vector2, Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { createSurface, gridColumns } from "./surface.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { stand, viewOf } from "./view.ts";

interface Cube { readonly name: string; readonly right: Vector3; readonly up: Vector3; readonly out: Vector3 }
interface Hinge { readonly face: number; readonly edge: number }
type Grid = ReturnType<typeof gridColumns>;
const { unit, dot, cross, plus, times } = vectors, { PI, sin, cos, atan, atan2, hypot } = Math;
const { right, up, forward } = viewOf(stand), front = times(forward, -1);

const cube: readonly Cube[] = [
  { name: "Front", right: [1, 0, 0], up: [0, 1, 0], out: [0, 0, 1] },
  { name: "Right", right: [0, 0, -1], up: [0, 1, 0], out: [1, 0, 0] },
  { name: "Back", right: [-1, 0, 0], up: [0, 1, 0], out: [0, 0, -1] },
  { name: "Left", right: [0, 0, 1], up: [0, 1, 0], out: [-1, 0, 0] },
  { name: "Top", right: [1, 0, 0], up: [0, 0, -1], out: [0, 1, 0] },
  { name: "Bottom", right: [1, 0, 0], up: [0, 0, 1], out: [0, -1, 0] },
], sides = cube.map((side, id) => ({ ...side, id }));

const onCube = ({ right, up, out }: Cube, s: number, t: number): Vector3 => three(k => out[k] + s * right[k] + t * up[k] + 0);
const corners: readonly Vector2[] = [[0, 0], [1, 0], [1, 1], [0, 1]];
const cubeCorners = sides.map(side => corners.map(([u, v]) => onCube(side, 2 * u - 1, 2 * v - 1).join()));
const hinges = cubeCorners.map(own => own.map((from, edge): Hinge | null => {
  const to = own[(edge + 1) % 4];
  for (const [face, other] of cubeCorners.entries())
    for (let k = 0; k < 4; k++) if (other[k] === to && other[(k + 1) % 4] === from) return { face, edge: k };
  return null;
}));

function lines(divisions: number, round: boolean) {
  return Array.from({ length: divisions + 1 }, (_, i) => {
    const t = (2 * i - divisions) / divisions;
    return round && Math.abs(t) < 1 ? Math.tan(t * Math.PI / 4) : t;
  });
}

function pointOf(side: Cube, s: number, t: number, round: boolean) {
  const point = onCube(side, s, t);
  return round ? unit(point) ?? point : point;
}

function remember<T>(cache: Map<string, T>, key: string, weigh: (made: T) => number, build: () => T) {
  const result = cache.get(key) ?? build();
  cache.delete(key);
  let room = 3e6 - weigh(result);
  [...cache].reverse().forEach(([old, made], i) => {
    if (i > 6 || (room -= weigh(made)) < 0) cache.delete(old);
  });
  cache.set(key, result);
  return result;
}

function globeUV(point: Numbers): Vector2 {
  const x = dot(point, right), y = dot(point, up), z = dot(point, front);
  return [0.5 + atan2(x, z) / (2 * PI), 0.5 + atan2(y, hypot(x, z)) / PI];
}

const patterns = new Map<string, Grid>();
const pattern = (shape: string, divisions: number) => remember(patterns, shape + divisions, ({ face }) => face.length, () => {
  const round = shape === "Sphere", line = lines(divisions, round);
  return gridColumns((shape === "Plane" ? sides.slice(0, 1) : sides).map(side => ({
    id: round ? 0 : side.id, columns: divisions, rows: divisions,
    point(column: number, row: number) {
      const p = pointOf(side, line[column], line[row], round);
      return [...p, ...(round ? p : side.out)];
    },
  })), round ? globeUV : undefined);
});

function ellipsoidNormals(ball: Float32Array, half: Numbers) {
  const longest = Math.max(...half) || 1, [a, b, c] = half.map(n => n / longest);
  const result = new Float32Array(ball.length), i = b * c, j = a * c, k = a * b;
  for (let at = 0; at < ball.length; at += 3) {
    let x = ball[at] * i, y = ball[at + 1] * j, z = ball[at + 2] * k;
    const steep = Math.sqrt(x * x + y * y + z * z);
    if (steep > 0) {
      const grow = 1 / steep;
      x *= grow;
      y *= grow;
      z *= grow;
    } else {
      x = ball[at];
      y = ball[at + 1];
      z = ball[at + 2];
    }
    result[at] = x;
    result[at + 1] = y;
    result[at + 2] = z;
  }
  return result;
}

function around(half: Numbers, along: Vector3) {
  let sum = 0;
  for (let i = 0; i < 128; i++) {
    const angle = PI * i / 128, way = plus(times(along, cos(angle)), front, -sin(angle));
    sum += hypot(...way.map((n, k) => half[k] * n));
  }
  return sum * PI / 128;
}

function onGlobe(ball: Float32Array, n: number) {
  const line = lines(n, true);
  return (u: number, v: number) => {
    const longitude = (u - 0.5) * 2 * PI, latitude = (v - 0.5) * PI;
    const east = plus(times(right, cos(longitude)), front, -sin(longitude));
    const ray = plus(times(cross(east, up), cos(latitude)), up, sin(latitude)), north = cross(ray, east);
    const side = sides.reduce((best, side) => dot(ray, side.out) > dot(ray, best.out) ? side : best);
    const cell = (axis: Vector3) => {
      const s = dot(ray, axis) / dot(ray, side.out), k = Math.max(0, Math.min(n - 1, Math.floor(n * (0.5 + 2 * atan(s) / PI))));
      return [k, (s - line[k]) / (line[k + 1] - line[k])];
    };
    const [c, x] = cell(side.right), [r, y] = cell(side.up), i = 6 * ((side.id * n + r) * n + c) + (y > x ? 3 : 0);
    const project = (k: number, axis: Vector3) => ball[3 * k] * axis[0] + ball[3 * k + 1] * axis[1] + ball[3 * k + 2] * axis[2];
    const a = project(i, east), b = project(i, north), du1 = project(i + 1, east) - a, dv1 = project(i + 1, north) - b;
    const du2 = project(i + 2, east) - a, dv2 = project(i + 2, north) - b, area = du1 * dv2 - du2 * dv1;
    const s = (b * du2 - a * dv2) / area, t = (a * dv1 - b * du1) / area;
    return { i, weights: [1 - s - t, s, t], du1, dv1, du2, dv2, area };
  };
}

function build(shape: string, size: Numbers, divisions: number) {
  const round = shape === "Sphere", flat = shape === "Plane", half = size.map(n => n / 2);
  const { position: whole, normal, uv, face } = pattern(shape, divisions), position = new Float32Array(whole.length);
  for (let i = 0; i < whole.length; i += 3) {
    position[i] = whole[i] * half[0];
    position[i + 1] = whole[i + 1] * half[1];
    position[i + 2] = whole[i + 2] * half[2];
  }
  if (round) {
    const size: Vector2 = [2 * around(half, right), around(half, up)];
    const neighbors = [null, { face: 0, edge: 3 }, null, { face: 0, edge: 1 }];
    return createSurface({ position, normal: half.every(n => n === half[0]) ? normal : ellipsoidNormals(normal, half), uv, face },
      [{ id: 0, name: "Globe", corners, neighbors, size }], { step: 0.5 / divisions, locate: onGlobe(whole, divisions) });
  }
  const length = (axis: Vector3) => size[axis.findIndex(n => n)];
  return createSurface({ position, normal, uv, face }, (flat ? sides.slice(0, 1) : sides).map(({ id, name, right, up }) => ({
    id, name, corners, neighbors: hinges[id].map(hinge => flat ? null : hinge), size: [length(right), length(up)],
  })));
}

const recent = new Map<string, ReturnType<typeof build>>();
export const largest = 1e30;
export function surfaceOf(shape: string, size: readonly number[], divisions: number) {
  if (Math.max(...size) > largest) throw "The mesh is too large";
  const settings = [shape, size.map(n => Math.max(0, n)), divisions] as const;
  return remember(recent, JSON.stringify(settings), made => about(made).vertices, () => build(...settings));
}

export const previewBox = () => surfaceOf("Box", [100, 100, 100], 1) as Mesh;
