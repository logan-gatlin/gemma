import type { Bounds, Mesh, Numbers, Vector2, Vector3 } from "@gemma/core";
import { memo, mesh, number, vector, vectors } from "@gemma/core/internal.ts";
import { about, fromRecord, goOn, isColumn, type Built } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { allOf, boxAround, numbersOf, originOf } from "./moved.ts";
import { three } from "@gemma/graphics/matrices.ts";

interface Columns { readonly position: Float32Array; readonly normal: Float32Array; readonly uv: Float32Array; readonly face: Float32Array }
interface Grid { readonly id: number; readonly columns: number; readonly rows: number; point(column: number, row: number): Numbers }
const { max, min } = Math, { cross, dot, minus, plus, unit } = vectors;

export const Surface = mesh({ position: vector(3), normal: vector(3), uv: vector(2), face: number() });

type Triangle = { i: number; weights: Numbers; du1: number; dv1: number; du2: number; dv2: number; area: number };
interface Globe { readonly step: number; locate(u: number, v: number): Triangle }
const globes = new WeakMap<Mesh, Globe>();
export const globeOf = (mesh: Mesh) => globes.get(originOf(mesh));

export function createSurface(columns: Columns, faces: Built["faces"], globe?: Globe) {
  const mesh = fromRecord(Surface, { ...columns, faces });
  if (globe) globes.set(mesh, globe);
  return mesh;
}

export function colorWidth(mesh: Mesh) {
  const width = about(mesh).mesh.color?.length;
  return width === 4 ? width : 0;
}

function flatNormals(position: Float32Array) {
  const normal = new Float32Array(new SharedArrayBuffer(4 * position.length));
  for (let i = 0; i < position.length; i += 9) {
    const [a, b, c] = three(corner => three(k => position[i + 3 * corner + k])), out = unit(cross(minus(b, a), minus(c, a))) ?? [0, 0, 0];
    for (let k = i; k < i + 9; k += 3) normal.set(out, k);
  }
  return normal;
}

export type Surfaced = ReturnType<typeof surfaceOf>;
export const surfaceOf = memo((mesh: Mesh) => {
  const { mesh: kinds, vertices: count } = about(mesh), width = colorWidth(mesh), read = (name: string, given: unknown) => given ? columnOf(mesh, name) : null;
  return {
    count, width, columns: {
      position: columnOf(mesh, "position"), normal: read("normal", kinds.normal) ?? flatNormals(numbersOf(mesh, "position")),
      uv: read("uv", kinds.uv?.length === 2), face: read("face", kinds.face?.type === "number"), color: read("color", width),
    },
  };
});

export const isFaint = memo((mesh: Mesh) => {
  if (colorWidth(mesh) < 4) return false;
  const color = numbersOf(mesh, "color");
  for (let i = 3; i < color.length; i += 4) if (color[i] < 1) return true;
  return false;
});

export const boundsOf = (position: ArrayLike<number>): Bounds => three(axis => {
  let low = Infinity, high = -Infinity;
  for (let i = axis; i < position.length; i += 3) {
    const n = position[i];
    if (n < low) low = n;
    if (n > high) high = n;
  }
  return [low, high];
});
export const around = <B extends readonly Vector2[]>(boxes: readonly (B | null | undefined)[]) =>
  boxes.reduce<B | null>((all, box) => all && box ? all.map(([low, high], axis): Vector2 => [min(low, box[axis][0]), max(high, box[axis][1])]) as readonly Vector2[] as B : all || box || null, null);
export const sixOf = (box: ArrayLike<number>): Bounds => three(k => [box[k], box[k + 3]]);
const boxOnCard = (mesh: Mesh) => {
  const position = mesh.box ? null : columnOf(mesh, "position");
  return isColumn(position) ? boxAround(position) : null;
};
export const meshBox = memo((mesh: Mesh) => {
  const onCard = boxOnCard(mesh)?.read();
  return onCard ? sixOf(onCard) : mesh.box ?? boundsOf(numbersOf(mesh, "position"));
});

const guesses = new WeakMap<Mesh, Bounds>(), slack = 1 / 16;
const isMeasured = (mesh: Mesh) => boxOnCard(mesh)?.isRead ?? true;
function lastBox(mesh: Mesh) {
  try {
    return isMeasured(mesh) ? meshBox(mesh) : guesses.get(mesh);
  } catch {}
}
export function guessOf(mesh: Mesh, last: Mesh | null | undefined): Bounds | null {
  if (isMeasured(mesh) || !goOn(true)) return null;
  const box = guesses.get(mesh) ?? (last && last !== mesh && about(last).vertices === about(mesh).vertices && lastBox(last) || meshBox(originOf(mesh)));
  guesses.set(mesh, box);
  const more = slack * Math.max(...box.map(([low, high]) => high - low));
  return three(axis => [box[axis][0] - more, box[axis][1] + more]);
}

const numbers = new Int32Array(1), real = new Float32Array(numbers.buffer);
export function sealed(position: ArrayLike<number>) {
  const mark = (at: number) => {
    let mix = 0;
    for (let k = 0; k < 3; k++) {
      real[0] = position[at + k] + 0;
      mix = Math.imul(mix ^ numbers[0], 0x9e3779b1);
      mix ^= mix >>> 15;
    }
    return Math.imul(mix ^ mix >>> 13, 0x85ebca6b);
  };
  let one = 0, two = 0;
  const edge = (a: number, b: number) => {
    const c = Math.imul(a ^ a >>> 16, 0xc2b2ae35), d = Math.imul(b ^ b >>> 16, 0xc2b2ae35);
    one = one + Math.imul(a, d) - Math.imul(b, c) | 0;
    two = two + Math.imul(a ^ a >>> 11, b) - Math.imul(b ^ b >>> 11, a) | 0;
  };
  for (let i = 0; i < position.length; i += 9) {
    const a = mark(i), b = mark(i + 3), c = mark(i + 6);
    edge(a, b);
    edge(b, c);
    edge(c, a);
  }
  return one === 0 && two === 0;
}

const isSealed = memo((mesh: Mesh) => mesh.closed ?? sealed(numbersOf(mesh, "position")));
export const isClosed = (mesh: Mesh) => isSealed(originOf(mesh));

export function gridColumns(faces: readonly Grid[], project?: (point: Numbers) => Vector2) {
  const vertices = 6 * faces.reduce((sum, { columns, rows }) => sum + columns * rows, 0);
  const position = new Float32Array(3 * vertices), normal = new Float32Array(3 * vertices);
  const uv = new Float32Array(2 * vertices), face = new Float32Array(vertices);
  let at = 0;
  for (const { id, columns, rows, point } of faces) {
    const wide = columns + 1, grid = new Float32Array(8 * wide * (rows + 1));
    for (let row = 0; row <= rows; row++) for (let column = 0; column <= columns; column++) {
      const p = point(column, row), start = 8 * (row * wide + column);
      grid.set(p, start);
      grid.set(project ? project(p) : [column / columns, row / rows], start + 6);
    }
    for (let row = 0; row < rows; row++) {
      for (let column = 0; column < columns; column++) {
        for (let corner = 0; corner < 6; corner++, at++) {
          const right = Number(corner === 1 || corner === 2 || corner === 4), up = Number(corner === 2 || corner > 3), from = 8 * ((row + up) * wide + column + right);
          for (let k = 0; k < 3; k++) {
            position[3 * at + k] = grid[from + k];
            normal[3 * at + k] = grid[from + 3 + k];
          }
          uv[2 * at] = grid[from + 6];
          uv[2 * at + 1] = grid[from + 7];
          face[at] = id;
        }
      }
    }
  }
  return { position, normal, uv, face };
}

const runsOf = memo((face: Float32Array) => {
  const runs = new Map<number, [from: number, end: number][]>();
  for (let i = 0, from = 0; i < face.length; i += 3) {
    if (face[i + 3] === face[i]) continue;
    runs.set(face[i], [...runs.get(face[i]) ?? [], [from, i + 3]]);
    from = i + 3;
  }
  return runs;
});

export function surfacePoints(handle: Mesh) {
  const globe = globeOf(handle), [position, normal, uv, face] = allOf(handle, ["position", "normal", "uv", "face"]);
  function locate(id: number, u: number, v: number) {
    if (globe) return id === 0 && u >= 0 && u <= 1 && v >= 0 && v <= 1 ? globe.locate(u, v) : null;
    for (const [from, end] of runsOf(face).get(id) ?? []) {
      for (let i = from; i < end; i += 3) {
        const u0 = uv[2 * i], v0 = uv[2 * i + 1];
        const du1 = uv[2 * i + 2] - u0, dv1 = uv[2 * i + 3] - v0, du2 = uv[2 * i + 4] - u0, dv2 = uv[2 * i + 5] - v0;
        const area = du1 * dv2 - du2 * dv1;
        const b = ((u - u0) * dv2 - du2 * (v - v0)) / area, c = (du1 * (v - v0) - (u - u0) * dv1) / area;
        if (b >= -1e-6 && c >= -1e-6 && b + c <= 1 + 1e-6) return { i, weights: [1 - b - c, b, c], du1, dv1, du2, dv2, area };
      }
    }
  }
  return (id: number, u: number, v: number) => {
    const found = locate(id, u, v);
    if (!found) return null;
    const { i, weights, du1, dv1, du2, dv2, area } = found;
    const mix = (data: Float32Array) => three(k =>
      weights.reduce((sum, weight, corner) => sum + weight * data[3 * (i + corner) + k], 0));
    const step = (one: number, two: number) => three(k => {
      const p = position[3 * i + k];
      return ((position[3 * i + 3 + k] - p) * one + (position[3 * i + 6 + k] - p) * two) / area;
    });
    const n = unit(mix(normal));
    if (!n) return null;
    const flat = (way: Vector3) => unit(plus(way, n, -dot(way, n)));
    const up = flat(step(-du2, du1)), tangent = flat(step(dv2, -dv1)) ?? (up && cross(up, n));
    return { position: mix(position), normal: n, tangent, bitangent: tangent && cross(n, tangent) };
  };
}

export function stepsOf(n: number): number;
export function stepsOf(n: number | null): number | null;
export function stepsOf(n: number | null) {
  return n === null ? null : Math.max(1, Math.min(32, Math.floor(n)));
}
