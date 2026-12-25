name Glasses;
input progress: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let wide = 1020 / f32(progressCount);
  let i = min(i32(p.x / wide), progressCount - 1);
  let x = (f32(i) + 0.5) * wide;
  var c = over(peach, navy, 600 - p.y);
  let glass = box(p, vec2f(x - 0.36 * wide, 80), vec2f(x + 0.36 * wide, 600), 30);
  c = over(c, white, glass);
  c = over(c, select(blue, coral, progress[i] > 0.99), max(glass + 14, 586 - 492 * progress[i] - p.y));
  for (var k = 1; k < 4; k++) { c = over(c, navy, box(p, vec2f(x - 0.36 * wide, 83 + 123 * f32(k)), vec2f(x - 0.18 * wide, 95 + 123 * f32(k)), 0)); }
  return toLight(vec4f(c, 1));
}
