name Passed;
input before: array<f32>;
input after: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = peach;
  let wide = 1020 / f32(beforeCount);
  let i = min(i32(p.x / wide), beforeCount - 1);
  let x = (f32(i) + 0.5) * wide;
  let tall = vec2f(before[i], after[i]) * 580;
  c = over(c, cream, max(abs(p.x - x) - 0.4 * wide, 640 - tall.x - p.y));
  c = over(c, coral, max(abs(p.x - x) - 0.4 * wide, 640 - tall.y - p.y));
  c = over(c, navy, 640 - p.y);
  return toLight(vec4f(c, 1));
}
