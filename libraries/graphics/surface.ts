import type { Picture, Vector2 } from "@gemma/core";
import { fold } from "./blur.ts";
import { pass, shaded, type Shading } from "./shading.ts";

const { ceil, exp, floor, log2, max, min, round, sqrt } = Math;
const near = 2.5;
const toned = "fn draw(at: vec2f) -> vec4f { let c = textureLoad(image, vec2i(at), 0); return vec4f(saturate(displayRGB(c.rgb / max(c.a, 1e-5))), c.a); }";
const alike = `fn alike(away: vec3f) -> vec3f { return saturate(1.0 - abs(away) / edge); }
`;
const direct = fold + alike + `fn draw(at: vec2f) -> vec4f {
  whole = size;
  let here = textureLoad(image, vec2i(at), 0);
  if (here.a == 0.0) { return here; }
  let tone = textureLoad(tones, vec2i(at), 0).rgb;
  let reach = ceil(1.4 * radius);
  var sum = vec3f(0);
  var total = vec3f(1e-6);
  for (var y = -reach; y <= reach; y += 1.0) {
    for (var x = -reach; x <= reach; x += 1.0) {
      let to = vec2i(whole * fold(at + vec2f(x, y)));
      let c = textureLoad(image, to, 0);
      let weight = exp(-2.0 * (x * x + y * y) / (radius * radius)) * alike(textureLoad(tones, to, 0).rgb - tone);
      sum += weight * c.rgb;
      total += weight * c.a;
    }
  }
  return vec4f(sum / total * here.a, here.a);
}`;
const sort = alike + `var<private> mass: vec3f;
fn draw(at: vec2f) -> vec4f {
  let size = vec2f(textureDimensions(image));
  let tile = floor(at / small);
  let tone = (tile.x + tile.y * tiles.x) / (count - 1.0);
  if (tone > 1.001) { return vec4f(0); }
  let place = floor(at - tile * small);
  let start = vec2i(floor(place / small * size));
  let end = max(start + 1, vec2i(floor((place + 1.0) / small * size)));
  var sum = vec3f(0);
  for (var y = start.y; y < end.y; y++) {
    for (var x = start.x; x < end.x; x++) {
      let c = textureLoad(image, vec2i(x, y), 0);
      let weight = alike(textureLoad(tones, vec2i(x, y), 0).rgb - tone);
      sum += weight * c.rgb;
      mass += weight * c.a;
    }
  }
  let every = f32((end.x - start.x) * (end.y - start.y));
  mass /= every;
  return vec4f(sum / every, 1);
}`;
const shrink = `var<private> mass: vec3f;
fn draw(at: vec2f) -> vec4f {
  var sum = vec3f(0);
  for (var i = 0; i < i32(by * by); i++) {
    let to = vec2i(floor(at) * by) + vec2i(i % i32(by), i / i32(by));
    sum += textureLoad(sums, to, 0).rgb;
    mass += textureLoad(masses, to, 0).rgb;
  }
  mass /= by * by;
  return vec4f(sum / (by * by), 1);
}`;
const soften = fold + `var<private> mass: vec3f;
fn draw(at: vec2f) -> vec4f {
  whole = small;
  let corner = floor(at / whole) * whole;
  let middle = at - corner;
  let atlas = whole * tiles;
  var sum = vec3f(0);
  for (var i = 0; i < tapsCount; i++) {
    let tap = taps[i];
    for (var side = -1.0; side < 2.0; side += 2.0) {
      let to = (corner + clamp(whole * fold(middle + side * tap.x * way), vec2f(0.5), whole - 0.5)) / atlas;
      sum += tap.y * textureSampleLevel(sums, smoothly, to, 0.0).rgb;
      mass += tap.y * textureSampleLevel(masses, smoothly, to, 0.0).rgb;
    }
  }
  return vec4f(sum, 1);
}`;
const finish =  `fn part(tone: f32, at: vec2f, channel: i32) -> f32 {
  let place = clamp(at, vec2f(0.5), small - 0.5);
  let atlas = small * tiles;
  let layer = tone * (count - 1.0);
  let first = min(floor(layer), count - 2.0);
  var both = vec2f(0);
  for (var i = 0.0; i < 2.0; i += 1.0) {
    let tile = vec2f((first + i) % tiles.x, floor((first + i) / tiles.x));
    let to = (tile * small + place) / atlas;
    let sum = textureSampleLevel(sums, smoothly, to, 0.0)[channel];
    let mass = textureSampleLevel(masses, smoothly, to, 0.0)[channel];
    let weight = select(1.0 - layer + first, layer - first, i > 0.0);
    if (mass > 1e-6) { both += weight * vec2f(sum / mass, 1); }
  }
  return both.x / max(both.y, 1e-6);
}
fn draw(at: vec2f) -> vec4f {
  let here = textureLoad(image, vec2i(at), 0);
  if (here.a == 0.0) { return here; }
  let tone = textureLoad(tones, vec2i(at), 0).rgb;
  let place = at / size * small;
  return vec4f(vec3f(part(tone.r, place, 0), part(tone.g, place, 1), part(tone.b, place, 2)) * here.a, here.a);
}`;

function tapsOf(spread: number) {
  const weights = Array.from({ length: 2 * ceil(1.5 * spread) + 2 }, (_, i) => exp(-0.5 * (i / spread) ** 2) * (i ? 1 : 0.5));
  const taps = Array.from({ length: min(16, weights.length / 2) }, (_, i): Vector2 => {
    const [a, b] = weights.slice(2 * i), sum = a + b;
    return [2 * i + b / max(sum, 1e-30), sum];
  });
  const all = 2 * taps.reduce((sum, [, weight]) => sum + weight, 0);
  return taps.map(([at, weight]) => [at, weight / all]).filter(([, weight]) => weight);
}

export function surface(image: Picture, radius: number, edge: number) {
  if (!(radius > 0) || !(edge > 0)) return image;
  const { width, height } = image.texture, tones = pass({ size: image, inputs: { image }, code: toned });
  if (radius <= near) return pass({ size: image, inputs: { image, tones, radius, edge: 2.5 * edge }, code: direct });
  const count = min(32, max(6, ceil(1 / edge) + 1)), apart = 1 / (count - 1), longest = max(width, height), wide = min(radius, 2 * longest);
  const by = max(2, wide / 6, (sqrt(count) + 2) * longest / 8192), small = [width, height].map(n => max(2, round(n / by)));
  const across = ceil(sqrt(count * small[1] / small[0])), tiles = [across, ceil(count / across)], also = { mass: { format: "rgba16f", value: "vec4f(mass, 1)" } } as const;
  const steps = floor(log2(max(1, min(by / 2, 8192 / max(small[0] * tiles[0], small[1] * tiles[1])))));
  const draw = (by: number, code: string, inputs: Shading["inputs"]) => shaded({ size: small.map((n, i) => by * n * tiles[i]), inputs, code, also });
  let left = steps, { image: sums, mass: masses } = draw(2 ** steps, sort, { image, tones, small: small.map(n => 2 ** steps * n), tiles, count, edge: sqrt(max(apart * apart, 6.25 * edge * edge - apart * apart)) });
  while (left > 0) {
    const by = min(2, left);
    left -= by;
    ({ image: sums, mass: masses } = draw(2 ** left, shrink, { sums, masses, by: 2 ** by }));
  }
  for (const way of [[1, 0], [0, 1]]) {
    const cell = way[0] ? width / small[0] : height / small[1], taps = tapsOf(sqrt(max(cell * cell / 16, (wide * wide - cell * cell) / 4)) / cell);
    ({ image: sums, mass: masses } = draw(1, soften, { sums, masses, small, tiles, way, taps }));
  }
  return pass({ size: image, inputs: { image, sums, masses, tones, small, tiles, count }, code: finish });
}
