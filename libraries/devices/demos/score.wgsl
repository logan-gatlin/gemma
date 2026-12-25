name Score;

fn note(p: vec2f, at: vec2f) -> f32 {
  let q = p - at;
  let a = vec2f(q.x * 0.94 - q.y * 0.34, q.x * 0.34 + q.y * 0.94);
  return min(length(a / vec2f(1.35, 1)) - 33, pill(q, vec2f(40, -6), vec2f(40, -170), 7));
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = cream;
  for (var i = 0; i < 5; i++) { c = over(c, blue, max(abs(p.y - 200 - 66 * f32(i)) - 4, p.x - 660)); }
  c = over(c, navy, note(p, vec2f(90, 464)));
  c = over(c, navy, note(p, vec2f(240, 398)));
  c = over(c, navy, note(p, vec2f(390, 332)));
  c = over(c, coral, note(p, vec2f(550, 266)));
  c = over(c, navy, box(p, vec2f(660, -20), vec2f(1040, 700), 0));
  c = over(c, yellow, arrow(p, vec2f(590, 580), vec2f(730, 580), 26));
  for (var i = 0; i < 8; i++) {
    let y = 30 + 80 * f32(i);
    c = over(c, select(white, coral, i == 3), box(p, vec2f(760, y), vec2f(1040, y + 72), 12));
    if (i % 7 != 2 && i % 7 != 6) { c = over(c, navy, box(p, vec2f(860, y + 52), vec2f(1040, y + 100), 8)); }
  }
  return toLight(vec4f(c, 1));
}
