name Pillars;
input progress: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(yellow, navy, 610 - p.y);
  let wide = 1020 / f32(progressCount);
  let i = min(i32(p.x / wide), progressCount - 1);
  let s = progress[i];
  let x = (f32(i) + 0.5) * wide;
  let y = 610 - 500 * s * s * (3 - 2 * s);
  c = over(c, white, max(pill(p, vec2f(x, y), vec2f(x, 700), 0.34 * wide), p.y - 610));
  c = over(c, coral, max(ball(p, vec2f(x, y), 0.34 * wide), p.y - 610));
  return toLight(vec4f(c, 1));
}
