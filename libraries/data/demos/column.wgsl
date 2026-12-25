name Column;
input tint: array<color>;
input picked: array<f32>;
input many: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = deep;
  let tall = 150.0;
  for (var i = 0; i < pickedCount; i++) {
    let y = 40 + tall * f32(i);
    for (var k = 0; k < 3; k++) {
      let x = 40 + 170 * f32(k);
      c = over(c, select(blue, navy, k == 1), box(p, vec2f(x, y), vec2f(x + 158, y + 138), 14));
    }
    c = over(c, pale, box(p, vec2f(79, y + 29), vec2f(159, y + 109), 14));
    for (var k = 0; k < i32(many[i]); k++) { c = over(c, pale, ball(p, vec2f(433 + 52 * f32(k % 2), y + 43 + 52 * f32(k / 2)), 18)); }
  }
  c = over(c, yellow, arrow(p, vec2f(300, 340), vec2f(640, 340), 34));
  c = over(c, yellow, box(p, vec2f(650, 16), vec2f(990, 664), 36));
  for (var i = 0; i < pickedCount; i++) {
    let y = 40 + tall * f32(i);
    c = over(c, white, box(p, vec2f(674, y), vec2f(966, y + 138), 14));
    c = over(c, coral, box(p, vec2f(694, y + 34), vec2f(694 + 252 * picked[i], y + 104), 0));
  }
  return toLight(vec4f(c, 1));
}
