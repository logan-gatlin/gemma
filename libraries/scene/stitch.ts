import type { ValueOf, Vector3 } from "@gemma/core";
import { atMost, vectors } from "@gemma/core/internal.ts";
import { computeColumns, floats, isColumn, lateMesh, suits, type Column } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { group, run, steps } from "./on-card.ts";
import { isTable, placesOf, reach, type Places } from "./places.ts";
import { gridColumns, Surface } from "./surface.ts";

const { cross, unit, minus } = vectors;
const span = 128;
const inspect = steps(["size", "stride", "width", "wrap"], ["points"], ["status"], `  let size = u32(settings.size);
  let stride = u32(settings.stride);
  let width = u32(settings.width);
  let start = i * ${span}u;
  var mark = 0.0;
  for (var j = start; j < min(start + ${span}u, size); j++) {
    let p = points[j];
    if ((bitcast<u32>(p) & 0x7fffffffu) > 0x7f800000u) { mark = 3.0; break; }
    if (abs(p) >= ${reach.position}) { mark = 2.0; }
    if (j < stride && p != points[j + size - stride]) { mark = max(mark, 1.0); }
    if (settings.wrap == 0 && j % stride < width && p != points[j + stride - width]) { mark = max(mark, 1.0); }
  }
  status[i] = mark;`);

function check(points: Float64Array | Column, size: number, stride: number, width: number, wrap: boolean) {
  if (isColumn(points)) {
    const blocks = Math.ceil(size / span);
    const { status } = computeColumns({
      code: inspect, groups: Math.ceil(blocks / group), numbers: Float32Array.of(blocks, size, stride, width, Number(wrap)),
      tables: [points], brief: { status: blocks },
    });
    return status.read().reduce((highest, value) => Math.max(highest, value), 0);
  }
  let mark = 0;
  for (let i = 0; i < size; i++) {
    if (Number.isNaN(points[i])) return 3;
    if (Math.abs(points[i]) >= reach.position) mark = 2;
  }
  if (mark) return mark;
  const equal = (a: number, b: number) => Math.fround(points[a]) === Math.fround(points[b]);
  for (let i = 0; i < stride; i++) if (!equal(i, i + size - stride)) return 1;
  if (!wrap) for (let i = 0; i < size; i += stride) for (let k = 0; k < width; k++) if (!equal(i + k, i + k + stride - width)) return 1;
  return 0;
}

const stitch = steps(["columns", "across", "along", "width"], ["points"], ["position", "normal", "uv", "face"], `  let columns = u32(settings.columns);
  let across = u32(settings.across);
  let along = u32(settings.along);
  let x = i % columns;
  let y = i / columns;
  let wrap = columns == across;
  let left = select(x - 1u, select(0u, columns - 1u, wrap), x == 0u);
  let right = select(x + 1u, select(x, 0u, wrap), x + 1u == columns);
  let p = point(x, y);
  let a = point(right, y) - point(left, y);
  let b = point(x, min(y + 1u, along)) - point(x, max(y, 1u) - 1u);
  let way = scaled(cross(scaled(a), scaled(b)));
  let n = select(vec3f(0, 0, 1), normalize(way), dot(way, way) > 0.0);
  let v = f32(y) / settings.along;
  if (x < across) {
    let tex = vec2f(f32(x) / settings.across, v);
    let q = 6u * (y * across + x);
    if (y < along) { put(q, p, n, tex); put(q + 3u, p, n, tex); }
    if (y > 0u) { put(q - 6u * across + 5u, p, n, tex); }
  }
  if (x > 0u || wrap) {
    let tex = vec2f(f32(left + 1u) / settings.across, v);
    let q = 6u * (y * across + left);
    if (y < along) { put(q + 1u, p, n, tex); }
    if (y > 0u) {
      put(q - 6u * across + 2u, p, n, tex);
      put(q - 6u * across + 4u, p, n, tex);
    }
  }`, `fn scaled(v: vec3f) -> vec3f {
  let a = abs(v);
  let scale = max(a.x, max(a.y, a.z));
  return v / select(1.0, scale, scale > 0.0);
}
fn point(x: u32, y: u32) -> vec3f {
  let at = u32(settings.width) * (y * u32(settings.columns) + x);
  var p = vec3f(points[at], 0, 0);
  if (settings.width >= 2.0) { p.y = points[at + 1u]; }
  if (settings.width == 3.0) { p.z = points[at + 2u]; }
  return p;
}
fn put(at: u32, p: vec3f, n: vec3f, tex: vec2f) {
  for (var k = 0u; k < 3u; k++) {
    position[3u * at + k] = p[k];
    normal[3u * at + k] = n[k];
  }
  uv[2u * at] = tex.x;
  uv[2u * at + 1u] = tex.y;
  face[at] = 0.0;
}`);

export function stitched(places: Places, columns: number, closed: boolean) {
  if (closed && columns < 3) throw "A closed row needs at least three points.";
  const rows = Math.floor(places.length / columns), across = closed ? columns : columns - 1, along = rows - 1;
  if (rows < 2) return null;
  const count = rows * columns, vertices = 6 * across * along;
  atMost(count, 1_000_000, "points");
  const points = columnOf(isTable(places) ? places : placesOf(places), "position"), width = points.length / places.length;
  const status = check(points, width * count, width * columns, width, closed);
  if (status === 3) throw "A point is missing from a row.";
  if (status === 2) throw "The numbers are too large";
  return lateMesh(Surface.mesh!, () => {
    const sizes = { position: 3 * vertices, normal: 3 * vertices, uv: 2 * vertices, face: vertices };
    if (suits(count, [points], ...Object.values(sizes))) return run(stitch, count, [columns, across, along, width], [floats(points)], sizes);
    const data = isColumn(points) ? points.read() : points;
    function at(x: number, y: number): Vector3 {
      const i = width * (columns * Math.max(0, Math.min(y, along)) + (closed ? (x + columns) % columns : Math.max(0, Math.min(x, across))));
      return [data[i], width >= 2 ? data[i + 1] : 0, width === 3 ? data[i + 2] : 0];
    }
    return gridColumns([{ id: 0, columns: across, rows: along, point(x, y) {
      const a = minus(at(x + 1, y), at(x - 1, y)), b = minus(at(x, y + 1), at(x, y - 1));
      return [...at(x, y), ...unit(cross(a, b)) ?? [0, 0, 1]];
    } }]);
  }, vertices, { closed: status === 0 }) as ValueOf<typeof Surface>;
}

export function example(count: number, closed: boolean) {
  const columns = Math.min(count, 32);
  if (closed && columns < 3) return null;
  const points = Array.from({ length: 33 * columns }, (_, i): Vector3 => {
    const t = Math.floor(i / columns) / 32, a = 2 * Math.PI * t;
    const u = i % columns / (closed ? columns : columns - 1), b = closed ? 2 * Math.PI * u : Math.PI * (0.1 + 0.8 * u);
    return [90 * Math.cos(b) + 38 * Math.sin(a), 240 * (t - 0.5), 90 * Math.sin(b) + 45 * Math.cos(a)];
  });
  return stitched(points, columns, closed);
}
