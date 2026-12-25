import { createMesh, mesh, number, vector, vectors } from "@gemma/core";
import { columnOf, goOn } from "@gemma/graphics/pass.js";
import { boxAround, numbersOf, originOf } from "./moved.js";

const { max, min } = Math, { cross, dot, minus, plus, unit } = vectors;
const attributes = { position: vector(3), normal: vector(3), uv: vector(2), face: number() };

export const Surface = mesh(attributes);

export const createSurface = (columns, faces) => createMesh(attributes, columns, columns.face.length, { faces });

export const colorWidth = ({ mesh }) => [3, 4].includes(mesh.color?.length) ? mesh.color.length : 0;

export function once(make) {
  const known = new WeakMap();
  return item => {
    if (!known.has(item)) known.set(item, make(item));
    return known.get(item);
  };
}

function flatNormals(position) {
  const normal = new Float32Array(new SharedArrayBuffer(4 * position.length));
  for (let i = 0; i < position.length; i += 9) {
    const [a, b, c] = [i, i + 3, i + 6].map(k => position.subarray(k, k + 3)), out = unit(cross(minus(b, a), minus(c, a))) ?? [0, 0, 0];
    for (let k = i; k < i + 9; k += 3) normal.set(out, k);
  }
  return normal;
}

export const surfaceOf = once(mesh => {
  const width = colorWidth(mesh), read = (name, given) => given ? columnOf(mesh, name) : null;
  return {
    count: mesh.vertices, width, columns: {
      position: read("position", true), normal: read("normal", mesh.mesh.normal) ?? flatNormals(columnOf(mesh, "position")),
      uv: read("uv", mesh.mesh.uv?.length === 2), face: read("face", mesh.mesh.face === "number"), color: read("color", width),
    },
  };
});

export const isFaint = once(mesh => {
  const { width, columns: { color } } = surfaceOf(mesh);
  if (width === 4) for (let i = 3; i < color.length; i += 4) if (color[i] < 1) return true;
  return false;
});

export const boundsOf = position => [0, 1, 2].map(axis => {
  let low = Infinity, high = -Infinity;
  for (let i = axis; i < position.length; i += 3) {
    const n = position[i];
    if (n < low) low = n;
    if (n > high) high = n;
  }
  return [low, high];
});
export const around = boxes => boxes.reduce((all, box) => all && box ? all.map(([low, high], axis) => [min(low, box[axis][0]), max(high, box[axis][1])]) : all || box || null, null);
export const sixOf = box => [0, 1, 2].map(k => [box[k], box[k + 3]]);
const boxOnCard = mesh => {
  const position = mesh.box ? null : columnOf(mesh, "position");
  return position?.desk ? boxAround(position) : null;
};
export const meshBox = once(mesh => {
  const onCard = boxOnCard(mesh)?.read();
  return onCard ? sixOf(onCard) : mesh.box ?? boundsOf(columnOf(mesh, "position"));
});

const guesses = new WeakMap(), slack = 1 / 16;
const isMeasured = mesh => boxOnCard(mesh)?.isRead ?? true;
function lastBox(mesh) {
  try {
    return isMeasured(mesh) ? meshBox(mesh) : guesses.get(mesh);
  } catch {}
}
export function guessOf(mesh, last) {
  if (isMeasured(mesh) || !goOn(true)) return null;
  if (!guesses.has(mesh)) guesses.set(mesh, last !== mesh && last?.vertices === mesh.vertices && lastBox(last) || meshBox(originOf(mesh)));
  const box = guesses.get(mesh), more = slack * Math.max(...box.map(([low, high]) => high - low));
  return box.map(([low, high]) => [low - more, high + more]);
}

const numbers = new Int32Array(1), real = new Float32Array(numbers.buffer);
export function sealed(position) {
  const mark = at => {
    let mix = 0;
    for (let k = 0; k < 3; k++) {
      real[0] = position[at + k] + 0;
      mix = Math.imul(mix ^ numbers[0], 0x9e3779b1);
      mix ^= mix >>> 15;
    }
    return Math.imul(mix ^ mix >>> 13, 0x85ebca6b);
  };
  let one = 0, two = 0;
  const edge = (a, b) => {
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

const isSealed = once(mesh => mesh.closed ?? sealed(columnOf(mesh, "position")));
export const isClosed = mesh => isSealed(originOf(mesh));

export function gridColumns(faces) {
  const vertices = 6 * faces.reduce((sum, { columns, rows }) => sum + columns * rows, 0);
  const position = new Float32Array(3 * vertices), normal = new Float32Array(3 * vertices);
  const uv = new Float32Array(2 * vertices), face = new Float32Array(vertices);
  let at = 0;
  for (const { id, columns, rows, point } of faces) {
    const wide = columns + 1, grid = new Float32Array(6 * wide * (rows + 1));
    for (let row = 0; row <= rows; row++) for (let column = 0; column <= columns; column++) grid.set(point(column, row), 6 * (row * wide + column));
    for (let row = 0; row < rows; row++) {
      for (let column = 0; column < columns; column++) {
        for (let corner = 0; corner < 6; corner++, at++) {
          const right = Number(corner === 1 || corner === 2 || corner === 4), up = Number(corner === 2 || corner > 3), from = 6 * ((row + up) * wide + column + right);
          for (let k = 0; k < 3; k++) {
            position[3 * at + k] = grid[from + k];
            normal[3 * at + k] = grid[from + 3 + k];
          }
          uv[2 * at] = (column + right) / columns;
          uv[2 * at + 1] = (row + up) / rows;
          face[at] = id;
        }
      }
    }
  }
  return { position, normal, uv, face };
}

const runsOf = once(face => {
  const runs = new Map();
  for (let i = 0, from = 0; i < face.length; i += 3) {
    if (face[i + 3] === face[i]) continue;
    if (!runs.has(face[i])) runs.set(face[i], []);
    runs.get(face[i]).push([from, i + 3]);
    from = i + 3;
  }
  return runs;
});

export function surfacePoints(handle) {
  const [position, normal, uv, face] = Object.keys(attributes).map(name => numbersOf(handle, name)), runs = runsOf(face);
  function locate(id, u, v) {
    for (const [from, end] of runs.get(id) ?? []) {
      for (let i = from; i < end; i += 3) {
        const u0 = uv[2 * i], v0 = uv[2 * i + 1];
        const du1 = uv[2 * i + 2] - u0, dv1 = uv[2 * i + 3] - v0, du2 = uv[2 * i + 4] - u0, dv2 = uv[2 * i + 5] - v0;
        const area = du1 * dv2 - du2 * dv1;
        const b = ((u - u0) * dv2 - du2 * (v - v0)) / area, c = (du1 * (v - v0) - (u - u0) * dv1) / area;
        if (b >= -1e-6 && c >= -1e-6 && b + c <= 1 + 1e-6) return { i, weights: [1 - b - c, b, c], du1, dv1, du2, dv2, area };
      }
    }
  }
  return (id, u, v) => {
    const found = locate(id, u, v);
    if (!found) return null;
    const { i, weights, du1, dv1, du2, dv2, area } = found;
    const mix = data => [0, 1, 2].map(k =>
      weights.reduce((sum, weight, corner) => sum + weight * data[3 * (i + corner) + k], 0));
    const step = (one, two) => [0, 1, 2].map(k => {
      const p = position[3 * i + k];
      return ((position[3 * i + 3 + k] - p) * one + (position[3 * i + 6 + k] - p) * two) / area;
    });
    const n = unit(mix(normal)), along = step(dv2, -dv1), up = step(-du2, du1);
    const flat = way => unit(plus(way, n, -dot(way, n)));
    const tangent = flat(along) ?? (flat(up) && cross(flat(up), n));
    return { position: mix(position), normal: n, tangent, bitangent: tangent && cross(n, tangent) };
  };
}

export const stepsOf = (n, most = 32) => n === null ? null : Math.max(1, Math.min(most, Math.round(n)));
