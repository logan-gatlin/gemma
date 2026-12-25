name School;
input kinds: array<f32>;
input found: f32;

fn fish(p: vec2f, at: vec2f, r: f32) -> f32 {
  let q = p - at;
  let body = length(q / vec2f(1.5, 1)) - r;
  return min(body, wedge(q, vec2f(1.1 * r, 0), vec2f(2.2 * r, -0.85 * r), vec2f(2.2 * r, 0.85 * r)));
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(deep, navy, 420 - p.y);
  for (var i = 0; i < kindsCount; i++) {
    let spot = vec2f(130 + 180 * f32(i % 5) + 40 * f32(i / 5 % 2), 130 + 140 * f32(i / 5));
    if (i == i32(found)) {
      c = over(c, cream, ball(p, spot + vec2f(8, 0), 100));
      c = over(c, yellow, ring(p, spot + vec2f(8, 0), 100, 20));
    }
    c = over(c, select(pale, coral, kinds[i] > 0.5), fish(p, spot, 34));
    c = over(c, navy, ball(p, spot - vec2f(28, 6), 6));
  }
  return toLight(vec4f(c, 1));
}
