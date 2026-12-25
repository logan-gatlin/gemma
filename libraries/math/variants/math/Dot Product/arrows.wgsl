name Arrows;
input one: array<vec2f>;
input two: array<vec2f>;
input same: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let wide = 1020 / f32(oneCount);
  let i = min(i32(p.x / wide), oneCount - 1);
  let hub = vec2f((f32(i) + 0.5) * wide, 270);
  var c = select(cream, peach, i == 1);
  let level = same[i] / 24000;
  c = over(c, navy, box(p, vec2f(hub.x - 0.5 * wide, 555), vec2f(hub.x + 0.5 * wide, 565), 0));
  c = over(c, select(blue, coral, level > 0), box(p, vec2f(hub.x - 70, 560 - max(130 * level, 0)), vec2f(hub.x + 70, 560 - min(130 * level, 0)), 0));
  c = over(c, deep, arrow(p, hub, hub + one[i] * vec2f(1, -1), 22));
  c = over(c, yellow, arrow(p, hub, hub + two[i] * vec2f(1, -1), 22));
  c = over(c, navy, ball(p, hub, 18));
  return toLight(vec4f(c, 1));
}
