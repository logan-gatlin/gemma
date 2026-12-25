name Hill;
input level: array<f32>;
input on: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let step = 1020 / f32(levelCount - 1);
  let i = clamp(i32(p.x / step), 0, levelCount - 2);
  let top = mix(level[i], level[i + 1], fract(p.x / step));
  let slope = length(vec2f(1, 420 * (level[i + 1] - level[i]) / step));
  var c = over(yellow, coral, (520 - 420 * top - p.y) / slope);
  c = over(c, navy, 520 - p.y);
  if (on[i] > 0.5) { c = over(c, cream, abs(p.y - 600) - 34); }
  return toLight(vec4f(c, 1));
}
