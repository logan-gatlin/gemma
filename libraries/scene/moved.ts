import { atMost, memo, type Mesh, type Points, type Table } from "@gemma/core";
import { columnOf, computeColumns, isColumn, lateMesh, type Column } from "@gemma/graphics/pass.ts";

const { ceil, log2, max } = Math, origins = new WeakMap<Mesh, Mesh>(), shared = new WeakMap<Mesh, Column>(), grains = new WeakMap<Mesh, Float32Array>(), span = 256;
const most = 3_600_000;

export function numbersOf(table: Mesh, name: string): Float32Array;
export function numbersOf(table: Points, name: string): Float32Array | Float64Array;
export function numbersOf(table: Mesh | Points, name: string) {
  const column = "mesh" in table ? columnOf(table, name) : columnOf(table, name);
  return isColumn(column) ? column.read() : column;
}
export const originOf = (mesh: Mesh) => origins.get(mesh) ?? mesh;

export function moved(mesh: Mesh, move: () => Table<Float32Array | Column>, options?: Parameters<typeof lateMesh>[3]) {
  atMost(mesh.vertices / 3, most, "triangles");
  const result = lateMesh(mesh.mesh, () => {
    const columns = move();
    return Object.fromEntries(Object.keys(mesh.mesh).map(name => [name, columns[name] ?? columnOf(mesh, name)]));
  }, mesh.vertices, { faces: mesh.faces, ...options });
  origins.set(result, originOf(mesh));
  return result;
}

const boxing = (wide: number) => `@group(0) @binding(0) var<uniform> settings: vec4f;
@group(0) @binding(1) var<storage, read> points: array<f32>;
@group(0) @binding(2) var<storage, read_write> boxes: array<f32>;
fn point(i: u32) -> vec3f { return vec3f(points[i], points[i + 1u], points[i + 2u]); }
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let count = u32(settings.x);
  let first = id.x * ${span}u;
  if (first >= count) { return; }
  var low = point(${wide}u * first);
  var high = point(${wide}u * first + ${wide - 3}u);
  for (var i = first + 1u; i < min(count, first + ${span}u); i++) {
    low = min(low, point(${wide}u * i));
    high = max(high, point(${wide}u * i + ${wide - 3}u));
  }
  for (var k = 0u; k < 3u; k++) {
    boxes[6u * id.x + k] = low[k];
    boxes[6u * id.x + 3u + k] = high[k];
  }
}`;
const [fromPoints, fromBoxes] = [boxing(3), boxing(6)];

export const boxAround = memo((position: Column) => {
  let points: Column = position, count = position.length / 3;
  do {
    const rows = ceil(count / span);
    ({ boxes: points } = computeColumns({ code: points === position ? fromPoints : fromBoxes, groups: ceil(rows / 64),
      numbers: Float32Array.of(count, 0, 0, 0), tables: [points], brief: { boxes: 6 * rows } }));
    count = rows;
  } while (count > 1);
  return points;
});

const meeting = `@group(0) @binding(0) var<uniform> settings: vec4f;
@group(0) @binding(1) var<storage, read> position: array<f32>;
fn point(i: u32) -> vec3f { return vec3f(position[3u * i], position[3u * i + 1u], position[3u * i + 2u]); }
fn slotOf(p: vec3f) -> u32 {
  let n = bitcast<vec3u>(select(p, vec3f(0), p == vec3f(0)));
  var mixed = 0u;
  for (var k = 0u; k < 3u; k++) {
    mixed = (mixed ^ n[k]) * 0x9e3779b1u;
    mixed ^= mixed >> 15u;
  }
  return mixed & (arrayLength(&slots) - 1u);
}`;
const gathering = `${meeting}
@group(0) @binding(2) var<storage, read> normal: array<f32>;
@group(0) @binding(3) var<storage, read_write> slots: array<atomic<u32>>;
@group(0) @binding(4) var<storage, read_write> sums: array<atomic<i32>>;
@compute @workgroup_size(${span})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings.x)) { return; }
  let p = point(i);
  let a = point(i - i % 3u + (i + 1u) % 3u) - p;
  let b = point(i - i % 3u + (i + 2u) % 3u) - p;
  let long = length(a) * length(b);
  let angle = acos(clamp(dot(a, b) / max(long, 1e-30), -1, 1));
  var slot = slotOf(p);
  var first = i;
  loop {
    let found = atomicCompareExchangeWeak(&slots[slot], 0u, i + 1u);
    if (found.exchanged) { break; }
    if (found.old_value == 0u) { continue; }
    if (all(point(found.old_value - 1u) == p)) {
      first = found.old_value - 1u;
      break;
    }
    slot = (slot + 1u) & (arrayLength(&slots) - 1u);
  }
  if (long <= 0) { return; }
  for (var k = 0u; k < 3u; k++) { atomicAdd(&sums[3u * first + k], i32(round(262144 * angle * normal[3u * i + k]))); }
}`;
const sharing = `${meeting}
@group(0) @binding(2) var<storage, read> normal: array<f32>;
@group(0) @binding(3) var<storage, read> slots: array<u32>;
@group(0) @binding(4) var<storage, read> sums: array<i32>;
@group(0) @binding(5) var<storage, read_write> out: array<f32>;
@compute @workgroup_size(${span})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings.x)) { return; }
  let p = point(i);
  var slot = slotOf(p);
  while (slots[slot] != 0u && any(point(slots[slot] - 1u) != p)) { slot = (slot + 1u) & (arrayLength(&slots) - 1u); }
  let first = max(slots[slot], 1u) - 1u;
  let sum = vec3f(vec3i(sums[3u * first], sums[3u * first + 1u], sums[3u * first + 2u]));
  let way = select(vec3f(normal[3u * i], normal[3u * i + 1u], normal[3u * i + 2u]), sum / max(length(sum), 1), length(sum) > 64);
  for (var k = 0u; k < 3u; k++) { out[3u * i + k] = way[k]; }
}`;

export function outOf(mesh: Mesh) {
  const known = shared.get(mesh);
  if (known) return known;
  const count = mesh.vertices, tables = [columnOf(mesh, "position"), columnOf(mesh, "normal")];
  const given = { groups: ceil(count / span), numbers: Float32Array.of(count, 0, 0, 0) };
  const { slots, sums } = computeColumns({ ...given, code: gathering, tables, brief: { slots: 2 ** ceil(log2(2 * max(count, 128))), sums: 3 * count } });
  const { out } = computeColumns({ ...given, code: sharing, tables: [...tables, slots, sums], columns: { out: 3 * count } });
  shared.set(mesh, out);
  return out;
}

export function grainOf(mesh: Mesh) {
  const known = grains.get(mesh);
  if (known) return known;
  const grain = new Float32Array(new SharedArrayBuffer(12 * mesh.vertices));
  const uv = mesh.mesh.uv?.length === 2 && numbersOf(mesh, "uv"), face = mesh.mesh.face === "number" && numbersOf(mesh, "face");
  for (let i = 0; i < mesh.vertices; i++) {
    if (uv) {
      grain[3 * i] = uv[2 * i];
      grain[3 * i + 1] = uv[2 * i + 1];
    }
    if (face) grain[3 * i + 2] = face[i];
  }
  grains.set(mesh, grain);
  return grain;
}
