import { transforms } from "@gemma/core";
import { bounds, dash, joined, outline } from "@gemma/graphics";
import { columnOf, computeColumns } from "@gemma/graphics/pass.js";
import { luck } from "./chance.js";
import { numbersOf, originOf } from "./moved.js";
import { facing } from "./recipe.js";
import { sections } from "./solids.js";
import { once } from "./surface.js";
import { fits } from "./trace.js";

const { ceil, hypot, max, sqrt } = Math, curved = 16;

const closed = ({ contours }) => ({ contours: contours.filter(contour => contour.closed) });
function drawn(path, stroke) {
  const [left, bottom, right, top] = bounds(path) ?? [0, 0, 0, 0];
  return outline(dash(path, stroke.dash, stroke.offset), stroke, 1e-3 * (max(right - left, top - bottom) + stroke.width));
}
export const areasOf = once(guide => !guide.layers ? [closed(guide)] : guide.layers.flatMap(({ path, fill, stroke }) =>
  fill ? [closed(joined(path))] : stroke?.width > 0 ? [drawn(joined(path), stroke)] : []));

const readOf = column => column.desk ? column.read() : column;
export const solidsOf = once(guide => guide.layers || guide.contours ? null : [guide].flat()
  .map(thing => ({ mesh: thing.geometry ?? thing, placement: thing.placement && transforms.solid(thing.placement) })).filter(({ mesh }) => mesh.vertices));

function gathered(solids, name, meshOf = mesh => mesh) {
  if (solids.length === 1 && !solids[0].placement) return columnOf(meshOf(solids[0].mesh), name);
  const all = new Float32Array(solids.reduce((sum, { mesh }) => sum + 3 * mesh.vertices, 0));
  let to = 0;
  for (const { mesh, placement = transforms.identity(3) } of solids) {
    const from = numbersOf(meshOf(mesh), name), [x, y, z] = name === "normal" ? facing(placement).normal : [placement.x, placement.y, placement.z];
    const [u, v, w] = name === "normal" ? [0, 0, 0] : placement.origin;
    for (let i = 0; i < from.length; i += 3) {
      const a = from[i], b = from[i + 1], c = from[i + 2];
      all[to++] = a * x[0] + b * y[0] + c * z[0] + u, all[to++] = a * x[1] + b * y[1] + c * z[1] + v, all[to++] = a * x[2] + b * y[2] + c * z[2] + w;
    }
  }
  return all;
}

const cornersOf = once(guide => solidsOf(guide) ? readOf(gathered(solidsOf(guide), "position", originOf)) : Float64Array.from(areasOf(guide).flatMap(path => {
  const { x, y, caps } = sections(path, curved);
  return caps.flatMap(({ triangles }) => Array.from(triangles, point => [x[point], y[point], 0]).flat());
})));

const sumsOf = once(corners => {
  const sums = new Float64Array(corners.length / 9);
  let sum = 0;
  for (let i = 0, k = 0; i < sums.length; i++, k += 9) {
    const [a, b, c, d, e, f] = [3, 4, 5, 6, 7, 8].map(n => corners[k + n] - corners[k + n % 3]);
    const area = hypot(b * f - c * e, c * d - a * f, a * e - b * d);
    sums[i] = sum += area < Infinity ? area : 0;
  }
  return sums;
});

const lasts = new WeakMap();
function picked(corners, count, seed) {
  const last = lasts.get(corners), sums = sumsOf(corners), whole = sums.at(-1);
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

export function scatter(guide, { count, seed, laid, follow }) {
  const solids = solidsOf(guide);
  if (!solids && !areasOf(guide).every(fits)) return { fault: "Too large" };
  const corners = cornersOf(guide.mesh ? originOf(guide) : guide), { length, spots } = picked(corners, count, seed);
  if (solids && length) return { length, ...computeColumns({
    code: standing, groups: ceil(length / group), numbers: Float32Array.of(length, follow, laid, 0),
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
