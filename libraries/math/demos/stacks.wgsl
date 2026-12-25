name Stacks;
input one: array<f32>;
input two: array<f32>;
input sum: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let ground = 600.0;
  var c = over(sky(p), deep, ground - p.y);
  let wide = 1020 / f32(oneCount);
  let i = min(i32(p.x / wide), oneCount - 1);
  let x = p.x - (f32(i) + 0.5) * wide;
  let first = ground - one[i];
  let second = first - two[i];
  c = over(c, pale, box(vec2f(x, p.y), vec2f(-0.34 * wide, second), vec2f(0.34 * wide, first), 0));
  c = over(c, blue, box(vec2f(x, p.y), vec2f(-0.34 * wide, first), vec2f(0.34 * wide, ground), 0));
  c = over(c, coral, length(vec2f(x, p.y - ground + sum[i] + 0.34 * wide)) - 0.34 * wide);
  return toLight(vec4f(c, 1));
}
