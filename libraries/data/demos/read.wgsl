name Read;
input values: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(navy, yellow, 230 - p.y);
  let wide = 960 / f32(valuesCount);
  for (var i = 0; i < valuesCount; i++) {
    let x = 30 + (f32(i) + 0.5) * wide;
    c = over(c, select(coral, blue, i % 2 == 1), box(p, vec2f(x - 0.4 * wide, 680 - 80 * values[i]), vec2f(x + 0.4 * wide, 700), 0));
  }
  return toLight(vec4f(c, 1));
}
