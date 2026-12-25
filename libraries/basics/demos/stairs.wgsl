name Stairs;
input numbers: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(cream, deep, 600 - p.y);
  let wide = 900 / f32(numbersCount);
  for (var i = 0; i < numbersCount; i++) {
    let x = 60 + (f32(i) + 0.5) * wide;
    let end = i == 0 || i == numbersCount - 1;
    let top = 600 - numbers[i];
    c = over(c, select(pale, blue, end), box(p, vec2f(x - 0.5 * wide, top), vec2f(x + 0.5 * wide + 1, 600), 0));
    c = over(c, select(yellow, coral, end), ball(p, vec2f(x, top - 34), 34));
  }
  return toLight(vec4f(c, 1));
}
