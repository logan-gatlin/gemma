name Tower;
input list: array<f32>;
input soFar: array<f32>;
input total: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(peach, navy, 620 - p.y);
  let wide = 1020 / (f32(listCount) + 2);
  for (var i = 0; i < listCount; i++) {
    let x = 0.35 * wide + f32(i) * wide;
    let top = 620 - soFar[i];
    c = over(c, white, box(p, vec2f(x, top), vec2f(1000 - wide, top + 5), 0));
    c = over(c, select(blue, yellow, i % 2 == 1), box(p, vec2f(x, top), vec2f(x + 0.9 * wide, top + list[i]), 0));
  }
  c = over(c, coral, box(p, vec2f(1000 - 1.35 * wide, 620 - total), vec2f(1000, 620), 0));
  return toLight(vec4f(c, 1));
}
