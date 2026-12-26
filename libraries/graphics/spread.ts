import type { Picture, Vector2 } from "@gemma/core";
import { keysOf } from "@gemma/core/internal.ts";
import { widest } from "./pass.ts";
import { layered, layers } from "./resample.ts";
import { foreseePass, pass } from "./shading.ts";

const { abs, atan2, ceil, floor, hypot, max, min, PI, sqrt } = Math;
const load = "textureLoad(image, clamp(vec2i(at) + vec2i(way), vec2i(0), vec2i(size) - 1), 0)";
const rim = (best: string) => `input image: texture;
input radius: f32;
fn draw(at: vec2f) -> vec4f {
  let long = i32(ceil(radius));
  var most = vec4f(0);
  var best = textureLoad(image, vec2i(at), 0);
  for (var turn = 0; turn < 2; turn++) {
    for (var y = -long; y <= long; y++) {
      for (var x = -long; x <= long; x++) {
        let way = vec2f(f32(x), f32(y));
        let past = max(0.0, length(way) - radius);
        if (past >= 1.0) { continue; }
        let c = ${load};
        if (turn == 0) { most = max(most, c); } else { best = ${best}; }
      }
    }
  }
  return best;
}`;
const wide = (best: string) => `input image: texture;
input ways: array<vec2f>;
fn draw(at: vec2f) -> vec4f {
  var best = textureLoad(image, vec2i(at), 0);
  for (var i = 0; i < waysCount; i++) {
    let way = ways[i];
    best = ${best}(best, ${load});
  }
  return best;
}`;

const reach = `input image: texture;
input pad: f32;
input far: f32;
fn draw(at: vec2f) -> vec4f {
  let last = vec2i(textureDimensions(image)) - 1;
  let here = vec2i(at) - vec2i(i32(pad), 0);
  return BEST(textureLoad(image, clamp(here, vec2i(0), last), 0), textureLoad(image, clamp(here + vec2i(i32(far), 0), vec2i(0), last), 0));
}`;
const rows = (best: string, count: number) => layers(count + 1) + `input ranges: array<vec2f>;
input square: f32;
input pad: f32;
fn draw(at: vec2f) -> vec4f {
  let here = vec2i(at);
  let bottom = i32(textureDimensions(image0).y) - 1;
  let left = i32(pad);
  var best = textureLoad(image0, here, 0);
${Array.from({ length: count }, (_, i) => `  for (var down = i32(ranges[${i}].x); down < i32(ranges[${i}].y); down++) {
    let wide = i32(sqrt(square - f32(down * down)));
    for (var side = -1; side < 2; side += 2) {
      let y = clamp(here.y + side * down, 0, bottom);
      best = ${best}(best, ${best}(textureLoad(image${i + 1}, vec2i(here.x + left - wide, y), 0), textureLoad(image${i + 1}, vec2i(here.x + left + wide + 1 - ${2 << i}, y), 0)));
    }
  }`).join("\n")}
  return best;
}`;

const reaching = (best: string) => reach.replace("BEST", best), rims = { max: "max(best, c - past * most)", min: "min(best, c + past * most)" };
const squareOf = (radius: number) => radius * radius + 2 * plump * radius, stepsIn = (reach: number) => floor(Math.log2(2 * reach + 1));
function disc(image: Picture, radius: number, best: string) {
  const { width, height } = image.texture, square = squareOf(radius), pad = min(radius + 1, max(0, widest() - width)), images = [image], ranges: Vector2[] = [];
  const wide = (down: number) => floor(sqrt(square - down * down)), last = stepsIn(wide(0));
  for (let i = 1; i <= last; i++) {
    images.push(pass(reaching(best), { size: [width + pad, height], image: images[i - 1], pad: i > 1 ? 0 : pad, far: 2 ** (i - 1) }).image);
    const fits = Array.from({ length: radius + 1 }, (_, down) => down).filter(down => stepsIn(wide(down)) === i);
    ranges.push(fits.length ? [fits[0], fits[fits.length - 1] + 1] : [0, 0]);
  }
  return pass(rows(best, last), { ...layered(images), ranges, square, pad }).image;
}

interface Ring { readonly radius: number; readonly ways: readonly Vector2[] }
const share = 0.5, growth = 1.35, largest = 64, plump = 0.2, rings: (Ring & { readonly slack: number })[] = [];
function around(radius: number, off: number, dip: number): Ring | null {
  const spots: { readonly way: Vector2; readonly angle: number }[] = [], step = sqrt(8 * dip * (1 - share) / share ** 2 / radius), ways: Vector2[] = [];
  for (let x = -ceil(radius); x <= radius; x++) for (const y of [0, 1].map(n => n + floor(sqrt(max(0, radius * radius - x * x)))))
    if (abs(hypot(x, y) - radius) <= off) for (const [a, b] of [[x, y], [x, -y], [y, x], [-y, x]]) spots.push({ way: [a, b], angle: atan2(b, a) });
  spots.sort((a, b) => a.angle - b.angle);
  for (let i = 0, last = spots[0]?.angle - step / 2; last < PI - step;) {
    let next;
    for (; spots[i]?.angle <= last + step; i++) next = spots[i];
    if (!next || next.angle <= last) return null;
    ways.push(next.way);
    last = next.angle;
  }
  return ways.length ? { radius, ways } : null;
}
function ringOf(i: number): Ring & { readonly slack: number } {
  if (rings[i]) return rings[i];
  const middle = 24 * growth ** i, tries = 40;
  for (const slack of [0.05, 0.08, 0.12, 0.17, 0.25, 0.4, 1]) for (let k = 0; k <= tries; k++) {
    const ring = around(sqrt(ceil((middle * (0.9 + 0.2 * k / tries)) ** 2)), 0.4 * slack, 0.6 * slack);
    if (ring) return rings[i] = { ...ring, slack };
  }
  throw RangeError(`No ring is ${middle} px wide`);
}

export function spread(image: Picture, amount: number) {
  foreseePass(() => keysOf(rims).flatMap(best => [rim(rims[best]), wide(best), reaching(best), ...Array.from({ length: stepsIn(floor(sqrt(squareOf(largest)))) }, (_, i) => rows(best, i + 1))]));
  if (!amount) return image;
  const { width, height } = image.texture, wider = amount > 0, best = wider ? "max" : "min", steps: (readonly Vector2[])[] = [];
  let radius = min(abs(amount), 2 * max(width, height)), result = image;
  for (let i = ceil(max(0, Math.log(radius / 48) / Math.log(growth))); i >= 0; i--) while (radius > largest && ringOf(i).radius <= share * radius) {
    steps.push(ringOf(i).ways);
    radius -= ringOf(i).radius - 0.3 * ringOf(i).slack;
  }
  const whole = radius < 7 ? 0 : floor(radius - 1);
  result = pass(rim(rims[best]), { image, radius: radius - whole }).image;
  if (whole) result = disc(result, whole, best);
  for (const ways of steps) result = pass(wide(best), { image: result, ways }).image;
  return result;
}
