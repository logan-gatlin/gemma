name Tally;
input total: f32;
input lit: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(cream, navy, p.x - 300);
  c = over(c, mix(deep, coral, lit), ball(p, vec2f(150, 340), 92));
  if (lit > 0.5) { c = over(c, coral, ring(p, vec2f(150, 340), 118, 12)); }
  for (var i = 0; i < i32(round(total)); i++) {
    let row = f32(i / 5);
    let y = 190 + 300 * row;
    let k = f32(i % 5);
    if (i % 5 < 4) { c = over(c, navy, pill(p, vec2f(440 + 130 * k, y - 95), vec2f(440 + 130 * k, y + 95), 17)); }
    else { c = over(c, coral, pill(p, vec2f(370, y + 70), vec2f(900, y - 70), 17)); }
  }
  return toLight(vec4f(c, 1));
}
