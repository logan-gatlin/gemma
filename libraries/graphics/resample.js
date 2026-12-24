import { pass } from "./pass.js";

export const kernels = `fn cubic(at: f32) -> f32 {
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
