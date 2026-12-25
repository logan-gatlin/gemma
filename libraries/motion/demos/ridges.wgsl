name Ridges;
input far: array<f32>;
input middle: array<f32>;
input near: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let place = saturate(p.x / 1020) * f32(farCount - 1);
  let i = min(i32(place), farCount - 2);
  let part = place - f32(i);
  let wide = 1020 / f32(farCount - 1);
  let one = vec2f(far[i], far[i + 1]);
  let two = vec2f(middle[i], middle[i + 1]);
  let three = vec2f(near[i], near[i + 1]);
  var c = over(sky(p), coral, length(p - vec2f(664, 232)) - 96);
  c = over(c, pale, (430 - 330 * (mix(one.x, one.y, part) - 0.5) - p.y) / length(vec2f(1, 330 * (one.y - one.x) / wide)));
  c = over(c, blue, (510 - 300 * (mix(two.x, two.y, part) - 0.5) - p.y) / length(vec2f(1, 300 * (two.y - two.x) / wide)));
  c = over(c, navy, (610 - 220 * (mix(three.x, three.y, part) - 0.5) - p.y) / length(vec2f(1, 220 * (three.y - three.x) / wide)));
  return toLight(vec4f(c, 1));
}
