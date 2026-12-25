name Points;
input cases: array<color>;
input chosen: color;
input index: f32;

fn bend(p: vec2f, a: vec2f, b: vec2f, wide: f32) -> f32 {
  let x = clamp(p.x, a.x, b.x);
  let u = (x - a.x) / (b.x - a.x);
  let s = u * u * (3 - 2 * u);
  let slope = 6 * u * (1 - u) * (b.y - a.y) / (b.x - a.x);
  return max(abs(p.y - mix(a.y, b.y, s)) / length(vec2f(1, slope)) - wide, p.x - b.x);
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = cream;
  let gap = 180.0;
  for (var i = 0; i < casesCount; i++) {
    let y = 340 + gap * (f32(i) - 0.5 * f32(casesCount - 1));
    let on = i == i32(index);
    let tone = paint(cases[i]);
    if (on) { c = over(c, paint(chosen), bend(p, vec2f(320, y), vec2f(640, 340), 34)); }
    c = over(c, tone, box(p, vec2f(-9, y - 34), vec2f(select(290.0, 330, on), y + 34), 0));
    if (!on) { c = over(c, navy, box(p, vec2f(290, y - 60), vec2f(314, y + 60), 10)); }
  }
  c = over(c, paint(chosen), box(p, vec2f(630, 306), vec2f(1029, 374), 0));
  c = over(c, navy, ball(p, vec2f(700, 340), 74));
  c = over(c, paint(chosen), ball(p, vec2f(700, 340), 50));
  return toLight(vec4f(c, 1));
}
