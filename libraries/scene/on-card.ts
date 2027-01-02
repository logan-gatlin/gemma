import { upright } from "./orientation.ts";
export { upright } from "./orientation.ts";
import type { Numbers, Picture, Vector3 } from "@gemma/core";
import { computeColumns, type Data } from "@gemma/graphics/pass.ts";

type Names = readonly string[];
export type Ends = readonly [from: Data, to: Data, opacity: Data | null];
const { ceil, PI } = Math, none = new Float32Array(4);

export const group = 256, row = 20;
export const real = "fn gemmaReal(v: vec3f) -> bool { return all((bitcast<vec3u>(v) & vec3u(0x7f800000u)) != vec3u(0x7f800000u)); }";
export const axes = `${real}
fn or(v: vec3f, other: vec3f) -> vec3f { return select(other, v, gemmaReal(v)); }
fn axes(turn: vec3f) -> mat3x3f {
  let c = cos(radians(turn - 360 * round(turn / 360)));
  let s = sin(radians(turn - 360 * round(turn / 360)));
  return mat3x3f(vec3f(c.z * c.y, s.z * c.y, -s.y), vec3f(c.z * s.y * s.x - s.z * c.x, s.z * s.y * s.x + c.z * c.x, c.y * s.x),
    vec3f(c.z * s.y * c.x + s.z * s.x, s.z * s.y * c.x - c.z * s.x, c.y * c.x));
}`;
export const angles = `fn angles(way: mat3x3f) -> vec3f {
  let level = length(vec2f(way[1].z, way[2].z));
  let free = level > ${upright};
  return vec3f(select(atan2(-way[2].y, way[1].y), atan2(way[1].z, way[2].z), free), atan2(-way[0].z, level), select(0.0, atan2(way[0].y, way[0].x), free)) * ${180 / PI};
}`;
export const look = "fn look(picture: texture_2d<f32>, uv: vec2f) -> vec4f { return textureSampleLevel(picture, smoothly, vec2f(uv.x, 1 - uv.y), 0.0); }";
export const threeOf = (name: string, at: string) => `vec3f(${name}[${at}], ${name}[${at} + 1u], ${name}[${at} + 2u])`;
export const settings = (names: Names) => `struct Settings { ${names.map(name => `${name}: f32`).join(", ")} }
@group(0) @binding(0) var<uniform> settings: Settings;`;
export const bindings = (tables: Names, columns: Names) => [...tables.map(name => `var<storage, read> ${name}`), ...columns.map(name => `var<storage, read_write> ${name}`)]
  .map((text, i) => `@group(0) @binding(${i + 1}) ${text}: array<f32>;`).join("\n");

export const each = (body: string, entry = "main") => `@compute @workgroup_size(${group})
fn ${entry}(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings.count)) { return; }
${body}
}`;
export const steps = (names: Names, tables: Names, columns: Names, body: string, also = "") => `${settings(["count", ...names])}
${bindings(tables, columns)}
${also}
${each(body)}`;
export const run = <C extends string>(code: string, count: number, given: Numbers, tables: readonly (Data | null)[], columns: Readonly<Record<C, number>>, picture?: Picture, entry?: string) => computeColumns({
  code, entry, groups: ceil(count / group), numbers: Float32Array.of(count, ...given), tables: tables.map(data => data ?? none), columns, ...picture && { images: [picture], smooth: true },
});

const sizing = steps(["a", "b", "c"], ["scale"], ["sizes"], "  sizes[i] = sqrt(abs(scale[3u * i] * scale[3u * i + 1u]));");
export const sizesOnCard = (scale: Data) => run(sizing, scale.length / 3, [0, 0, 0], [scale], { sizes: scale.length / 3 }).sizes;

const painting = steps(["colored", "fading", "c"], ["color", "opacity"], ["paints"], `  for (var k = 0u; k < 3u; k++) { paints[4u * i + k] = 1.0; }
  if (settings.colored > 0) {
    for (var k = 0u; k < 3u; k++) { paints[4u * i + k] = mix(1.0, color[4u * i + k], saturate(color[4u * i + 3u])); }
  }
  paints[4u * i + 3u] = 1.0;
  if (settings.fading > 0) { paints[4u * i + 3u] = saturate(opacity[i]); }`);
export const paintsOnCard = (color: Data | null, opacity: Data | null, count: number) => run(painting, count, [Number(!!color), Number(!!opacity), 0], [color, opacity], { paints: 4 * count }).paints;

const spot = (at: number) => `spots[s + ${at}u]`, three = (at: number) => `vec3f(${[at, at + 1, at + 2].map(spot).join(", ")})`;
const placement = `  let own = i % u32(settings.each);
  let s = ${row}u * (i / u32(settings.each));
  let x = ${three(0)};
  let y = ${three(4)};
  let p = x * positions[3u * own] + y * positions[3u * own + 1u] + ${three(8)} * positions[3u * own + 2u] + ${three(12)};`;
const locating = steps(["each", "b", "c"], ["positions", "spots"], ["position"], `${placement}
  for (var k = 0u; k < 3u; k++) { position[3u * i + k] = p[k]; }`);
export const positionsOnCard = (position: Data, spots: Data, count: number) => run(locating, count, [position.length / 3, 0, 0], [position, spots], { position: 3 * count }).position;

const placing = steps(["each", "sized", "painted"], ["positions", "sizes", "paints", "spots"], ["position", "scale", "color", "opacity"], `${placement}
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
export const pointsOnCard = ({ position, sizes = null, paints = null, count: own }: { readonly position: Data; readonly sizes?: Data | null; readonly paints?: Data | null; readonly count: number }, spots: Data, count: number) => run(placing, count, [own, Number(!!sizes), Number(!!paints)], [position, sizes, paints, spots],
  { position: 3 * count, scale: count, color: 4 * count, opacity: count });

const spreading = steps(["each", "scaled", "turned"], ["radii", "scales", "turns", "spots", "sizes"], ["splat", "rotation", "scale"], `
  let own = i % u32(settings.each);
  let at = 3u * own;
  let s = ${row}u * (i / u32(settings.each));
  var r = ${threeOf("radii", "at")};
  if (!gemmaReal(r)) {
    scale[i] = sizes[i];
    for (var k = 0u; k < 3u; k++) { splat[3u * i + k] = r[k]; rotation[3u * i + k] = 0; }
    return;
  }
  if (settings.scaled == 1) { r *= or(vec3f(scales[own]), vec3f(1)); }
  if (settings.scaled == 3) { r *= or(${threeOf("scales", "at")}, vec3f(1)); }
  var basis = mat3x3f(${three(0)}, ${three(4)}, ${three(8)});
  if (settings.turned > 0) { basis *= axes(or(${threeOf("turns", "at")}, vec3f(0))); }
  var rows = transpose(mat3x3f(basis[0] * r.x, basis[1] * r.y, basis[2] * r.z));
  var frame = mat3x3f(vec3f(1, 0, 0), vec3f(0, 1, 0), vec3f(0, 0, 1));
  for (var sweep = 0; sweep < 6; sweep++) {
    var changed = false;
    for (var a = 0u; a < 3u; a++) {
      let b = (a + 1u) % 3u;
      let x = rows[a]; let y = rows[b];
      let xx = dot(x, x); let yy = dot(y, y); let xy = dot(x, y);
      if (abs(xy) <= 1e-7 * sqrt(xx) * sqrt(yy)) { continue; }
      let tau = (yy - xx) / (2 * xy);
      let t = select(-1.0, 1.0, tau >= 0) / (abs(tau) + sqrt(1 + tau * tau));
      let c = inverseSqrt(1 + t * t);
      let u = frame[a]; let v = frame[b];
      rows[a] = c * (x - t * y); rows[b] = c * (y + t * x);
      frame[a] = c * (u - t * v); frame[b] = c * (v + t * u);
      changed = true;
    }
    if (!changed) { break; }
  }
  let turn = angles(frame);
  scale[i] = 1;
  for (var k = 0u; k < 3u; k++) {
    splat[3u * i + k] = length(rows[k]);
    rotation[3u * i + k] = turn[k];
  }`, axes + angles);
export const splatsOnCard = ({ radii, scale, rotation }: { radii: Data; scale: Data | null; rotation: Data | null }, spots: Data, sizes: Data) => {
  const each = radii.length / 3, count = sizes.length;
  return run(spreading, count, [each, scale ? scale.length / each : 0, Number(!!rotation)], [radii, scale, rotation, spots, sizes], { splat: 3 * count, rotation: 3 * count, scale: count });
};

const laying = steps(["scaled", "turned", "painted", "fading", "a", "b", "c"], ["position", "rotation", "scale", "color", "opacity"], ["spots"], `  let k = ${row}u * i;
  for (var n = 0u; n < ${row}u; n++) { spots[k + n] = 0.0; }
  let at = ${threeOf("position", "3u * i")};
  if (!gemmaReal(at)) { return; }
  var size = vec3f(1);
  if (settings.scaled == 1) { size = or(vec3f(scale[i]), size); }
  if (settings.scaled == 3) { size = or(${threeOf("scale", "3u * i")}, size); }
  var turn = vec3f(0);
  if (settings.turned > 0) { turn = or(${threeOf("rotation", "3u * i")}, turn); }
  let own = axes(turn);
  let ways = mat3x3f(own[0] * size.x, own[1] * size.y, own[2] * size.z);
  let origin = at - ways * vec3f(settings.a, settings.b, settings.c);
  for (var n = 0u; n < 3u; n++) {
    for (var m = 0u; m < 3u; m++) { spots[k + 4u * m + n] = ways[m][n]; }
    spots[k + 12u + n] = origin[n];
  }
  spots[k + 3u] = 1.0;
  if (settings.fading > 0 && opacity[i] < 1) { spots[k + 3u] = max(0.0, opacity[i]); }
  if (settings.painted > 0 && color[4u * i + 3u] > 0) {
    for (var n = 0u; n < 3u; n++) { spots[k + 16u + n] = color[4u * i + n]; }
    spots[k + 19u] = min(1.0, color[4u * i + 3u]);
  }`, axes);
export const spotsOnCard = ({ position, rotation, scale, color, opacity }: Readonly<Record<"position" | "rotation" | "scale" | "color" | "opacity", Data | null>>, count: number, hold: Vector3) => run(laying, count,
  [scale ? scale.length / count : 0, Number(!!rotation), Number(!!color), Number(!!opacity), ...hold], [position, rotation, scale, color, opacity], { spots: row * count }).spots;

const joining = steps(["each", "b", "c"], ["outer", "inner"], ["spots"], `  let each = u32(settings.each);
  let o = ${row}u * (i / each);
  let n = ${row}u * (i % each);
  let k = ${row}u * i;
  let ways = mat3x3f(${[0, 4, 8].map(at => threeOf("outer", `o + ${at}u`)).join(", ")});
  for (var m = 0u; m < 16u; m += 4u) {
    let way = ways * vec3f(inner[n + m], inner[n + m + 1u], inner[n + m + 2u]);
    for (var c = 0u; c < 3u; c++) { spots[k + m + c] = way[c] + select(0.0, outer[o + 12u + c], m == 12u); }
  }
  for (var m = 3u; m < 16u; m += 4u) { spots[k + m] = 0.0; }
  spots[k + 3u] = outer[o + 3u] * inner[n + 3u];
  let over = outer[o + 19u];
  let all = over + inner[n + 19u] * (1 - over);
  for (var c = 16u; c < 19u; c++) { spots[k + c] = mix(inner[n + c], outer[o + c], select(0.0, over / all, all > 0)); }
  spots[k + 19u] = all;`);
export const joinedOnCard = (outer: Data, inner: Data) => run(joining, outer.length * inner.length / row / row, [inner.length / row, 0, 0], [outer, inner], { spots: outer.length * inner.length / row }).spots;

const linking = steps(["each", "points", "fading"], ["starts", "ends", "fades"], ["one", "two", "three"], `  let own = i % u32(settings.each);
  let link = vec2f(starts[own], ends[own]);
  let there = all(link >= vec2f(0)) && all(link < vec2f(settings.points)) && all(link == floor(link));
  let moved = select(vec2f(-1), link + settings.points * floor(f32(i / u32(settings.each))), there);
  one[i] = moved.x;
  two[i] = moved.y;
  three[i] = select(1.0, fades[own], settings.fading > 0);`);
export function linksOnCard([from, to, opacity]: Ends, points: number, count: number) {
  const { one, two, three } = run(linking, count, [from.length, points, Number(!!opacity)], [from, to, opacity], { one: count, two: count, three: count });
  return { from: one, to: two, opacity: three };
}

const spanning = steps(["each", "b", "c"], ["spots", "points"], ["boxes"], `  let s = ${row}u * i;
  let ways = mat4x3f(${[0, 4, 8, 12].map(three).join(", ")});
  var low = vec3f(3e38);
  var high = -low;
  for (var k = 0u; k < 3u * u32(settings.each); k += 3u) {
    let p = ways * vec4f(${threeOf("points", "k")}, 1);
    low = min(low, p);
    high = max(high, p);
  }
  for (var k = 0u; k < 3u; k++) {
    boxes[6u * i + k] = low[k];
    boxes[6u * i + 3u + k] = high[k];
  }`);
export const boxesOnCard = (spots: Data, points: Data) => run(spanning, spots.length / row, [points.length / 3, 0, 0], [spots, points], { boxes: 6 * spots.length / row }).boxes;

export const seatings = [sizing, painting, placing, laying, joining, linking, spanning];

const using = (tables: Names, columns: Names, body: string, also = "") => `${settings(["count", "points", "fading", "corners"])}
${bindings(["starts", "ends", "fades", ...tables], columns)}
${also}
fn used(i: u32) -> bool {
  if (i >= u32(settings.count)) { return false; }
  let link = vec2f(starts[i], ends[i]);
  let there = all(link >= vec2f(0)) && all(link < vec2f(settings.points)) && all(link == floor(link));
  return there && link.x != link.y && (settings.fading == 0 || fades[i] > 0);
}
@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let first = id.x * ${group}u;
  var sum = 0u;
${body}
}`;
const tally = using([], ["sums"], `  for (var k = 0u; k < ${group}u; k++) { sum += u32(used(first + k)); }
  sums[id.x] = f32(sum);`);
const listing = using(["sums"], ["rows"], `  for (var k = 0u; k < id.x; k++) { sum += u32(sums[k]); }
  for (var k = 0u; k < ${group}u; k++) {
    if (used(first + k)) {
      rows[sum] = f32(first + k);
      sum++;
    }
  }
  if (id.x + 1u == arrayLength(&sums)) {
    args[0] = u32(settings.corners);
    args[1] = sum;
  }`, "@group(0) @binding(6) var<storage, read_write> args: array<u32>;");
export const usings = [tally, listing];
export function usedOnCard([from, to, opacity]: Ends, points: number) {
  const count = from.length, given = [points, Number(!!opacity), 6], tables = [from, to, opacity];
  const { sums } = run(tally, count, given, tables, { sums: ceil(count / group) });
  return run(listing, count, given, [...tables, sums], { rows: count, args: 4 });
}
