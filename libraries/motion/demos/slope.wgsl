name Slope;
input curve: array<f32>;
input progress: f32;
input value: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let step = 720 / f32(curveCount - 1);
  let i = clamp(i32((p.x - 60) / step), 0, curveCount - 2);
  var c = over(white, pale, p.x - 840 + 1020 * f32(p.x < 840));
  c = over(cream, deep, 840 - p.x);
  let spot = vec2f(60 + 720 * progress, 580 - 480 * value);
  if (p.x < 830) { c = over(c, peach, min(abs(p.x - spot.x), 1e3) - 5); }
  var far = 1e6;
  for (var k = max(i - 6, 0); k <= min(i + 6, curveCount - 2); k++) {
    far = min(far, pill(p, vec2f(60 + f32(k) * step, 580 - 480 * curve[k]), vec2f(60 + f32(k + 1) * step, 580 - 480 * curve[k + 1]), 11));
  }
  c = over(c, navy, far);
  c = over(c, coral, ball(p, spot, 36));
  c = over(c, yellow, box(p, vec2f(870, spot.y), vec2f(990, 680), 0));
  c = over(c, coral, ball(p, vec2f(930, spot.y - 50), 50));
  return toLight(vec4f(c, 1));
}
