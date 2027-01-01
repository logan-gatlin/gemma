import type { Mesh, Points, Table } from "@gemma/core";
import { atMost, memo, rangeOf } from "@gemma/core/internal.ts";
import { about, computeColumns, isColumn, lateMesh, type Column, type Data } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { lookup, sorted, sortings } from "./near.ts";
import { each, group, settings, threeOf } from "./on-card.ts";

const { ceil } = Math, origins = new WeakMap<Mesh, Mesh>(), shared = new WeakMap<Mesh, Column>(), grains = new WeakMap<Mesh, Float32Array>(), span = 256;
const most = 3_600_000;

export function numbersOf(table: Mesh, name: string): Float32Array;
export function numbersOf(table: Points, name: string): Float32Array | Float64Array;
export function numbersOf(table: Mesh | Points, name: string) {
  const column = columnOf(table, name);
  return isColumn(column) ? column.read() : column;
}
export function allOf(mesh: Mesh, names: readonly string[]) {
  const columns = names.map(name => columnOf(mesh, name));
  for (const column of columns) if (isColumn(column)) column.order();
  return columns.map(column => isColumn(column) ? column.read() : column);
}
export const isMesh = (value: object | null | undefined): value is Mesh => !!value && "mesh" in (about(value) ?? {});
export const originOf = (mesh: Mesh) => origins.get(mesh) ?? mesh;

export function moved<M extends Mesh>(mesh: M, move: () => Table<Float32Array | Column>, options?: Parameters<typeof lateMesh>[3]) {
  const { mesh: kinds, vertices, faces } = about(mesh);
  atMost(vertices / 3, most, "triangles");
  const result = lateMesh(kinds, () => {
    const columns = move();
    return Object.fromEntries(Object.keys(kinds).map(name => [name, columns[name] ?? columnOf(mesh, name)]));
  }, vertices, { faces, ...options });
  origins.set(result, originOf(mesh));
  return result as M;
}

const last = (wide: number) => wide === 6 ? 3 : 0, boxing = (wide: number) => `@group(0) @binding(0) var<uniform> settings: vec4f;
@group(0) @binding(1) var<storage, read> points: array<f32>;
@group(0) @binding(2) var<storage, read_write> boxes: array<f32>;
fn point(i: u32) -> vec3f { return ${wide === 1 ? "vec3f(points[i])" : "vec3f(points[i], points[i + 1u], points[i + 2u])"}; }
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let count = u32(settings.x);
  let first = id.x * ${span}u;
  if (first >= count) { return; }
  var low = point(${wide}u * first);
  var high = point(${wide}u * first + ${last(wide)}u);
  for (var i = first + 1u; i < min(count, first + ${span}u); i++) {
    low = min(low, point(${wide}u * i));
    high = max(high, point(${wide}u * i + ${last(wide)}u));
  }
  for (var k = 0u; k < 3u; k++) {
    boxes[6u * id.x + k] = low[k];
    boxes[6u * id.x + 3u + k] = high[k];
  }
}`;
export const boxings = [boxing(1), boxing(3), boxing(6)];
const [fromSizes, fromPoints, fromBoxes] = boxings;

function boxed(column: Column, wide: number, code: string) {
  let points = column, count = column.length / wide;
  do {
    const rows = ceil(count / span);
    ({ boxes: points } = computeColumns({ code: points === column ? code : fromBoxes, groups: ceil(rows / 64),
      numbers: Float32Array.of(count, 0, 0, 0), tables: [points], brief: { boxes: 6 * rows } }));
    count = rows;
  } while (count > 1);
  return points;
}
export const boxAround = memo((position: Column) => boxed(position, 3, fromPoints)), rangeIn = memo((sizes: Column) => boxed(sizes, 1, fromSizes)), boxOver = (boxes: Column) => boxed(boxes, 6, fromBoxes);
export const spread = (shares: number | Float64Array | Column) => rangeOf(typeof shares === "number" ? [shares] : isColumn(shares) ? shares.range ?? rangeIn(shares).read() : shares);

const sharing = `${settings(["count", "cells"])}
@group(0) @binding(1) var<storage, read> position: array<f32>;
@group(0) @binding(2) var<storage, read> normal: array<f32>;
@group(0) @binding(3) var<storage, read> before: array<f32>;
${lookup(4)}
@group(0) @binding(6) var<storage, read_write> out: array<f32>;
${each(`  let p = ${threeOf("position", "3u * i")};
  let was = ${threeOf("before", "3u * i")};
  let span = gemmaSpans[gemmaKey(gemmaCell(was, 0), u32(settings.cells))];
  var sum = vec3f(0);
  for (var s = span.x; s < span.y; s++) {
    let row = gemmaRows[s];
    let j = bitcast<u32>(row.w);
    if (any(row.xyz != was) || any(${threeOf("position", "3u * j")} != p)) { continue; }
    let first = j - j % 3u;
    let a = ${threeOf("position", "3u * (first + (j + 1u) % 3u)")} - p;
    let b = ${threeOf("position", "3u * (first + (j + 2u) % 3u)")} - p;
    let long = length(a) * length(b);
    if (long > 0) { sum += acos(clamp(dot(a, b) / long, -1, 1)) * ${threeOf("normal", "3u * j")}; }
  }
  let way = select(${threeOf("normal", "3u * i")}, sum / max(length(sum), 1e-30), length(sum) > 2e-4);
  for (var k = 0u; k < 3u; k++) { out[3u * i + k] = way[k]; }`)}`;

export const sharings = [sharing, ...sortings];
const meeting = memo((position: Data) => sorted(position, 0));
export function smoothNormals(mesh: Mesh, position: Data, normal: Data) {
  const before = columnOf(originOf(mesh), "position"), { count, cells, rows, spans } = meeting(before);
  const { out } = computeColumns({ code: sharing, groups: ceil(count / group), numbers: Float32Array.of(count, cells, 0, 0),
    tables: [position, normal, before, rows, spans], columns: { out: 3 * count } });
  return out;
}

export function outOf(mesh: Mesh) {
  const known = shared.get(mesh);
  if (known) return known;
  const out = smoothNormals(mesh, columnOf(mesh, "position"), columnOf(mesh, "normal"));
  shared.set(mesh, out);
  return out;
}

export function grainOf(mesh: Mesh) {
  const known = grains.get(mesh);
  if (known) return known;
  const { mesh: kinds, vertices } = about(mesh), grain = new Float32Array(new SharedArrayBuffer(12 * vertices));
  const uv = kinds.uv?.length === 2 && numbersOf(mesh, "uv"), face = kinds.face?.type === "number" && numbersOf(mesh, "face");
  for (let i = 0; i < vertices; i++) {
    if (uv) {
      grain[3 * i] = uv[2 * i];
      grain[3 * i + 1] = uv[2 * i + 1];
    }
    if (face) grain[3 * i + 2] = face[i];
  }
  grains.set(mesh, grain);
  return grain;
}
