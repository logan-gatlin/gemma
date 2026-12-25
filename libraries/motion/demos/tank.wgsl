name Tank;
input rate: f32;
input total: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = peach;
  let glass = box(p, vec2f(250, 200), vec2f(770, 640), 40);
  c = over(c, white, glass);
  let top = 610 - 380 * total;
  let ripple = 7 * sin(p.x / 40) * min(rate, 1);
  c = over(c, blue, max(glass + 18, top + ripple - p.y));
  c = over(c, pale, max(abs(p.x - 510) - 40 * rate, max(p.y - top - 60 * rate, 110 - p.y)));
  c = over(c, navy, box(p, vec2f(420, -30), vec2f(600, 80), 20));
  c = over(c, navy, box(p, vec2f(390, 70), vec2f(630, 118), 16));
  return toLight(vec4f(c, 1));
}
