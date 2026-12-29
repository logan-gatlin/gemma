import { light } from "@gemma/core/internal.ts";
import { computeColumns, fits, type Data } from "@gemma/graphics/pass.ts";
import type { Part } from "@gemma/graphics/mesh-worker.ts";
import { enough } from "./dots.ts";
import { ordered } from "./radix.ts";
import { axes, group, row as stride, threeOf } from "./on-card.ts";
import { row, type Arranged } from "./things.ts";
import { inTurn, viewTypes } from "./view-code.ts";

const { ceil, sqrt, log } = Math, empty = new Float32Array(4), rim = sqrt(2 * log(255));
const ellipse = `struct Ellipse { center: vec3f, ratio: f32, major: vec2f, color: vec2u }`;
const project = `${viewTypes}
${ellipse}
${axes}
${light.wgsl}
struct Settings { view: GemmaView, thing: GemmaThing, count: f32, scaled: f32, turned: f32, painted: f32, each: f32, copied: f32 }
@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var<storage, read> positions: array<f32>;
@group(0) @binding(2) var<storage, read> radii: array<f32>;
@group(0) @binding(3) var<storage, read> rotations: array<f32>;
@group(0) @binding(4) var<storage, read> scales: array<f32>;
@group(0) @binding(5) var<storage, read> colors: array<vec4f>;
@group(0) @binding(6) var<storage, read> spots: array<f32>;
@group(0) @binding(7) var<storage, read_write> ellipses: array<Ellipse>;
@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings.count)) { return; }
  let view = settings.view;
  let t = settings.thing;
  let way = mat3x3f(t.x, t.y, t.z);
  let index = i % u32(settings.each);
  let at = 3u * index;
  var origin = t.origin;
  var basis = way;
  var color = vec4f(1);
  if (settings.painted > 0) { color = colors[index]; }
  if (settings.copied > 0) {
    let spot = ${stride}u * (i / u32(settings.each));
    basis = way * mat3x3f(${threeOf("spots", "spot")}, ${threeOf("spots", "spot + 4u")}, ${threeOf("spots", "spot + 8u")});
    origin += way * ${threeOf("spots", "spot + 12u")};
    color = vec4f(mix(color.rgb, ${threeOf("spots", "spot + 16u")}, spots[spot + 19u]), color.a * spots[spot + 3u]);
  }
  let p = basis * ${threeOf("positions", "at")} + origin;
  let depth = dot(p, view.forward);
  if (!(depth >= view.near && depth < view.far)) { return; }
  let opacity = color.a * t.tint.a;
  var scale = ${threeOf("radii", "at")};
  if (settings.scaled == 1) { scale *= or(vec3f(scales[index]), vec3f(1)); }
  if (settings.scaled == 3) { scale *= or(${threeOf("scales", "at")}, vec3f(1)); }
  if (!gemmaReal(scale) || all(scale == vec3f(0))) { return; }
  if (settings.turned > 0) { basis *= axes(or(${threeOf("rotations", "at")}, vec3f(0))); }
  let clip = view.matrix * vec4f(p, 1);
  let center = clip.xy / clip.w;
  let rows = transpose(view.matrix);
  let slope = clamp(center + 2.0 * view.shift.xy, vec2f(-1.3), vec2f(1.3)) - 2.0 * view.shift.xy;
  let step = 0.5 * view.size / clip.w;
  let dx = ((rows[0].xyz - slope.x * rows[3].xyz) * basis) * scale * step.x;
  let dy = ((rows[1].xyz - slope.y * rows[3].xyz) * basis) * scale * step.y;
  let spans = max(abs(dx), abs(dy));
  let factor = max(1.0, max(max(spans.x, spans.y), spans.z));
  let x = dx / factor;
  let y = dy / factor;
  let noise = 0.3 / factor / factor;
  let a = dot(x, x) + noise;
  let b = dot(x, y);
  let c = dot(y, y) + noise;
  if (any((abs(center) - 1.0) * view.size * 0.5 > ${rim} * sqrt(vec2f(a, c)) * factor)) { return; }
  let large = 0.5 * (a + c + length(vec2f(a - c, 2.0 * b)));
  let v = select(vec2f(b, large - a), vec2f(large - c, b), a >= c);
  var direction = vec2f(1, 0);
  if (dot(v, v) > 0.0) { direction = normalize(v); }
  let area = cross(x, y);
  let determinant = dot(area, area) + noise * (a + c - noise);
  let paint = vec4f(t.tint.rgb * linearRGB(max(vec3f(0), color.rgb)), opacity);
  ellipses[i] = Ellipse(vec3f(center, depth), sqrt(determinant) / large, direction * (sqrt(large) * factor), vec2u(pack2x16float(paint.rg), pack2x16float(paint.ba)));
}`;

const join = `${ellipse}
@group(0) @binding(0) var<uniform> counts: vec4f;
@group(0) @binding(1) var<storage, read> left: array<Ellipse>;
@group(0) @binding(2) var<storage, read> right: array<Ellipse>;
@group(0) @binding(3) var<storage, read_write> both: array<Ellipse>;
@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (id.x < u32(counts.x)) { both[id.x] = left[id.x]; }
  else if (id.x < u32(counts.y)) { both[id.x] = right[id.x - u32(counts.x)]; }
}`;

const distances = `${ellipse}
@group(0) @binding(0) var<uniform> count: vec4f;
@group(0) @binding(1) var<storage, read> ellipses: array<Ellipse>;
@group(0) @binding(2) var<storage, read_write> keys: array<u32>;
@group(0) @binding(3) var<storage, read_write> order: array<u32>;
@group(0) @binding(4) var<storage, read_write> args: array<atomic<u32>>;
var<workgroup> visible: atomic<u32>;
@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i == 0u) { atomicStore(&args[0], 6u); }
  if (i < u32(count.x)) {
    let depth = ellipses[i].center.z;
    if (depth > 0) { atomicAdd(&visible, 1u); }
    keys[i] = ~bitcast<u32>(depth);
    order[i] = i;
  }
  workgroupBarrier();
  if (i % ${group}u == 0u) { atomicAdd(&args[1], atomicLoad(&visible)); }
}`;

export const splatting = `${viewTypes}
${ellipse}
@group(0) @binding(0) var<uniform> view: GemmaView;
@group(1) @binding(2) var<storage, read> ellipses: array<Ellipse>;
@group(1) @binding(3) var<storage, read> order: array<u32>;
struct Point { @builtin(position) at: vec4f, @location(0) delta: vec2f, @location(1) @interpolate(flat) color: vec4f }
@vertex fn place(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Point {
  let e = ellipses[order[index]];
  let corner = select(vertex, 6u - vertex, vertex > 2u);
  var delta = (2.0 * vec2f(f32(corner & 1u), f32(corner >> 1u)) - 1.0) * ${rim};
  let minor = e.ratio * vec2f(-e.major.y, e.major.x);
  var offset = delta.x * e.major + delta.y * minor;
  if (any(abs(e.major) > view.size)) {
    let axis = normalize(e.major);
    let along = mat2x2f(axis, vec2f(-axis.y, axis.x));
    let halfSize = view.size * 0.5;
    let middle = -(e.center.xy * halfSize) * along;
    let extent = vec2f(dot(halfSize, abs(along[0])), dot(halfSize, abs(along[1])));
    let size = max(vec2f(0.54772256), length(e.major) * vec2f(1, e.ratio));
    let local = clamp(delta * size - middle, -extent, extent);
    delta = (middle + local) / size;
    offset = along * local - e.center.xy * halfSize;
  }
  let clip = view.matrix * vec4f(e.center.z * view.forward, 1);
  let at = vec4f(e.center.xy + 2.0 * offset / view.size, clip.z / clip.w, 1);
  return Point(at, delta, vec4f(unpack2x16float(e.color.x), unpack2x16float(e.color.y)));
}
fn shade(p: Point) -> vec4f {
  let alpha = min(0.99, p.color.a * exp(-0.5 * dot(p.delta, p.delta)));
  if (alpha < 1.0 / 255.0) { discard; }
  return vec4f(p.color.rgb * alpha, alpha);
}
@fragment fn paint(p: Point) -> @location(0) vec4f { return shade(p); }
${inTurn(2)}
@fragment fn between(p: Point) -> @location(0) vec4f {
  if (!gemmaInTurn(p.at)) { discard; }
  return shade(p);
}`;

function together(rows: readonly Data[]): Data {
  if (rows.length === 1) return rows[0];
  const mid = rows.length >> 1, left = together(rows.slice(0, mid)), right = together(rows.slice(mid)), length = left.length + right.length;
  return computeColumns({ code: join, groups: ceil(length / 8 / group), numbers: Float32Array.of(left.length / 8, length / 8, 0, 0), tables: [left, right], columns: { both: length } }).both;
}

type Cloud = Arranged["clouds"][number];
interface Projection {
  readonly geometry: readonly unknown[];
  readonly paint: readonly unknown[];
  readonly rows: Data;
  readonly order: Data;
  readonly args: Data;
}
const recent = new WeakMap<Data, Projection[]>();
const equal = (a: readonly unknown[], b: readonly unknown[]) => a.length === b.length && a.every((value, i) => value === b[i]);

function sorted(rows: Data, instances: number) {
  const keyed = computeColumns({ code: distances, groups: ceil(instances / group), numbers: Float32Array.of(instances, 0, 0, 0), tables: [rows], columns: { keys: instances, order: instances, args: 4 } });
  return { order: ordered(keyed), args: keyed.args };
}

function projectCloud({ count, first, position, radii, rotation, scale, color, spots }: Cloud, things: Float32Array, view: Float32Array) {
  const each = radii.length / 3;
  return computeColumns({
    code: project, groups: ceil(count / group), tables: [position, radii, rotation ?? empty, scale ?? empty, color ?? empty, spots ?? empty],
    numbers: Float32Array.of(...view, ...things.subarray(first * row, (first + 1) * row), count, scale ? scale.length / each : 0, Number(!!rotation), Number(!!color), each, Number(!!spots), 0, 0),
    columns: { ellipses: 8 * count },
  }).ellipses;
}

function projection({ clouds, things }: Arranged, view: Float32Array, count: number) {
  const first = clouds[0].position, known = recent.get(first) ?? [];
  const geometry: unknown[] = [...view.subarray(0, 16).filter((_, k) => k % 4 !== 2), ...view.subarray(20, 23), ...view.subarray(24, 30)];
  const paint: unknown[] = [];
  for (const cloud of clouds) {
    const at = cloud.first * row;
    geometry.push(cloud.position, cloud.radii, cloud.scale, cloud.rotation, cloud.spots, cloud.count);
    for (let k = 0; k < 16; k++) if (k % 4 !== 3) geometry.push(things[at + k]);
    paint.push(cloud.color, ...things.subarray(at + 16, at + 20));
  }
  const last = known.find(item => equal(item.geometry, geometry));
  if (last && equal(last.paint, paint)) return last;
  const rows = together(clouds.map(cloud => projectCloud(cloud, things, view)));
  const { order, args } = last ?? sorted(rows, count);
  const made = { geometry, paint, rows, order, args };
  recent.set(first, [made, ...known.filter(item => item !== last).slice(0, 1)]);
  return made;
}

export function splats(scene: Arranged, view: Float32Array, code: number): Part<Data> {
  const instances = scene.clouds.reduce((n, cloud) => n + cloud.count, 0);
  enough(instances, "splats across the scene");
  const n = instances, sources = [4, 3, 3, 3, 3], sorting = [1, 1, 1, 1, 1, 1], projections = scene.clouds.length > 1 ? [8, 8, 8] : [8];
  if (!fits(...[...sources, ...sorting, ...projections].map(width => n * width)))
    throw `There is too little graphics memory for ${n.toLocaleString("en")} splats together`;
  const { rows, order, args } = projection(scene, view, instances);
  return {
    code, vertex: "place", over: "paint", columns: [null, null, null, null, null], wires: [rows, order], images: [null],
    args, count: 6, instances, copied: true, runs: [[0, 1]],
  };
}
