name Form;
input tint: color;
input large: f32;
input many: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = coral;
  c = over(c, navy, box(p, vec2f(172, 92), vec2f(872, 652), 40));
  c = over(c, cream, min(box(p, vec2f(150, 70), vec2f(850, 630), 40), box(p, vec2f(150, 24), vec2f(430, 130), 30)));
  for (var i = 0; i < 3; i++) {
    let y = 200 + 150 * f32(i);
    c = over(c, navy, box(p, vec2f(200, y - 22), vec2f(select(380.0, 420, i == 1), y + 22), 22));
    c = over(c, white, box(p, vec2f(460, y - 58), vec2f(800, y + 58), 24));
  }
  c = over(c, paint(tint), ball(p, vec2f(520, 200), 40));
  c = over(c, blue, box(p, vec2f(482, 316), vec2f(482 + 296 * large, 384), 12));
  for (var i = 0; i < i32(many); i++) { c = over(c, navy, ball(p, vec2f(510 + 64 * f32(i), 500), 24)); }
  return toLight(vec4f(c, 1));
}
