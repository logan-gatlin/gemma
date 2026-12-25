name Sieve;
input list: array<color>;
input keep: array<f32>;
input kept: array<color>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = pale;
  c = over(c, white, 330 - p.y);
  let step = 1000 / f32(listCount);
  c = over(c, navy, box(p, vec2f(-9, 330), vec2f(1029, 366), 0));
  for (var i = 0; i < listCount; i++) {
    let x = 10 + (f32(i) + 0.5) * step;
    if (keep[i] > 0.5) { c = over(c, white, box(p, vec2f(x - 0.42 * step, 330), vec2f(x + 0.42 * step, 370), 0)); }
    c = over(c, select(blue, paint(list[i]), keep[i] > 0.5), ball(p, vec2f(x, select(276.0, 170, keep[i] > 0.5)), 50));
  }
  for (var i = 0; i < keptCount; i++) {
    c = over(c, paint(kept[i]), ball(p, vec2f(510 + (f32(i) - 0.5 * f32(keptCount - 1)) * 150, 540), 66));
  }
  return toLight(vec4f(c, 1));
}
