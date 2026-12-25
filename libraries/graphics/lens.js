import { compute, pass, passes } from "./pass.js";

const { abs, ceil, cos, floor, log2, max, min, PI, round, sin } = Math;
const rows = 24, near = 3, block = 32, border = 16;

const glare = `fn swell(c: vec4f) -> vec4f {
  let m = max(c.r, max(c.g, c.b)) / max(c.a, 1e-5);
  return vec4f(c.rgb / (1.0 - settings.swell * min(m, 1.0)), c.a);
}
fn calm(c: vec4f) -> vec4f {
  let m = max(c.r, max(c.g, c.b)) / max(c.a, 1e-5);
  return vec4f(c.rgb * max(1.0 - settings.swell, 1.0 / (1.0 + settings.swell * m)), c.a);
}
`;
const reach = `fn reach(at: vec2f, size: vec2f) -> f32 {
  return settings.radius * saturate(textureSampleLevel(image1, smoothly, clamp(at, vec2f(0.5), size - 0.5) / size, 0.0).r);
}
`;
const shrink = mapped => glare + (mapped ? reach : "") + `var<private> mass: f32;
var<private> lowest: f32 = 1e9;
fn draw(at: vec2f) -> vec4f {
  let size = vec2f(textureDimensions(image0));
  let start = floor(at) * settings.cell;
  let end = min(start + settings.cell, size);
  var sum = vec4f(0);
  for (var y = floor(start.y); y < end.y - 1e-3; y += 1.0) {
    for (var x = floor(start.x); x < end.x - 1e-3; x += 1.0) {
      let p = vec2f(x, y);
      let part = min(p + 1.0, end) - max(p, start);
      var weight = part.x * part.y;
      ${mapped ? `let radius = reach(p + 0.5, size);
      lowest = min(lowest, radius);
      weight *= smoothstep(settings.least, 2.0 * settings.least, radius);` : ""}
      sum += weight * swell(textureLoad(image0, vec2i(p), 0));
      mass += weight;
    }
  }
  let whole = settings.cell.x * settings.cell.y;
  mass /= whole;
  return sum / whole;
}`;
const add = mapped => `@group(0) @binding(0) var warm: texture_storage_2d<rg32float, write>;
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
const chord = `fn chord(y: f32) -> vec2f {
  if (settings.sides == 0.0) { return vec2f(-1, 1) * sqrt(max(0.0, 1.0 - y * y)); }
  var ends = vec2f(-1, 1);
  for (var i = 0; i < i32(settings.sides); i++) {
    let side = settings.edges[i];
    ends = vec2f(max(ends.x, side.x + side.y * y), min(ends.y, side.z + side.w * y));
  }
  return vec2f(ends.x, max(ends.x, ends.y));
}
`;
const soften = mapped => reach + chord + `struct Sum { color: vec4f, mass: f32 }
fn sums(x: f32, part: f32, y: f32) -> Sum {
  let to = vec2f(${block + 1}.0 * part + x + 0.5, y) / vec2f(textureDimensions(image0));
  return Sum(vec4f(textureSampleLevel(image0, smoothly, to, 0.0).rg, textureSampleLevel(image2, smoothly, to, 0.0).rg), ${mapped ? "textureSampleLevel(image3, smoothly, to, 0.0).r" : "0.0"});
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
  let size = settings.small;
  let place = at * settings.grain;
  let middle = place / settings.cell;
  var radius = settings.radius;
  ${mapped ? `let here = reach(place, size * settings.cell);
  var held = 0.0;
  var lowest = 1e9;
  for (var i = 0; i < 9; i++) {
    let near = clamp(vec2i(middle) + vec2i(i % 3, i / 3) - 1, vec2i(0), vec2i(size) - 1);
    let cell = textureLoad(image4, near, 0);
    held += cell.r;
    lowest = min(lowest, cell.g);
  }
  if (held == 0.0 || lowest > settings.span.y) { return vec4f(0); }
  radius = here;
  if (here < settings.span.x || here > settings.span.y) {
    radius = 0.0;
    for (var i = 0; i < 9; i++) {
      let near = reach(place + settings.grain * vec2f(vec2i(i % 3, i / 3) - 1), size * settings.cell);
      if (near > settings.span.x && near < settings.span.y) { radius = max(radius, near); }
    }
    if (radius == 0.0) { radius = clamp(here, settings.span.x, settings.span.y); }
  }` : ""}
  let far = clamp(vec2f(radius) / settings.cell, vec2f(0.5), vec2f(${border - 0.5}));
  let low = middle.y + settings.tall.x * far.y;
  let high = middle.y + settings.tall.y * far.y;
  var sum = vec4f(0);
  var mass = 0.0;
  for (var y = floor(low); y < high; y += 1.0) {
    let top = max(y, low);
    let end = min(y + 1.0, high);
    let ends = chord((0.5 * (top + end) - middle.y) / far.y) * far.x;
    let row = size.y * (1.0 - abs(1.0 - 2.0 * fract(0.5 * (y + 0.5) / size.y)));
    let part = between(middle.x + ends.x, middle.x + ends.y, row);
    sum += (end - top) * part.color;
    mass += (end - top) * part.mass;
  }
  return sum / max(mass, 1e-6);
}`;
const even = glare + "fn draw(at: vec2f) -> vec4f { return calm(textureSampleLevel(image0, smoothly, at / settings.size, 0.0)); }";
const uneven = Array.from({ length: 5 }, (_, count) => glare + reach + `fn sharp(at: vec2f, radius: f32) -> vec4f {
  var sum = vec4f(0);
  var total = 0.0;
  for (var y = -${near}.0; y <= ${near}.0; y += 1.0) {
    for (var x = -${near}.0; x <= ${near}.0; x += 1.0) {
      let off = vec2f(x, y);
      var weight = saturate(radius + 0.5 - length(off));
      if (weight == 0.0) { continue; }
      let there = settings.size * (1.0 - abs(1.0 - 2.0 * fract(0.5 * (at + off) / settings.size)));
      if (x != 0.0 || y != 0.0) { weight *= smoothstep(0.25 * radius, 0.5 * radius, reach(there, settings.size)); }
      sum += weight * swell(textureLoad(image0, vec2i(there), 0));
      total += weight;
    }
  }
  return sum / total;
}
fn blurred(at: vec2f, radius: f32) -> vec4f {
  var c = vec4f(0);
  if (radius < ${near}.0) { c = sharp(at, radius); }
${Array.from({ length: count }, (_, i) => `  if (radius > settings.spans[${i}].x) {
    c = mix(c, textureSampleLevel(image${i + 2}, smoothly, at / settings.size, 0.0), saturate(10.0 * (radius / settings.spans[${i}].x - 1.0)));
  }
`).join("")}  return c;
}
fn draw(at: vec2f) -> vec4f {
  let radius = reach(at, settings.size);
  var least = radius;
  var most = radius;
  for (var i = 0; i < 9; i++) {
    let near = reach(at + vec2f(vec2i(i % 3, i / 3) - 1), settings.size);
    least = min(least, near);
    most = max(most, near);
  }
  if (most < 1.5 * least + 1.0 || radius == least || radius == most) { return calm(blurred(at, radius)); }
  return calm(mix(blurred(at, least), blurred(at, most), (radius - least) / (most - least)));
}`);

const everywhere = "fn draw(at: vec2f) -> vec4f { return vec4f(1); }";

export function iris(blades, rotation) {
  const sides = blades < 3 ? 0 : min(12, round(blades)), start = PI / 2 - rotation * PI / 180, step = 2 * PI / max(1, sides);
  const tips = Array.from({ length: sides }, (_, i) => sin(start + i * step)), ends = [[], []];
  for (let i = 0; i < sides; i++) {
    const [x, y] = [cos, sin].map(of => of(start + (i + 0.5) * step));
    if (abs(x) > 1e-4) ends[+(x > 0)].push([cos(step / 2) / x, -y / x]);
  }
  const edges = Array.from({ length: 6 }, (_, i) => [...ends[0][i] ?? [-1, 0], ...ends[1][i] ?? [1, 0]]);
  return { sides: max(...ends.map(list => list.length)), edges, tall: sides ? [min(...tips), max(...tips)] : [-1, 1] };
}

function layer(image, map, radius, swell, shape, most, least) {
  const { width, height } = image.texture, coarse = max(1, 2 * most / rows, width / 7800), fine = max(1, coarse / 2);
  const [small, drawn] = [coarse, fine].map(by => [width, height].map(n => max(1, floor(n / by))));
  const [cell, grain] = [small, drawn].map(size => [width / size[0], height / size[1]]), settings = { cell, grain, small, swell, radius, least: least / 4, span: [0.99 * least, 1.12 * most], ...shape };
  const { image: less, mass } = passes({ width: small[0], height: small[1], images: [image, map], code: shrink(map), settings,
    ...map && { also: { mass: { format: "rg32f", value: "vec4f(mass, lowest, 0, 0)" } } } });
  const { warm, cold, sums } = compute({ width: (block + 1) * ceil((small[0] + 2 * border) / block), height: small[1], code: add(map), images: [less, ...map ? [mass] : []],
    targets: { warm: "rg32f", cold: "rg32f", ...map && { sums: "r32f" } } });
  return pass({ width: drawn[0], height: drawn[1], images: [warm, map, cold, ...map ? [sums, mass] : []], code: soften(map), settings });
}

export function lens(image, radius, { map, blades, rotation, highlights }) {
  if (!(radius > 0)) return image;
  if (!map && radius <= near) map = pass({ width: 1, height: 1, code: everywhere });
  const { width, height } = image.texture, size = { width, height }, swell = 1 - 1 / max(1, highlights), shape = iris(blades, rotation);
  const settings = { radius, swell, size: [width, height] }, soft = (most, least) => layer(image, map, radius, swell, shape, most, least);
  if (!map) return pass({ ...size, images: [soft(radius, 0)], code: even, settings });
  const span = max(1, 2 * radius / rows), count = radius <= near ? 0 : min(4, 1 + ceil(log2(span) / 1.2)), ratio = span ** (1 / max(1, count - 1));
  const ends = [0.9 * near, ...Array.from({ length: count }, (_, i) => i === count - 1 ? radius : rows / 2 * ratio ** i)];
  const layers = Array.from({ length: count }, (_, i) => soft(ends[i + 1], ends[i]));
  return pass({ ...size, images: [image, map, ...layers], code: uneven[count], settings: { ...settings, spans: ends.map(end => [end, 0]) } });
}
