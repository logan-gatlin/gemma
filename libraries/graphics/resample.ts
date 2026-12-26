import type { Numbers, Picture } from "@gemma/core";
import { keysOf } from "@gemma/core/internal.ts";
import { foreseePass, pass } from "./shading.ts";

const { ceil, log2, max, min } = Math;

const kernels = `fn cubic(at: f32) -> f32 {
  let x = abs(at);
  return select(select(0.0, ((2.5 - 0.5 * x) * x - 4.0) * x + 2.0, x < 2.0), (1.5 * x - 2.5) * x * x + 1.0, x < 1.0);
}
fn tent(at: f32) -> f32 { return max(0.0, 1.0 - abs(at)); }
`;
const code = `input image: texture;
input way: vec2f;
input start: f32;
input long: f32;
fn draw(at: vec2f) -> vec4f {
  let away = dot(at, way) - start;
  if (away < 0.0 || away >= long) { return vec4f(0); }
  let whole = i32(dot(vec2f(textureDimensions(image)), way));
  let scale = f32(whole) / long;
  let reach = max(1.0, scale);
  let middle = away * scale;
  let line = vec2i(at * way.yx);
  var sum = vec4f(0);
  var total = 0.0;
  var least = vec4f(1e9);
  var most = vec4f(0);
  let end = min(whole, i32(ceil(middle + 2.0 * reach - 0.5)));
  for (var i = max(0, i32(ceil(middle - 2.0 * reach - 0.5))); i < end; i++) {
    let c = textureLoad(image, line + vec2i(way) * i, 0);
    let far = (f32(i) + 0.5 - middle) / reach;
    let weight = weigh(far);
    sum += weight * c;
    total += weight;
    if (abs(far) < 1.0) {
      least = min(least, c);
      most = max(most, c);
    }
  }
  return clamp(sum / total, least, most);
}`;

type Filter = "cubic" | "tent";
export const resampling = (filter: Filter) => `${kernels}fn weigh(at: f32) -> f32 { return ${filter}(at); }\n${code}`;
export function resample(image: Picture, [width, height]: Numbers, { start = [0, 0], length = [width, height], filter = "cubic" }: { readonly start?: Numbers; readonly length?: Numbers; readonly filter?: Filter } = {}): Picture {
  const shader = resampling(filter);
  const wide = pass(shader, { size: [width, image.texture.height], image, way: [1, 0], start: start[0], long: length[0] }).image;
  return pass(shader, { size: [width, height], image: wide, way: [0, 1], start: start[1], long: length[1] }).image;
}

const held = "return clamp(i, vec2i(0), size - 1);";
const folds = {
  Clear: held, Held: held,
  Repeated: "return (i % size + size) % size;",
  Mirrored: "let k = (i % (2 * size) + 2 * size) % (2 * size); return min(k, 2 * size - 1 - k);",
};
export type Edges = keyof typeof folds;
export const edgeKinds = keysOf(folds);
export const layered = (images: readonly Picture[]) => Object.fromEntries(images.map((image, i) => ["image" + i, image]));
export const layers = (count: number) => Array.from({ length: count }, (_, i) => `input image${i}: texture;\n`).join("");
export const taps = (edges: Edges, names: readonly string[] = ["image"]) => `${kernels}fn fold(i: vec2i, size: vec2i) -> vec2i { ${folds[edges]} }
fn weigh(away: f32, reach: f32) -> f32 { return mix(cubic(away), 0.5 * tent(0.5 * away), reach - 1.0); }
${names.map(tapsOf).join("")}`;
const tapsOf = (name: string, i: number) => `fn taps${i || ""}(place: vec2f, reach: vec2f) -> vec4f {
  let size = vec2i(textureDimensions(${name}));
  let first = floor(place - 0.5);
  let part = place - 0.5 - first;
  var sum = vec4f(0);
  var total = 0.0;
  var least = vec4f(1e9);
  var most = vec4f(0);
  var spots: array<vec2i, 4>;
  var weights: array<vec2f, 4>;
  for (var i = 0; i < 4; i++) {
    let away = part - f32(i - 1);
    spots[i] = fold(vec2i(first) + i - 1, size);
    weights[i] = vec2f(weigh(away.x, reach.x), weigh(away.y, reach.y));
  }
  for (var y = 0; y < 4; y++) {
    for (var x = 0; x < 4; x++) {
      let c = textureLoad(${name}, vec2i(spots[x].x, spots[y].y), 0);
      let weight = weights[x].x * weights[y].y;
      sum += weight * c;
      total += weight;
      if (x % 3 != 0 && y % 3 != 0) {
        least = min(least, c);
        most = max(most, c);
      }
    }
  }
  return clamp(sum / total, least, most);
}
`;

export const scaled = (edges: Edges, count: number) => layers(count) + taps(edges, Array.from({ length: count }, (_, i) => "image" + i)) + `fn scaled(part: vec2f, slopes: vec2f) -> vec4f {
  let steps = slopes * vec2f(textureDimensions(image0));
  switch clamp(i32(ceil(log2(max(max(steps.x, steps.y), 1e-9)))) - 1, 0, ${count - 1}) {
${Array.from({ length: count }, (_, i) => `    ${i === count - 1 ? "default" : `case ${i}`}: {
      let size = vec2f(textureDimensions(image${i}));
      return taps${i || ""}(part * size, clamp(slopes * size, vec2f(1), vec2f(2)));
    }`).join("\n")}
  }
}
`;
const mostCopies = 8;
export const foreseeCopies = (code: (count: number) => string, shape?: Parameters<typeof foreseePass>[1]) => {
  foreseePass(() => [resampling("tent")]);
  foreseePass(() => Array.from({ length: mostCopies }, (_, i) => code(i + 1)), shape);
};
export function copies(image: Picture, steepest: number) {
  const made = [image], count = min(mostCopies, ceil(log2(max(image.texture.width, image.texture.height))), max(1, ceil(log2(steepest))));
  while (made.length < count) {
    const { width, height } = made[made.length - 1].texture;
    made.push(resample(made[made.length - 1], [max(1, ceil(width / 2)), max(1, ceil(height / 2))], { filter: "tent" }));
  }
  return made;
}
