name Cards;
input now: color;
input before: color;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = cream;
  c = over(c, peach, box(p, vec2f(140, 80), vec2f(560, 500), 60));
  c = over(c, paint(before), box(p, vec2f(150, 90), vec2f(550, 490), 60));
  c = over(c, cream, box(p, vec2f(396, 166), vec2f(884, 654), 80));
  c = over(c, paint(now), box(p, vec2f(420, 190), vec2f(860, 630), 60));
  return toLight(vec4f(c, 1));
}
