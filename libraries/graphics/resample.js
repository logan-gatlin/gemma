import { clamp } from "@gemma/core";
import { pass } from "./pass.js";

const { ceil, log2, max, min } = Math;

export const widest = 8192;
export const pixels = size => size && (size.texture ? [size.texture.width, size.texture.height] : size.map(n => clamp(Math.round(n), 1, widest)));

const kernels = `fn cubic(at: f32) -> f32 {
  let x = abs(at);
  return select(select(0.0, ((2.5 - 0.5 * x) * x - 4.0) * x + 2.0, x < 2.0), (1.5 * x - 2.5) * x * x + 1.0, x < 1.0);
}
fn tent(at: f32) -> f32 { return max(0.0, 1.0 - abs(at)); }
`;
const code = `fn draw(at: vec2f) -> vec4f {
  let away = dot(at, settings.way) - settings.start;
  if (away < 0.0 || away >= settings.length) { return vec4f(0); }
  let size = i32(dot(vec2f(textureDimensions(image0)), settings.way));
  let scale = f32(size) / settings.length;
  let reach = max(1.0, scale);
  let middle = away * scale;
  let line = vec2i(at * settings.way.yx);
  var sum = vec4f(0);
  var total = 0.0;
  var least = vec4f(1e9);
  var most = vec4f(0);
  let end = min(size, i32(ceil(middle + 2.0 * reach - 0.5)));
  for (var i = max(0, i32(ceil(middle - 2.0 * reach - 0.5))); i < end; i++) {
    let c = textureLoad(image0, line + vec2i(settings.way) * i, 0);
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

export function resample(image, [width, height], { start = [0, 0], length = [width, height], filter = "cubic" } = {}) {
  const shader = `${kernels}fn weigh(at: f32) -> f32 { return ${filter}(at); }\n${code}`;
  const wide = pass({ width, height: image.texture.height, images: [image], code: shader, settings: { way: [1, 0], start: start[0], length: length[0] } });
  return pass({ width, height, images: [wide], code: shader, settings: { way: [0, 1], start: start[1], length: length[1] } });
}

const held = "return clamp(i, vec2i(0), size - 1);";
const folds = {
  Clear: held, Held: held,
  Repeated: "return (i % size + size) % size;",
  Mirrored: "let k = (i % (2 * size) + 2 * size) % (2 * size); return min(k, 2 * size - 1 - k);",
};
export const edgeKinds = Object.keys(folds);
export const taps = (edges, images = 1) => `${kernels}fn fold(i: vec2i, size: vec2i) -> vec2i { ${folds[edges]} }
fn weigh(away: f32, reach: f32) -> f32 { return mix(cubic(away), 0.5 * tent(0.5 * away), reach - 1.0); }
${Array.from({ length: images }, (_, i) => tapsOf(i)).join("")}`;
const tapsOf = i => `fn taps${i || ""}(place: vec2f, reach: vec2f) -> vec4f {
  let size = vec2i(textureDimensions(image${i}));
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
      let c = textureLoad(image${i}, vec2i(spots[x].x, spots[y].y), 0);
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

export const scaled = (edges, count) => taps(edges, count) + `fn scaled(part: vec2f, slopes: vec2f) -> vec4f {
  let steps = slopes * vec2f(textureDimensions(image0));
  switch clamp(i32(ceil(log2(max(max(steps.x, steps.y), 1e-9)))) - 1, 0, ${count - 1}) {
${Array.from({ length: count }, (_, i) => `    ${i === count - 1 ? "default" : `case ${i}`}: {
      let size = vec2f(textureDimensions(image${i}));
      return taps${i || ""}(part * size, clamp(slopes * size, vec2f(1), vec2f(2)));
    }`).join("\n")}
  }
}
`;
export function copies(image, steepest) {
  const made = [image], count = min(8, ceil(log2(max(image.texture.width, image.texture.height))), max(1, ceil(log2(steepest))));
  while (made.length < count) {
    const { width, height } = made.at(-1).texture;
    made.push(resample(made.at(-1), [max(1, ceil(width / 2)), max(1, ceil(height / 2))], { filter: "tent" }));
  }
  return made;
}
