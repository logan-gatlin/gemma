import { computeColumns } from "@gemma/graphics/pass.js";
import { row } from "./recipe.js";

const { ceil } = Math, none = new Float32Array(4);

export const group = 256;
export const real = "fn gemmaReal(v: vec3f) -> bool { return all((bitcast<vec3u>(v) & vec3u(0x7f800000u)) != vec3u(0x7f800000u)); }";
export const look = "fn look(picture: texture_2d<f32>, uv: vec2f) -> vec4f { return textureSampleLevel(picture, smoothly, vec2f(uv.x, 1 - uv.y), 0.0); }";
export const threeOf = (name, at) => `vec3f(${name}[${at}], ${name}[${at} + 1u], ${name}[${at} + 2u])`;
export const settings = names => `struct Settings { ${names.map(name => `${name}: f32`).join(", ")} }
@group(0) @binding(0) var<uniform> settings: Settings;`;
export const bindings = (tables, columns) => [...tables.map(name => `var<storage, read> ${name}`), ...columns.map(name => `var<storage, read_write> ${name}`)]
  .map((text, i) => `@group(0) @binding(${i + 1}) ${text}: array<f32>;`).join("\n");

export const each = body => `@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings.count)) { return; }
${body}
}`;
const steps = (names, tables, columns, body) => `${settings(["count", ...names])}
${bindings(tables, columns)}
${each(body)}`;
const run = (code, count, given, tables, columns) => computeColumns({
  code, groups: ceil(count / group), numbers: Float32Array.of(count, ...given), tables: tables.map(data => data ?? none), columns,
});

const sizing = steps(["a", "b", "c"], ["scale"], ["sizes"], "  sizes[i] = sqrt(abs(scale[3u * i] * scale[3u * i + 1u]));");
export const sizesOnCard = scale => run(sizing, scale.length / 3, [0, 0, 0], [scale], { sizes: scale.length / 3 }).sizes;

const painting = steps(["colored", "fading", "c"], ["color", "opacity"], ["paints"], `  for (var k = 0u; k < 3u; k++) { paints[4u * i + k] = 1.0; }
  if (settings.colored > 0) {
    for (var k = 0u; k < 3u; k++) { paints[4u * i + k] = mix(1.0, color[4u * i + k], saturate(color[4u * i + 3u])); }
  }
  paints[4u * i + 3u] = 1.0;
  if (settings.fading > 0) { paints[4u * i + 3u] = saturate(opacity[i]); }`);
export const paintsOnCard = (color, opacity, count) => run(painting, count, [Number(!!color), Number(!!opacity), 0], [color, opacity], { paints: 4 * count }).paints;

const spot = at => `spots[s + ${at}u]`, three = at => `vec3f(${[at, at + 1, at + 2].map(spot).join(", ")})`;
const placing = steps(["each", "sized", "painted"], ["positions", "sizes", "paints", "spots"], ["position", "scale", "color", "opacity"], `  let own = i % u32(settings.each);
  let s = ${row}u * (i / u32(settings.each));
  let x = ${three(0)};
  let y = ${three(4)};
  let p = x * positions[3u * own] + y * positions[3u * own + 1u] + ${three(8)} * positions[3u * own + 2u] + ${three(12)};
  var paint = vec4f(1);
  if (settings.painted > 0) { paint = vec4f(paints[4u * own], paints[4u * own + 1u], paints[4u * own + 2u], paints[4u * own + 3u]); }
  let mixed = mix(paint.rgb, ${three(16)}, ${spot(19)});
  for (var k = 0u; k < 3u; k++) {
    position[3u * i + k] = p[k];
    color[4u * i + k] = mixed[k];
  }
  color[4u * i + 3u] = 1.0;
  scale[i] = sqrt(length(cross(x, y))) * select(1.0, sizes[own], settings.sized > 0);
  opacity[i] = paint.a * ${spot(3)};`);
export const pointsOnCard = ({ position, sizes, paints, count: own }, spots, count) => run(placing, count, [own, Number(!!sizes), Number(!!paints)], [position, sizes, paints, spots],
  { position: 3 * count, scale: count, color: 4 * count, opacity: count });

const linking = steps(["each", "points", "fading"], ["starts", "ends", "fades"], ["one", "two", "three"], `  let own = i % u32(settings.each);
  let link = vec2f(starts[own], ends[own]);
  let there = all(link >= vec2f(0)) && all(link < vec2f(settings.points)) && all(link == floor(link));
  let moved = select(vec2f(-1), link + settings.points * floor(f32(i / u32(settings.each))), there);
  one[i] = moved.x;
  two[i] = moved.y;
  three[i] = select(1.0, fades[own], settings.fading > 0);`);
export function linksOnCard([from, to, opacity], points, count) {
  const { one, two, three } = run(linking, count, [from.length, points, Number(!!opacity)], [from, to, opacity], { one: count, two: count, three: count });
  return { from: one, to: two, opacity: three };
}

const using = (tables, columns, body, also = "") => `${settings(["count", "points", "fading", "corners"])}
${bindings(["starts", "ends", "fades", ...tables], columns)}
${also}
var<workgroup> marks: array<atomic<u32>, ${group / 32}>;
var<workgroup> before: atomic<u32>;
fn used(i: u32) -> bool {
  if (i >= u32(settings.count)) { return false; }
  let link = vec2f(starts[i], ends[i]);
  let there = all(link >= vec2f(0)) && all(link < vec2f(settings.points)) && all(link == floor(link));
  return there && link.x != link.y && (settings.fading == 0 || fades[i] > 0);
}
fn marked(end: u32) -> u32 {
  var sum = 0u;
  for (var k = 0u; k < ${group / 32}u; k++) { sum += countOneBits(atomicLoad(&marks[k]) & select((1u << (end - min(end, 32u * k))) - 1u, ${2 ** 32 - 1}u, end >= 32u * (k + 1u))); }
  return sum;
}
@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u, @builtin(local_invocation_index) own: u32, @builtin(workgroup_id) at: vec3u) {
  let here = used(id.x);
  if (here) { atomicOr(&marks[own / 32u], 1u << (own % 32u)); }
${body}
}`;
const tally = using([], ["sums"], `  workgroupBarrier();
  if (own == 0u) { sums[at.x] = f32(marked(${group}u)); }`);
const listing = using(["sums"], ["rows"], `  for (var k = own; k < at.x; k += ${group}u) { atomicAdd(&before, u32(sums[k])); }
  workgroupBarrier();
  let start = atomicLoad(&before);
  if (here) { rows[start + marked(own)] = f32(id.x); }
  if (own == 0u && at.x == arrayLength(&sums) - 1u) {
    args[0] = u32(settings.corners);
    args[1] = start + marked(${group}u);
  }`, "@group(0) @binding(6) var<storage, read_write> args: array<u32>;");
export function usedOnCard([from, to, opacity], points) {
  const count = from.length, given = [points, Number(!!opacity), 6], tables = [from, to, opacity];
  const { sums } = run(tally, count, given, tables, { sums: ceil(count / group) });
  return run(listing, count, given, [...tables, sums], { rows: count, args: 4 });
}
