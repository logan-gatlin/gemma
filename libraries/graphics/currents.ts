import type { Picture, Size, Vector2 } from "@gemma/core";
import { light } from "@gemma/core/internal.ts";
import { foresee } from "./foresee.ts";
import { compute, toneOf, tonesOf } from "./pass.ts";

const { ceil, max, PI, round, sin } = Math;
const finest = 4, widest = 480, few = 16, tile = 16, turns = 2, halo = 2 * turns + 1, side = tile + 2 * halo, inner = side - 2, turned = inner * inner / 2;

const curve = `fn bend(t: f32) -> vec4f {
  return vec4f(t * (t * (2.0 - t) - 1.0), t * t * (3.0 * t - 5.0) + 2.0, t * (t * (4.0 - 3.0 * t) + 1.0), t * t * (t - 1.0)) / 2.0;
}`;

const gathering = `@group(0) @binding(0) var gathered: texture_storage_2d<rg32float, write>;
@group(0) @binding(1) var push: texture_2d<f32>;
fn clean(way: vec2f) -> vec2f {
  let odd = (bitcast<vec2u>(way) & vec2u(0x7f800000u)) == vec2u(0x7f800000u);
  return clamp(select(way, vec2f(0), odd), vec2f(-1e5), vec2f(1e5));
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(gathered);
  if (any(id.xy >= size)) { return; }
  let ratio = vec2f(textureDimensions(push)) / vec2f(size);
  let count = clamp(vec2u(ceil(ratio)), vec2u(1), vec2u(8));
  var sum = vec2f(0);
  for (var y = 0u; y < count.y; y++) {
    for (var x = 0u; x < count.x; x++) {
      sum += clean(textureLoad(push, vec2u((vec2f(id.xy) + (vec2f(vec2u(x, y)) + 0.5) / vec2f(count)) * ratio), 0).xy);
    }
  }
  textureStore(gathered, id.xy, vec4f(sum / f32(count.x * count.y) / ratio, 0, 0));
}`;

const passages = (tone: string) => `${light.wgsl}
@group(0) @binding(0) var open: texture_storage_2d<rg32float, write>;
@group(0) @binding(1) var walls: texture_2d<f32>;
fn clear(at: vec2f) -> f32 {
  let c = textureLoad(walls, clamp(vec2i(floor(at)), vec2i(0), vec2i(textureDimensions(walls)) - 1), 0);
  return 1.0 - saturate(${tone});
}
fn passage(start: vec2f, way: vec2f, across: vec2f) -> f32 {
  let many = clamp(i32(ceil(way.x + way.y)), 1, 8);
  let rows = clamp(i32(ceil(across.x + across.y)), 1, 8);
  var sum = 0.0;
  var middle = 1.0;
  for (var row = 0; row < rows; row++) {
    let off = (f32(row) + 0.5) / f32(rows) - 0.5;
    var least = 1.0;
    for (var i = 0; i <= many; i++) { least = min(least, clear(start + way * f32(i) / f32(many) + across * off)); }
    sum += least;
    if (abs(off) <= 0.51 / f32(rows)) { middle = min(middle, least); }
  }
  return select(sum / f32(rows), 0.0, middle < 0.5);
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(open);
  if (any(id.xy >= size)) { return; }
  let ratio = vec2f(textureDimensions(walls)) / vec2f(size);
  let middle = (vec2f(id.xy) + 0.5) * ratio;
  let right = vec2f(ratio.x, 0);
  let low = vec2f(0, ratio.y);
  var both = vec2f(0);
  if (id.x > 0u) { both.x = passage(middle - right, right, low); }
  if (id.y > 0u) { both.y = passage(middle - low, low, right); }
  textureStore(open, id.xy, vec4f(both, 0, 0));
}`;

const levels = `fn levelOf(at: vec2u) -> i32 {
  for (var i = 0; i < i32(arrayLength(&levels)); i++) {
    let level = vec2u(levels[i].xy);
    if (all(at >= level) && all(at < level + vec2u(levels[i].zw))) { return i; }
  }
  return -1;
}`;
const narrowing = `@group(0) @binding(0) var<storage, read> levels: array<vec4f>;
@group(0) @binding(1) var narrowed: texture_storage_2d<rg32float, write>;
@group(0) @binding(2) var open: texture_2d<f32>;
${levels}
fn passage(at: vec2u) -> vec2f {
  if (any(at >= textureDimensions(open))) { return vec2f(0); }
  return textureLoad(open, at, 0).xy;
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let level = levelOf(id.xy);
  if (level < 0) { return; }
  let wide = 1u << u32(level);
  let at = (id.xy - vec2u(levels[level].xy)) * wide;
  var sum = vec2f(0);
  for (var i = 0u; i < wide; i++) { sum += vec2f(passage(at + vec2u(0, i)).x, passage(at + vec2u(i, 0)).y); }
  textureStore(narrowed, id.xy, vec4f(sum / f32(wide), 0, 0));
}`;

const summing = `@group(0) @binding(0) var<storage, read> levels: array<vec4f>;
@group(0) @binding(1) var<storage, read> walled: array<f32>;
@group(0) @binding(2) var sums: texture_storage_2d<r32float, write>;
@group(0) @binding(3) var flow: texture_2d<f32>;
@group(0) @binding(4) var open: texture_2d<f32>;
${levels}
var<private> size: vec2u;
fn through(at: vec2u) -> vec2f {
  if (any(at >= size)) { return vec2f(0); }
  return textureLoad(flow, at, 0).xy * select(vec2f(1), textureLoad(open, at, 0).xy, walled[0] > 0.0);
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  size = textureDimensions(flow);
  let level = levelOf(id.xy);
  if (level < 0) { return; }
  let wide = 1u << u32(level);
  let at = (id.xy - vec2u(levels[level].xy)) * wide;
  var sum = 0.0;
  for (var i = 0u; i < wide; i++) {
    sum += through(at + vec2u(wide, i)).x - through(at + vec2u(0, i)).x + through(at + vec2u(i, wide)).y - through(at + vec2u(i, 0)).y;
  }
  textureStore(sums, id.xy, vec4f(sum));
}`;

const gate = `@group(0) @binding(0) var<storage, read> level: array<f32>;
fn gate(at: vec2i, size: vec2i) -> vec2f {
  if (any(at < vec2i(0)) || any(at >= size)) { return vec2f(0); }
  let left = saturate(vec2f(level[0], level[1]) - vec2f(at));
  let own = select(left.yx, textureLoad(open, at + vec2i(vec2f(level[2], level[3])), 0).xy, level[4] > 0.0);
  return select(vec2f(0), own, at > vec2i(0));
}
fn sumAt(at: vec2i) -> f32 { return textureLoad(sums, at + vec2i(vec2f(level[2], level[3])), 0).x; }`;
const settling = (wide: number, much: string) => `fn settle(k: u32) {
  let left = gates[k].x;
  let right = gates[k + 1].x;
  let top = gates[k].y;
  let low = gates[k + ${wide}].y;
  let all_ = left + right + top + low;
  if (all_ < 1e-4) { return; }
  pressures[k] += ${much} * ((left * pressures[k - 1] + right * pressures[k + 1] + top * pressures[k - ${wide}] + low * pressures[k + ${wide}] - outflows[k]) / all_ - pressures[k]);
}`;

const rim = few + 2;
const deepest = `${gate}
@group(0) @binding(1) var made: texture_storage_2d<r32float, write>;
@group(0) @binding(2) var sums: texture_2d<f32>;
@group(0) @binding(3) var open: texture_2d<f32>;
var<workgroup> pressures: array<f32, ${rim * rim}>;
var<workgroup> outflows: array<f32, ${rim * rim}>;
var<workgroup> gates: array<vec2f, ${rim * rim}>;
${settling(rim, (2 / (1 + sin(PI / few))).toFixed(3))}
@compute @workgroup_size(${few}, ${few})
fn main(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_id) me: vec3u) {
  if (any(group.xy > vec2u(0))) { return; }
  let at = vec2i(me.xy);
  let size = vec2i(textureDimensions(made));
  let k = (me.y + 1) * ${rim} + me.x + 1;
  gates[k] = gate(at, size);
  if (all(at < size)) { outflows[k] = sumAt(at); }
  workgroupBarrier();
  for (var i = 0u; i < 48u; i++) {
    if (((me.x + me.y + i) & 1u) == 0u) { settle(k); }
    workgroupBarrier();
  }
  if (all(at < size)) { textureStore(made, at, vec4f(pressures[k])); }
}`;

const rising = (last: boolean) => `${gate}
@group(0) @binding(1) var made: texture_storage_2d<${last ? "rg32float" : "r32float"}, write>;
@group(0) @binding(2) var sums: texture_2d<f32>;
@group(0) @binding(3) var open: texture_2d<f32>;
@group(0) @binding(4) var coarse: texture_2d<f32>;
${last ? "@group(0) @binding(5) var flow: texture_2d<f32>;" : ""}
var<workgroup> pressures: array<f32, ${side * side}>;
var<workgroup> outflows: array<f32, ${side * side}>;
var<workgroup> gates: array<vec2f, ${side * side}>;
${curve}
${settling(side, "1.15")}
fn guess(at: vec2i) -> f32 {
  let place = 0.5 * vec2f(at) - 0.25;
  let base = vec2i(floor(place));
  let part = place - floor(place);
  let across = bend(part.x);
  let down = bend(part.y);
  let end = vec2i(textureDimensions(coarse)) - 1;
  var sum = 0.0;
  for (var y = 0; y < 4; y++) {
    for (var x = 0; x < 4; x++) { sum += across[x] * down[y] * textureLoad(coarse, clamp(base + vec2i(x, y) - 1, vec2i(0), end), 0).x; }
  }
  return sum;
}
@compute @workgroup_size(${tile}, ${tile})
fn main(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) me: u32) {
  let size = vec2i(textureDimensions(made));
  let first = ${tile} * vec2i(group.xy);
  if (any(first >= size)) { return; }
  let corner = first - ${halo};
  for (var i = me; i < ${side * side}u; i += ${tile * tile}u) {
    let at = corner + vec2i(vec2u(i % ${side}, i / ${side}));
    if (any(at < vec2i(0)) || any(at >= size)) { continue; }
    gates[i] = gate(at, size);
    outflows[i] = sumAt(at);
    pressures[i] = guess(at);
  }
  workgroupBarrier();
  let odd = u32(corner.x + corner.y + ${2 * halo});
  for (var turn = 0u; turn < ${2 * turns}u; turn++) {
    for (var i = me; i < ${turned}u; i += ${tile * tile}u) {
      let y = 1 + i / ${inner / 2};
      settle(y * ${side} + 1 + 2 * (i % ${inner / 2}) + ((odd + y + 1 + turn) & 1));
    }
    workgroupBarrier();
  }
  let own = vec2u(me % ${tile}, me / ${tile});
  let at = first + vec2i(own);
  if (any(at >= size)) { return; }
  let k = (own.y + ${halo}) * ${side} + own.x + ${halo};
  ${last ? `let slope = pressures[k] - vec2f(pressures[k - 1], pressures[k - ${side}]);
  textureStore(made, at, vec4f(select(vec2f(0), textureLoad(flow, at, 0).xy - slope, gates[k] > vec2f(0)), 0, 0));` : "textureStore(made, at, vec4f(pressures[k]));"}
}`;

const carrying = `@group(0) @binding(0) var<storage, read> told: array<f32>;
@group(0) @binding(1) var moved: texture_storage_2d<rg32float, write>;
@group(0) @binding(2) var flow: texture_2d<f32>;
@group(0) @binding(3) var push: texture_2d<f32>;
@group(0) @binding(4) var open: texture_2d<f32>;
var<private> size: vec2i;
${curve}
fn across(at: vec2i) -> f32 {
  if (at.x <= 0 || at.x >= size.x) { return 0.0; }
  return textureLoad(flow, vec2i(at.x, clamp(at.y, 0, size.y - 1)), 0).x;
}
fn down(at: vec2i) -> f32 {
  if (at.y <= 0 || at.y >= size.y) { return 0.0; }
  return textureLoad(flow, vec2i(clamp(at.x, 0, size.x - 1), at.y), 0).y;
}
fn speed(at: vec2f) -> vec2f {
  let a = at - vec2f(0, 0.5);
  let b = at - vec2f(0.5, 0);
  let i = vec2i(floor(a));
  let j = vec2i(floor(b));
  let s = fract(a);
  let t = fract(b);
  let x = vec2i(1, 0);
  let y = vec2i(0, 1);
  return vec2f(mix(mix(across(i), across(i + x), s.x), mix(across(i + y), across(i + 1), s.x), s.y),
    mix(mix(down(j), down(j + x), t.x), mix(down(j + y), down(j + 1), t.x), t.y));
}
fn arriving(at: vec2f, upright: bool) -> f32 {
  let place = at - select(vec2f(0, 0.5), vec2f(0.5, 0), upright);
  let base = vec2i(floor(place));
  let part = fract(place);
  let columns = bend(part.x);
  let rows = bend(part.y);
  var sum = 0.0;
  var least = 1e30;
  var highest = -1e30;
  for (var y = 0; y < 4; y++) {
    for (var x = 0; x < 4; x++) {
      let there = base + vec2i(x, y) - 1;
      let own = select(across(there), down(there), upright);
      sum += columns[x] * rows[y] * own;
      if (x > 0 && x < 3 && y > 0 && y < 3) {
        least = min(least, own);
        highest = max(highest, own);
      }
    }
  }
  return clamp(sum, least, highest);
}
fn spin(at: vec2i) -> f32 {
  return down(at) - down(at - vec2i(1, 0)) - across(at) + across(at - vec2i(0, 1));
}
fn pushed(at: vec2i) -> vec2f {
  if (any(at < vec2i(0)) || any(at >= size)) { return vec2f(0); }
  return textureLoad(push, at, 0).xy * told[3];
}
fn stirred(at: vec2f) -> vec2f {
  let from_ = vec2f(told[4], told[5]);
  let way = vec2f(told[6], told[7]) - from_;
  let far = length(at - from_ - way * saturate(dot(at - from_, way) / max(dot(way, way), 1e-6))) / told[10];
  return vec2f(told[8], told[9]) * exp(-far * far);
}
fn urged(own: f32, by: f32) -> f32 {
  return own + clamp(by - own, min(0.0, by), max(0.0, by));
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let at = vec2i(id.xy);
  size = vec2i(textureDimensions(moved));
  if (any(at >= size)) { return; }
  let seconds = told[0];
  let x = vec2i(1, 0);
  let y = vec2i(0, 1);
  let left = vec2f(at) + vec2f(0, 0.5);
  let top = vec2f(at) + vec2f(0.5, 0);
  let here = array(speed(left), speed(top));
  var fresh = told[1] * vec2f(arriving(left - seconds * speed(left - 0.5 * seconds * here[0]), false), arriving(top - seconds * speed(top - 0.5 * seconds * here[1]), true));
  var spins: array<f32, 9>;
  for (var i = 0; i < 9; i++) { spins[i] = spin(at + vec2i(i % 3, i / 3) - 1); }
  let much = abs(vec3f(spins[4], spins[7], spins[5]));
  let toLeft = vec2f((abs(spins[5]) + abs(spins[8]) - abs(spins[3]) - abs(spins[6])) / 4.0, much.y - much.x);
  let toTop = vec2f(much.z - much.x, (abs(spins[7]) + abs(spins[8]) - abs(spins[1]) - abs(spins[2])) / 4.0);
  let whirl = 0.5 * vec2f(spins[4] + spins[7], spins[4] + spins[5]);
  let strong = min(seconds * told[2] * vec2f(length(here[0]), length(here[1])), vec2f(0.5));
  fresh += strong * whirl * vec2f(toLeft.y / max(length(toLeft), 1e-9), -toTop.x / max(length(toTop), 1e-9));
  let own = pushed(at);
  fresh.x = urged(fresh.x, 0.5 * (own.x + pushed(at - x).x) + stirred(left).x);
  fresh.y = urged(fresh.y, 0.5 * (own.y + pushed(at - y).y) + stirred(top).y);
  let free = select(vec2f(1), textureLoad(open, at, 0).xy, told[12] > 0.0) * vec2f(at > vec2i(0));
  textureStore(moved, id.xy, vec4f(select(vec2f(0), clamp(fresh, vec2f(-told[11]), vec2f(told[11])), free > vec2f(0)), 0, 0));
}`;

const spreading = (tone: string) => `${light.wgsl}
@group(0) @binding(0) var<storage, read> told: array<f32>;
@group(0) @binding(1) var motion: texture_storage_2d<rg32float, write>;
@group(0) @binding(2) var smoothly: sampler;
@group(0) @binding(3) var flow: texture_2d<f32>;
@group(0) @binding(4) var walls: texture_2d<f32>;
fn soft(at: vec2f, size: vec2f) -> vec2f {
  let place = at - 0.5;
  let base = floor(place);
  let t = place - base;
  let s = 1.0 - t;
  let a = s * s * s / 6.0;
  let b = (4.0 - 3.0 * t * t * (2.0 - t)) / 6.0;
  let d = t * t * t / 6.0;
  let near = a + b;
  let far = 1.0 - near;
  let one = (base - 0.5 + b / near) / size;
  let two = (base + 1.5 + d / far) / size;
  return near.y * (near.x * textureSampleLevel(flow, smoothly, one, 0.0).xy + far.x * textureSampleLevel(flow, smoothly, vec2f(two.x, one.y), 0.0).xy)
    + far.y * (near.x * textureSampleLevel(flow, smoothly, vec2f(one.x, two.y), 0.0).xy + far.x * textureSampleLevel(flow, smoothly, two, 0.0).xy);
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let whole = textureDimensions(motion);
  if (any(id.xy >= whole)) { return; }
  let uv = (vec2f(id.xy) + 0.5) / vec2f(whole);
  let size = vec2f(textureDimensions(flow));
  let at = uv * size;
  let rim = min(vec2f(1), min(at, size - at));
  let c = textureSampleLevel(walls, smoothly, uv, 0.0);
  let free = 1.0 - told[2] * saturate(${tone});
  textureStore(motion, id.xy, vec4f(free * vec2f(told[0], told[1]) * rim * vec2f(soft(at + vec2f(0.5, 0), size).x, soft(at + vec2f(0, 0.5), size).y), 0, 0));
}`;

export function foreseeCurrents(walled: boolean) {
  foresee(() => [gathering, summing, deepest, rising(false), rising(true), carrying, spreading("0.0"), ...walled ? [...tonesOf().flatMap(tone => [passages(tone), spreading(tone)]), narrowing] : []]);
}

type Level = readonly [left: number, top: number, width: number, height: number];
export interface Grid extends Size { readonly levels: readonly Level[]; readonly atlas: Size }
export function gridFor({ width, height }: Size): Grid {
  const cell = max(finest, max(width, height) / widest), [columns, rows] = [width, height].map(n => max(2, round(n / cell)));
  const levels: Level[] = [[0, 0, columns, rows]];
  for (let w = columns, h = rows, top = 0; levels.length < 2 || max(w, h) > few;) {
    [w, h] = [ceil(w / 2), ceil(h / 2)];
    levels.push([columns, top, w, h]);
    top += h;
  }
  return { width: columns, height: rows, levels, atlas: { width: columns + levels[1][2], height: max(rows, levels.slice(1).reduce((sum, [, , , h]) => sum + h, 0)) } };
}

const told = ({ levels }: Grid) => new Float32Array(levels.flat());

export function opened(walls: Picture, grid: Grid) {
  const { width, height, atlas } = grid;
  const { open } = compute({ width, height, code: passages(toneOf(walls)), images: [walls], targets: { open: "rg32f" } });
  return compute({ ...atlas, code: narrowing, buffers: [told(grid)], images: [open], targets: { open: "rg32f" } }).open;
}

export const gathered = (push: Picture, { width, height }: Size) => compute({ width, height, code: gathering, images: [push], targets: { push: "rg32f" } }).push;

export interface Stir { readonly from: Vector2; readonly to: Vector2 }
export interface Urge { readonly seconds: number; readonly fade: number; readonly swirl: number; readonly push: Picture | null; readonly rate: number; readonly stir: Stir | null; readonly during: number }

export function advanced(flow: Picture | null, grid: Grid, open: Picture | null, { seconds, fade, swirl, push, rate, stir, during }: Urge) {
  const { width, height, levels, atlas } = grid, large = max(width, height), walled = Number(!!open);
  const [from, to] = stir ? [stir.from, stir.to].map(([x, y]) => [x * width, y * height]) : [[0, 0], [0, 0]];
  const keep = fade > 0 ? Math.exp(-seconds / fade) : 0, pull = stir ? [0, 1].map(k => (to[k] - from[k]) / during) : [0, 0];
  const moved = compute({
    width, height, code: carrying, images: [flow, push, open], targets: { flow: "rg32f" },
    buffers: [Float32Array.of(seconds, keep, 0.35 * swirl, push ? -rate : 0, ...from, ...to, ...pull, large / 26, 4 * large, walled)],
  }).flow;
  const { sums } = compute({ ...atlas, code: summing, buffers: [told(grid), Float32Array.of(walled)], images: [moved, open], targets: { sums: "r32f" } });
  const about = (i: number) => {
    const [left, top, w, h] = levels[i];
    return { width: w, height: h, buffers: [Float32Array.of(width / 2 ** i, height / 2 ** i, left, top, walled)] };
  };
  let { pressure } = compute({ ...about(levels.length - 1), code: deepest, images: [sums, open], targets: { pressure: "r32f" } });
  for (let i = levels.length - 2; i > 0; i--) ({ pressure } = compute({ ...about(i), code: rising(false), images: [sums, open, pressure], targets: { pressure: "r32f" } }));
  return compute({ ...about(0), code: rising(true), images: [sums, open, pressure, moved], targets: { flow: "rg32f" } }).flow;
}

export function motionOf(flow: Picture | null, { width, height }: Size, grid: Grid, walls: Picture | null, seconds: number) {
  const code = spreading(walls ? toneOf(walls) : "0.0"), scale = flow ? -seconds : 0;
  return compute({
    width, height, code, images: [flow, walls], targets: { motionMap: "rg32f" }, smooth: true,
    buffers: [Float32Array.of(scale * width / grid.width, scale * height / grid.height, Number(!!walls))],
  }).motionMap;
}
