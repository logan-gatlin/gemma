import { array, createMesh, literal, mesh, number, readBuffer, string, struct, union, vector } from "@gemma/core";

const attributes = { position: vector(3), normal: vector(3), uv: vector(2), face: number() };

export const Surface = mesh(attributes);

export const Face = struct({
  id: number(),
  name: string(),
  size: vector(2),
  corners: array(struct({ uv: vector(2), position: vector(3) })),
  neighbors: array(union(struct({ face: number(), edge: number() }), literal(null))),
}, "face");

export const createSurface = columns => createMesh(attributes, columns);

export const colorWidth = ({ mesh }) => [3, 4].includes(mesh.color?.length) ? mesh.color.length : 0;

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

const scaled = (v, n) => v.map(x => x * n);
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = v => {
  const length = Math.hypot(...v);
  return length > 0 ? scaled(v, 1 / length) : null;
};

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
    const flat = d => unit(d.map((x, k) => x - dot(d, n) * n[k]));
    const tangent = flat(along) ?? (flat(up) && cross(flat(up), n));
    return { position: mix(position), normal: n, tangent, bitangent: tangent && cross(n, tangent) };
  };
}

export const stepsOf = n => n === null ? null : Math.max(1, Math.min(32, Math.round(n)));
