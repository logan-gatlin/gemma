name Calendar;
input day: f32;
input month: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = blue;
  c = over(c, deep, box(p, vec2f(262, 82), vec2f(782, 652), 44));
  c = over(c, white, box(p, vec2f(240, 60), vec2f(760, 630), 44));
  c = over(c, coral, max(box(p, vec2f(240, 60), vec2f(760, 630), 44), p.y - 200));
  for (var i = 0; i < 2; i++) { c = over(c, navy, pill(p, vec2f(370 + 260 * f32(i), 30), vec2f(370 + 260 * f32(i), 96), 15)); }
  for (var i = 0; i < 12; i++) {
    let spot = vec2f(296 + 37.1 * f32(i), 152);
    c = over(c, select(mix(coral, navy, 0.25), white, i == i32(month) - 1), ball(p, spot, select(9.0, 16, i == i32(month) - 1)));
  }
  return toLight(vec4f(c, 1));
}
