name Head;
input left: f32;
input right: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = cream;
  let q = p - vec2f(510, 370);
  for (var i = 0; i < 4; i++) {
    let r = 190 + 64 * f32(i);
    let loud = select(right, left, q.x < 0);
    if (f32(i) < 4.4 * loud - 0.2 && abs(q.y) < 0.62 * abs(q.x)) { c = over(c, coral, abs(length(q - vec2f(sign(q.x) * 40, 0)) - r) - 15); }
  }
  c = over(c, navy, max(ring(q, vec2f(0, -30), 172, 34), q.y + 10));
  c = over(c, yellow, max(length(q / vec2f(0.86, 1.05)) - 140, -9e3));
  c = over(c, navy, min(box(q, vec2f(-190, -70), vec2f(-112, 80), 34), box(q, vec2f(112, -70), vec2f(190, 80), 34)));
  c = over(c, navy, min(ball(q, vec2f(-44, -16), 12), ball(q, vec2f(44, -16), 12)));
  c = over(c, navy, max(ring(q, vec2f(0, 28), 52, 13), 50 - q.y));
  return toLight(vec4f(c, 1));
}
