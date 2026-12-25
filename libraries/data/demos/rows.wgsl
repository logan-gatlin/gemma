name Rows;
input tint: array<color>;
input large: array<f32>;
input many: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let tall = 680 / f32(tintCount);
  let i = min(i32(p.y / tall), tintCount - 1);
  let y = p.y - (f32(i) + 0.5) * tall;
  let q = vec2f(p.x, y);
  let half = 0.5 * tall;
  let color = displayRGB(tint[i].rgb);
  var c = over(peach, cream, f32(i % 2) - 0.5);
  c = over(c, white, p.x - 480);
  let x = (p.x / 160) - floor(p.x / 160);
  let line = min(half - abs(y), min(abs(p.x - 160), min(abs(p.x - 320), abs(p.x - 480)))) - 3;
  c = over(c, navy, max(line, p.x - 483));
  c = over(c, color, box(q, vec2f(38, -42), vec2f(122, 42), 14));
  c = over(c, blue, box(q, vec2f(240 - 60, 42 - 84 * large[i]), vec2f(240 + 60, 42), 0));
  let count = u32(round(many[i]));
  for (var k = 0u; k < count; k++) {
    let turn = f32(k);
    let spot = vec2f(400 + 26 * (2 * f32(k % 2) - 1), 26 * (2 * f32(k / 2) - 1));
    c = over(c, navy, length(q - spot) - 17);
    c = over(c, color, length(q - vec2f(560 + 128 * turn, 0)) - 62 * large[i]);
  }
  return toLight(vec4f(c, 1));
}
