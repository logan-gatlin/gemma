import { createMesh, mesh, number, readBuffer, vector, vectors } from "@gemma/core";
import { columnOf } from "@gemma/graphics/pass.js";

const attributes = { position: vector(3), normal: vector(3), uv: vector(2), face: number() };

export const Surface = mesh(attributes);

export const createSurface = (columns, faces) => createMesh(attributes, columns, columns.face.length, faces);

export const colorWidth = ({ mesh }) => [3, 4].includes(mesh.color?.length) ? mesh.color.length : 0;

export function once(make) {
  const known = new WeakMap();
  return item => {
    if (!known.has(item)) known.set(item, make(item));
    return known.get(item);
  };
}

export const surfaceOf = once(mesh => {
  const width = colorWidth(mesh), read = (name, given) => given ? columnOf(mesh, name) : null;
  return {
    count: mesh.vertices, width, columns: {
      position: read("position", true), normal: read("normal", true),
      uv: read("uv", mesh.mesh.uv?.length === 2), face: read("face", mesh.mesh.face === "number"), color: read("color", width),
    },
  };
});

export const isFaint = once(mesh => {
  const { width, columns: { color } } = surfaceOf(mesh);
  if (width === 4) for (let i = 3; i < color.length; i += 4) if (color[i] < 1) return true;
  return false;
});

export const meshBox = once(mesh => {
  const position = columnOf(mesh, "position"), box = [0, 1, 2].map(() => [Infinity, -Infinity]);
  for (let i = 0; i < position.length; i++) {
    const range = box[i % 3], n = position[i];
    if (n < range[0]) range[0] = n;
    if (n > range[1]) range[1] = n;
  }
  return box;
});

const numbers = new Int32Array(1), real = new Float32Array(numbers.buffer);
function sealed(position) {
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

export const isClosed = once(mesh => sealed(columnOf(mesh, "position")));

export function gridColumns(faces) {
  const vertices = 6 * faces.reduce((sum, { columns, rows }) => sum + columns * rows, 0);
  const position = new Float32Array(3 * vertices), normal = new Float32Array(3 * vertices);
  const uv = new Float32Array(2 * vertices), face = new Float32Array(vertices);
  let at = 0;
  for (const { id, columns, rows, point } of faces) {
    const grid = Array.from({ length: rows + 1 }, (_, row) =>
      Array.from({ length: columns + 1 }, (_, column) => point(column, row)));
    for (let row = 0; row < rows; row++) {
      for (let column = 0; column < columns; column++) {
        for (const [right, up] of [[0, 0], [1, 0], [1, 1], [0, 0], [1, 1], [0, 1]]) {
          const p = grid[row + up][column + right];
          position.set(p.slice(0, 3), 3 * at);
          normal.set(p.slice(3), 3 * at);
          uv.set([(column + right) / columns, (row + up) / rows], 2 * at);
          face[at++] = id;
        }
      }
    }
  }
  return { position, normal, uv, face };
}

const { plus, dot, cross, unit } = vectors;

export function surfacePoints(handle) {
  const [position, normal, uv, face] = Object.keys(attributes).map(key => readBuffer(handle, key));
  const runs = new Map();
  for (let i = 0, from = 0; i < face.length; i += 3) {
    if (face[i + 3] === face[i]) continue;
    if (!runs.has(face[i])) runs.set(face[i], []);
    runs.get(face[i]).push([from, i + 3]);
    from = i + 3;
  }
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

export const stepsOf = n => n === null ? null : Math.max(1, Math.min(32, Math.round(n)));
