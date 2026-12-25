name Air;
input out: bool = false;

fn phone(p: vec2f, at: vec2f) -> vec4f {
  let q = p - at;
  var c = over(navy, cream, box(q, vec2f(-112, -216), vec2f(112, 216), 18));
  for (var i = 0; i < 3; i++) {
    let x = -68 + 68 * f32(i);
    let y = 120 - 220 * fract(0.38 * f32(i) + 0.35);
    c = over(c, pale, pill(q, vec2f(x, -160), vec2f(x, 160), 9));
    c = over(c, coral, ball(q, vec2f(x, y), 28));
  }
  return vec4f(c, edge(box(q, vec2f(-130, -250), vec2f(130, 250), 40)));
}
fn screen(p: vec2f, at: vec2f) -> vec4f {
  let q = p - at;
  let stand = min(box(q, vec2f(-34, 150), vec2f(34, 240), 0), box(q, vec2f(-110, 226), vec2f(110, 256), 12));
  var c = over(navy, cream, box(q, vec2f(-194, -164), vec2f(194, 134), 14));
  c = over(c, coral, ball(q, vec2f(-70, -20), 70));
  c = over(c, blue, max(wedge(q, vec2f(60, -80), vec2f(170, 110), vec2f(-60, 110)), -1e3));
  return vec4f(c, edge(min(box(q, vec2f(-214, -184), vec2f(214, 154), 26), stand)));
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = select(yellow, coral, out);
  let a = phone(p, vec2f(select(180.0, 840, out), 340));
  let b = screen(p, vec2f(select(760.0, 260, out), 330));
  let start = vec2f(select(180.0, 260, out), 340);
  for (var i = 0; i < 3; i++) {
    let r = select(210.0, 285, out) + 62 * f32(i);
    let q = p - start;
    if (abs(q.y) < 0.5 * q.x) { c = over(c, white, abs(length(q) - r) - 14); }
  }
  c = mix(c, b.rgb, b.a);
  c = mix(c, a.rgb, a.a);
  return toLight(vec4f(c, 1));
}
