name Cinema;
input image: picture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = ink;
  let light = paint(look(image, (p - vec2f(180, 40)) / vec2f(660, 440) * size));
  c = over(c, navy, wedge(p, vec2f(510, 900), vec2f(1180, 480), vec2f(-160, 480)));
  c = over(c, white, box(p, vec2f(166, 26), vec2f(854, 494), 12));
  c = mix(c, light, edge(box(p, vec2f(180, 40), vec2f(840, 480), 4)));
  for (var row = 0; row < 2; row++) {
    let step = 136.0;
    let i = round((p.x - 68 * f32(row)) / step);
    let q = vec2f(p.x - 68 * f32(row) - i * step, p.y - 90 * f32(row));
    c = over(c, select(blue, coral, row == 1), box(q, vec2f(-60, 590), vec2f(60, 900), 26));
    let gone = (i32(i) + row + 9) % 4 == 0;
    if (!gone) { c = over(c, select(deep, navy, row == 1), min(ball(q, vec2f(0, 556), 38), box(q, vec2f(-12, 580), vec2f(12, 610), 0))); }
  }
  return toLight(vec4f(c, 1));
}
