import type { Picture, Vector2 } from "@gemma/core";
import { foresee } from "./foresee.ts";
import { compute } from "./pass.ts";
import { layered, layers } from "./resample.ts";
import { foreseePass, pass } from "./shading.ts";
import { pixels } from "./size.ts";

const { abs, ceil, cos, floor, log2, max, min, PI, sin } = Math;
const rows = 24, near = 3, block = 32, border = 16;

interface Optics { readonly map?: Picture | null; readonly blades: number; readonly rotation: number; readonly highlights: number }
const brightly = `input glare: f32;
fn swell(c: vec4f) -> vec4f {
  let m = max(c.r, max(c.g, c.b)) / max(c.a, 1e-5);
  return vec4f(c.rgb / (1.0 - glare * min(m, 1.0)), c.a);
}
fn calm(c: vec4f) -> vec4f {
  let m = max(c.r, max(c.g, c.b)) / max(c.a, 1e-5);
  return vec4f(c.rgb * max(1.0 - glare, 1.0 / (1.0 + glare * m)), c.a);
}
`;
const reach = `input map: texture;
input radius: f32;
fn reach(at: vec2f, size: vec2f) -> f32 {
  return radius * saturate(textureSampleLevel(map, smoothly, clamp(at, vec2f(0.5), size - 0.5) / size, 0.0).r);
}
`;
const shrink = (mapped: boolean) => brightly + (mapped ? reach : "") + `input image: texture;
input cell: vec2f;
${mapped ? "input least: f32;\noutput mass: vec2f;" : ""}
fn draw(at: vec2f) -> vec4f {
  let size = vec2f(textureDimensions(image));
  let start = floor(at) * cell;
  let end = min(start + cell, size);
  var sum = vec4f(0);
  var held = 0.0;
  var lowest = 1e9;
  for (var y = floor(start.y); y < end.y - 1e-3; y += 1.0) {
    for (var x = floor(start.x); x < end.x - 1e-3; x += 1.0) {
      let p = vec2f(x, y);
      let part = min(p + 1.0, end) - max(p, start);
      var weight = part.x * part.y;
      ${mapped ? `let radius = reach(p + 0.5, size);
      lowest = min(lowest, radius);
      weight *= smoothstep(least, 2.0 * least, radius);` : ""}
      sum += weight * swell(textureLoad(image, vec2i(p), 0));
      held += weight;
    }
  }
  let whole = cell.x * cell.y;
  ${mapped ? "mass = vec2f(held / whole, lowest);" : ""}
  return sum / whole;
}`;
const add = (mapped: boolean) => `@group(0) @binding(0) var warm: texture_storage_2d<rg32float, write>;
@group(0) @binding(1) var cold: texture_storage_2d<rg32float, write>;
${mapped ? "@group(0) @binding(2) var sums: texture_storage_2d<r32float, write>;" : ""}
@group(0) @binding(${mapped ? 3 : 2}) var given: texture_2d<f32>;
${mapped ? "@group(0) @binding(4) var weights: texture_2d<f32>;" : ""}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let wide = i32(textureDimensions(given).x);
  if (any(id.xy >= textureDimensions(warm))) { return; }
  let start = i32(id.x / ${block + 1}u) * ${block} - ${border};
  var sum = vec4f(0);
  var total = 0.0;
  for (var x = start; x < start + i32(id.x % ${block + 1}u); x++) {
    let turn = ((x % (2 * wide)) + 2 * wide) % (2 * wide);
    let to = vec2i(min(turn, 2 * wide - 1 - turn), i32(id.y));
    sum += textureLoad(given, to, 0);
    ${mapped ? "total += textureLoad(weights, to, 0).r;" : ""}
  }
  textureStore(warm, id.xy, vec4f(sum.rg, 0, 0));
  textureStore(cold, id.xy, vec4f(sum.ba, 0, 0));
  ${mapped ? "textureStore(sums, id.xy, vec4f(total));" : ""}
}`;
const chord = `input sides: f32;
input left: array<vec2f>;
input right: array<vec2f>;
fn chord(y: f32) -> vec2f {
  if (sides == 0.0) { return vec2f(-1, 1) * sqrt(max(0.0, 1.0 - y * y)); }
  var ends = vec2f(-1, 1);
  for (var i = 0; i < i32(sides); i++) {
    ends = vec2f(max(ends.x, left[i].x + left[i].y * y), min(ends.y, right[i].x + right[i].y * y));
  }
  return vec2f(ends.x, max(ends.x, ends.y));
}
`;
const soften = (mapped: boolean) => (mapped ? reach : "input radius: f32;\n") + chord + `input warm: texture;
input cold: texture;
${mapped ? "input weights: texture;\ninput mass: texture;\ninput span: vec2f;" : ""}
input cell: vec2f;
input grain: vec2f;
input small: vec2f;
input tall: vec2f;
struct Sum { color: vec4f, mass: f32 }
fn sums(x: f32, part: f32, y: f32) -> Sum {
  let to = vec2f(${block + 1}.0 * part + x + 0.5, y) / vec2f(textureDimensions(warm));
  return Sum(vec4f(textureSampleLevel(warm, smoothly, to, 0.0).rg, textureSampleLevel(cold, smoothly, to, 0.0).rg), ${mapped ? "textureSampleLevel(weights, smoothly, to, 0.0).r" : "0.0"});
}
fn between(start: f32, to: f32, y: f32) -> Sum {
  let ends = round(256.0 * vec2f(start, to)) / 256.0 + ${border}.0;
  let parts = floor(ends / ${block}.0);
  let left = ends - ${block}.0 * parts;
  let last = sums(left.y, parts.y, y);
  let first = sums(left.x, parts.x, y);
  var sum = Sum(last.color - first.color, ${mapped ? "last.mass - first.mass" : "ends.y - ends.x"});
  if (parts.y > parts.x) {
    let whole = sums(${block}.0, parts.x, y);
    sum.color += whole.color;
    ${mapped ? "sum.mass += whole.mass;" : ""}
  }
  return sum;
}
fn draw(at: vec2f) -> vec4f {
  let place = at * grain;
  let middle = place / cell;
  var wide = radius;
  ${mapped ? `let here = reach(place, small * cell);
  var held = 0.0;
  var lowest = 1e9;
  for (var i = 0; i < 9; i++) {
    let near = clamp(vec2i(middle) + vec2i(i % 3, i / 3) - 1, vec2i(0), vec2i(small) - 1);
    let c = textureLoad(mass, near, 0);
    held += c.r;
    lowest = min(lowest, c.g);
  }
  if (held == 0.0 || lowest > span.y) { return vec4f(0); }
  wide = here;
  if (here < span.x || here > span.y) {
    wide = 0.0;
    for (var i = 0; i < 9; i++) {
      let near = reach(place + grain * vec2f(vec2i(i % 3, i / 3) - 1), small * cell);
      if (near > span.x && near < span.y) { wide = max(wide, near); }
    }
    if (wide == 0.0) { wide = clamp(here, span.x, span.y); }
  }` : ""}
  let far = clamp(vec2f(wide) / cell, vec2f(0.5), vec2f(${border - 0.5}));
  let low = middle.y + tall.x * far.y;
  let high = middle.y + tall.y * far.y;
  var sum = vec4f(0);
  var total = 0.0;
  for (var y = floor(low); y < high; y += 1.0) {
    let top = max(y, low);
    let end = min(y + 1.0, high);
    let ends = chord((0.5 * (top + end) - middle.y) / far.y) * far.x;
    let row = small.y * (1.0 - abs(1.0 - 2.0 * fract(0.5 * (y + 0.5) / small.y)));
    let part = between(middle.x + ends.x, middle.x + ends.y, row);
    sum += (end - top) * part.color;
    total += (end - top) * part.mass;
  }
  return sum / max(total, 1e-6);
}`;
const even = brightly + "input image: texture;\nfn draw(at: vec2f) -> vec4f { return calm(look(image, at)); }";
const uneven = Array.from({ length: 5 }, (_, count) => "input image: texture;\n" + layers(count) + brightly + reach + `input spans: array<f32>;
fn sharp(at: vec2f, radius: f32) -> vec4f {
  var sum = vec4f(0);
  var total = 0.0;
  for (var y = -${near}.0; y <= ${near}.0; y += 1.0) {
    for (var x = -${near}.0; x <= ${near}.0; x += 1.0) {
      let off = vec2f(x, y);
      var weight = saturate(radius + 0.5 - length(off));
      if (weight == 0.0) { continue; }
      let there = size * (1.0 - abs(1.0 - 2.0 * fract(0.5 * (at + off) / size)));
      if (x != 0.0 || y != 0.0) { weight *= smoothstep(0.25 * radius, 0.5 * radius, reach(there, size)); }
      sum += weight * swell(textureLoad(image, vec2i(there), 0));
      total += weight;
    }
  }
  return sum / total;
}
fn blurred(at: vec2f, radius: f32) -> vec4f {
  var c = vec4f(0);
  if (radius < ${near}.0) { c = sharp(at, radius); }
${Array.from({ length: count }, (_, i) => `  if (radius > spans[${i}]) {
    c = mix(c, look(image${i}, at), saturate(10.0 * (radius / spans[${i}] - 1.0)));
  }
`).join("")}  return c;
}
fn draw(at: vec2f) -> vec4f {
  let radius = reach(at, size);
  var least = radius;
  var most = radius;
  for (var i = 0; i < 9; i++) {
    let near = reach(at + vec2f(vec2i(i % 3, i / 3) - 1), size);
    least = min(least, near);
    most = max(most, near);
  }
  if (most < 1.5 * least + 1.0 || radius == least || radius == most) { return calm(blurred(at, radius)); }
  return calm(mix(blurred(at, least), blurred(at, most), (radius - least) / (most - least)));
}`);

const everywhere = "fn draw(at: vec2f) -> vec4f { return vec4f(1); }";

export const cornersOf = (blades: number) => blades < 3 ? 0 : min(12, floor(blades));
export function iris(blades: number, rotation: number) {
  const sides = cornersOf(blades), start = PI / 2 - rotation * PI / 180, step = 2 * PI / max(1, sides);
  const tips = Array.from({ length: sides }, (_, i) => sin(start + i * step)), ends: [Vector2[], Vector2[]] = [[], []];
  for (let i = 0; i < sides; i++) {
    const [x, y] = [cos, sin].map(of => of(start + (i + 0.5) * step));
    if (abs(x) > 1e-4) ends[+(x > 0)].push([cos(step / 2) / x, -y / x]);
  }
  const [left, right] = ends.map((side, k) => Array.from({ length: 6 }, (_, i): Vector2 => side[i] ?? [2 * k - 1, 0]));
  return { sides: max(...ends.map(list => list.length)), left, right, tall: sides ? [min(...tips), max(...tips)] : [-1, 1] };
}

function layer(image: Picture, map: Picture | null | undefined, radius: number, glare: number, shape: ReturnType<typeof iris>, most: number, least: number) {
  const { width, height } = image.texture, coarse = max(1, 2 * most / rows, width / 7800), fine = max(1, coarse / 2);
  const [small, drawn] = [coarse, fine].map(by => [width, height].map(n => max(1, floor(n / by))));
  const [cell, grain] = [small, drawn].map(size => [width / size[0], height / size[1]]), given = { ...map && { map }, radius, cell };
  const { image: less, mass } = pass(shrink(!!map), { size: small, image, ...given, glare, least: least / 4 });
  const { warm, cold, sums } = compute({ width: (block + 1) * ceil((small[0] + 2 * border) / block), height: small[1], code: add(!!map), images: [less, ...map ? [mass] : []],
    targets: { warm: "rg32f", cold: "rg32f", ...map && { sums: "r32f" } } });
  return pass(soften(!!map), { size: drawn, warm, cold, ...map && { weights: sums, mass }, ...given, grain, small, span: [0.99 * least, 1.12 * most], ...shape }).image;
}

export function lens(image: Picture, radius: number, { map, blades, rotation, highlights }: Optics) {
  foreseePass(() => [everywhere, even, ...uneven, ...[false, true].flatMap(mapped => [shrink(mapped), soften(mapped)])]);
  foresee(() => [false, true].map(add));
  if (!(radius > 0)) return image;
  if (!map && radius <= near) map = pass(everywhere, { size: [1, 1] }).image;
  const glare = 1 - 1 / max(1, highlights), shape = iris(blades, rotation), soft = (most: number, least: number) => layer(image, map, radius, glare, shape, most, least);
  if (!map) return pass(even, { size: pixels(image), image: soft(radius, 0), glare }).image;
  const span = max(1, 2 * radius / rows), count = radius <= near ? 0 : min(4, 1 + ceil(log2(span) / 1.2)), ratio = span ** (1 / max(1, count - 1));
  const ends = [0.9 * near, ...Array.from({ length: count }, (_, i) => i === count - 1 ? radius : rows / 2 * ratio ** i)];
  const softened = Array.from({ length: count }, (_, i) => soft(ends[i + 1], ends[i]));
  return pass(uneven[count], { image, map, ...layered(softened), radius, glare, spans: ends }).image;
}
