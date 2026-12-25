name Scope;
input left: array<f32>;
input right: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = deep;
  let screen = box(p, vec2f(50, 50), vec2f(970, 630), 60);
  c = over(c, ink, screen);
  c = over(c, navy, max(min(abs(fract((p.x - 50) / 115) - 0.5) * 115 - 55, 0) * -1 - 1.5, screen));
  c = over(c, navy, max(57.5 - abs(fract((p.x - 50) / 115) - 0.5) * 115 - 2, screen));
  c = over(c, navy, max(58 - abs(fract((p.y - 50) / 116) - 0.5) * 116 - 2, screen));
  let step = 920 / f32(leftCount - 1);
  let i = i32((p.x - 50) / step);
  var one = 1e6;
  var two = 1e6;
  for (var k = max(i - 5, 0); k <= min(i + 5, leftCount - 2); k++) {
    let x = 50 + f32(k) * step;
    one = min(one, pill(p, vec2f(x, 340 - 330 * left[k]), vec2f(x + step, 340 - 330 * left[k + 1]), 11));
    two = min(two, pill(p, vec2f(x, 340 - 330 * right[k]), vec2f(x + step, 340 - 330 * right[k + 1]), 8));
  }
  c = over(c, blue, max(two, screen));
  c = over(c, yellow, max(one, screen));
  return toLight(vec4f(c, 1));
}
