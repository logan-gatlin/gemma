import type { Mesh, Numbers, Vector2, Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { createSurface, gridColumns } from "./surface.ts";
import { three } from "@gemma/graphics/matrices.ts";

interface Cube { readonly name: string; readonly right: Vector3; readonly up: Vector3; readonly out: Vector3 }
interface Hinge { readonly face: number; readonly edge: number }
type Grid = ReturnType<typeof gridColumns>;
const { unit } = vectors;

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
  let room = 1e6 - weigh(result);
  [...cache].reverse().forEach(([old, made], i) => {
    if (i > 6 || (room -= weigh(made)) < 0) cache.delete(old);
  });
  cache.set(key, result);
  return result;
}

const patterns = new Map<string, Grid>();
const pattern = (shape: string, divisions: number) => remember(patterns, shape + divisions, ({ face }) => face.length, () => {
  const round = shape === "Sphere", line = lines(divisions, round);
  return gridColumns((shape === "Plane" ? sides.slice(0, 1) : sides).map(side => ({
    id: side.id, columns: divisions, rows: divisions,
    point(column: number, row: number) {
      const p = pointOf(side, line[column], line[row], round);
      return [...p, ...(round ? p : side.out)];
    },
  })));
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

function arc(along: number, out: number) {
  let sum = 0;
  for (let i = 0; i <= 32; i++) {
    const a = (i / 32 - 0.5) * Math.PI / 2, weight = i % 32 ? 2 + 2 * (i % 2) : 1;
    sum += weight * Math.hypot(along * Math.cos(a), out * Math.sin(a));
  }
  return sum * Math.PI / 2 / 96;
}

function build(shape: string, size: Numbers, divisions: number) {
  const round = shape === "Sphere", flat = shape === "Plane", half = size.map(n => n / 2);
  const { position: whole, normal, uv, face } = pattern(shape, divisions), position = new Float32Array(whole.length);
  for (let i = 0; i < whole.length; i += 3) {
    position[i] = whole[i] * half[0];
    position[i + 1] = whole[i + 1] * half[1];
    position[i + 2] = whole[i + 2] * half[2];
  }
  const ball = half.every(n => n === half[0]);
  const reach = (axis: Vector3) => half[axis.findIndex(n => n)];
  return createSurface({ position, normal: round && !ball ? ellipsoidNormals(normal, half) : normal, uv, face },
    (flat ? sides.slice(0, 1) : sides).map(({ id, name, right, up, out }) => {
      const long = (axis: Vector3) => round ? arc(reach(axis), reach(out)) : 2 * reach(axis);
      return { id, name, corners, neighbors: hinges[id].map(hinge => flat ? null : hinge), size: [long(right), long(up)] };
    }));
}

const recent = new Map<string, ReturnType<typeof build>>();
export const largest = 1e30;
export function surfaceOf(shape: string, size: readonly (number | null)[], divisions: number | null) {
  const known = size.filter(n => n !== null);
  if (divisions === null || known.length < size.length || Math.max(...known) > largest) return null;
  const settings = [shape, known.map(n => Math.max(0, n)), divisions] as const;
  return remember(recent, JSON.stringify(settings), made => about(made).vertices, () => build(...settings));
}

export const previewBox = () => surfaceOf("Box", [100, 100, 100], 1) as Mesh;
