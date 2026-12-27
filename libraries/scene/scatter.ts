import type { Mesh, Transform } from "@gemma/core";
import { memo, spaces } from "@gemma/core/internal.ts";
import { bounds, dash, layersOf, outline } from "@gemma/graphics";
import { foresee } from "@gemma/graphics/foresee.ts";
import { about, computeColumns, isColumn, type Column } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { luck } from "./chance.ts";
import { isMesh, numbersOf, originOf } from "./moved.ts";
import { facing, needTriangles } from "./recipe.ts";
import { sections } from "./solids.ts";
import { fitting } from "./trace.ts";
import type { Drawing, Layer } from "@gemma/graphics/drawing.ts";
import type { Path } from "@gemma/graphics/knots.ts";
import type { Thing } from "./shapes.ts";

export type Guide = Path | Drawing | Mesh | Thing | readonly (Thing | null)[];
interface Solid { readonly mesh: Mesh; readonly placement?: Transform<3> }
type Corners = Float32Array | Float64Array;
interface Picks { readonly count: number; readonly seed: number; readonly length: number; readonly spots: Float32Array }
const { ceil, hypot, max, sqrt } = Math, curved = 16;

const closed = ({ contours }: Path) => ({ contours: contours.filter(contour => contour.closed) });
function drawn(path: Path, stroke: NonNullable<Layer["stroke"]>) {
  const [left, bottom, right, top] = bounds(path) ?? [0, 0, 0, 0];
  return outline(dash(path, stroke.dash, stroke.offset), stroke, 1e-3 * (max(right - left, top - bottom) + stroke.width));
}
export const isFlat = (guide: Guide): guide is Path | Drawing => "layers" in guide || "contours" in guide;
export const areasOf = memo((guide: Path | Drawing) => !("layers" in guide) ? [closed(guide)] : layersOf(guide).flatMap(({ path, fill, stroke }) =>
  fill ? [closed(path)] : stroke && stroke.width > 0 ? [drawn(path, stroke)] : []));

export const solidsOf = memo((guide: Guide) => isFlat(guide) ? null : [guide].flat().flatMap((thing): Solid[] => {
  if (!thing) return [];
  const [mesh, placement] = "geometry" in thing ? [thing.geometry, thing.placement] : [thing];
  return isMesh(mesh) && about(mesh).vertices ? [{ mesh, placement: placement && spaces.solid(placement) }] : [];
}));

function gathered(solids: readonly Solid[], name: "position" | "normal", meshOf = (mesh: Mesh) => mesh): Float32Array | Column {
  if (solids.length === 1 && !solids[0].placement) return columnOf(meshOf(solids[0].mesh), name);
  const all = new Float32Array(solids.reduce((sum, { mesh }) => sum + 3 * about(mesh).vertices, 0));
  let to = 0;
  for (const { mesh, placement = spaces.identity(3) } of solids) {
    const from = numbersOf(meshOf(mesh), name), [x, y, z] = name === "normal" ? facing(placement).normal : [placement.x, placement.y, placement.z];
    const [u, v, w] = name === "normal" ? [0, 0, 0] : placement.origin;
    for (let i = 0; i < from.length; i += 3) {
      const a = from[i], b = from[i + 1], c = from[i + 2];
      all[to++] = a * x[0] + b * y[0] + c * z[0] + u, all[to++] = a * x[1] + b * y[1] + c * z[1] + v, all[to++] = a * x[2] + b * y[2] + c * z[2] + w;
    }
  }
  return all;
}

const cornersOf = memo((guide: Guide): Corners => {
  if (isFlat(guide)) return Float64Array.from(areasOf(guide).flatMap(path => {
    const { x, y, caps } = sections(path, curved);
    return caps.flatMap(({ triangles }) => Array.from(triangles, point => [x[point], y[point], 0]).flat());
  }));
  const all = gathered(solidsOf(guide) ?? [], "position", originOf);
  return isColumn(all) ? all.read() : all;
});

const sumsOf = memo((corners: Corners) => {
  const sums = new Float64Array(corners.length / 9);
  let sum = 0;
  for (let i = 0, k = 0; i < sums.length; i++, k += 9) {
    const [a, b, c, d, e, f] = [3, 4, 5, 6, 7, 8].map(n => corners[k + n] - corners[k + n % 3]);
    const area = hypot(b * f - c * e, c * d - a * f, a * e - b * d);
    sums[i] = sum += area < Infinity ? area : 0;
  }
  return sums;
});

const lasts = new WeakMap<Corners, Picks>();
function picked(corners: Corners, count: number, seed: number) {
  const last = lasts.get(corners), sums = sumsOf(corners), whole = sums.at(-1) ?? 0;
  if (last?.count === count && last.seed === seed) return last;
  const length = whole > 0 ? count : 0, spots = new Float32Array(3 * length);
  for (let i = 0; i < length; i++) {
    const goal = luck(i, 0, seed) * whole, edge = sqrt(luck(i, 1, seed)), along = luck(i, 2, seed);
    let low = 0, high = sums.length - 1;
    while (low < high) {
      const middle = low + high >> 1;
      if (sums[middle] > goal) high = middle;
      else low = middle + 1;
    }
    spots[3 * i] = low, spots[3 * i + 1] = edge * (1 - along), spots[3 * i + 2] = edge * along;
  }
  const picks = { count, seed, length, spots };
  lasts.set(corners, picks);
  return picks;
}

const group = 256, standing = `struct Settings { count: f32, follow: f32, laid: f32 }
@group(0) @binding(0) var<uniform> settings: Settings;
${["spots", "corners", "normals"].map((name, i) => `@group(0) @binding(${i + 1}) var<storage, read> ${name}: array<f32>;`).join("\n")}
@group(0) @binding(4) var<storage, read_write> position: array<f32>;
@group(0) @binding(5) var<storage, read_write> rotation: array<f32>;
fn cornerOf(i: u32) -> vec3f { return vec3f(corners[i], corners[i + 1u], corners[i + 2u]); }
fn normalOf(i: u32) -> vec3f { return vec3f(normals[i], normals[i + 1u], normals[i + 2u]); }
fn angle(y: f32, x: f32) -> f32 { return select(degrees(atan2(y, x)), 0, x == 0 && y == 0); }
@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = 3u * id.x;
  if (id.x >= u32(settings.count)) { return; }
  let at = 9u * u32(spots[i]);
  let b = spots[i + 1u];
  let c = spots[i + 2u];
  let place = (1 - b - c) * cornerOf(at) + b * cornerOf(at + 3u) + c * cornerOf(at + 6u);
  var turn = vec3f();
  if (settings.follow > 0) {
    let way = (1 - b - c) * normalOf(at) + b * normalOf(at + 3u) + c * normalOf(at + 6u);
    if (settings.laid > 0) { turn = vec3f(angle(way.z, length(way.xy)), 0, angle(-way.x, way.y)); }
    else { turn = vec3f(angle(-way.y, length(way.xz)), angle(way.x, way.z), 0); }
  }
  for (var k = 0u; k < 3u; k++) {
    position[i + k] = place[k];
    rotation[i + k] = turn[k];
  }
}`;

export function scatter(guide: Guide, { count, seed, laid, follow }: { readonly count: number; readonly seed: number; readonly laid: boolean; readonly follow: boolean }) {
  if (!count) return { length: 0, position: new Float64Array(), rotation: new Float64Array() };
  foresee(() => [standing]);
  const solids = solidsOf(guide);
  for (const { mesh } of solids ?? []) needTriangles(mesh);
  if (isFlat(guide)) areasOf(guide).forEach(fitting);
  const corners = cornersOf(isMesh(guide) ? originOf(guide) : guide), { length, spots } = picked(corners, count, seed);
  if (solids && length) return { length, ...computeColumns({
    code: standing, groups: ceil(length / group), numbers: Float32Array.of(length, Number(follow), Number(laid), 0),
    tables: [spots, gathered(solids, "position"), gathered(solids, "normal")], columns: { position: 3 * length, rotation: 3 * length },
  }) };
  const position = new Float64Array(3 * length), rotation = new Float64Array(3 * length);
  for (let i = 0; i < 3 * length; i += 3) {
    const at = 9 * spots[i], b = spots[i + 1], c = spots[i + 2], a = 1 - b - c;
    position[i] = a * corners[at] + b * corners[at + 3] + c * corners[at + 6];
    position[i + (laid ? 2 : 1)] = (laid ? -1 : 1) * (a * corners[at + 1] + b * corners[at + 4] + c * corners[at + 7]);
  }
  return { length, position, rotation };
}
