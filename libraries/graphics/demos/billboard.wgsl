name Billboard;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = peach;
  c = over(c, yellow, ball(p, vec2f(860, 120), 70));
  c = over(c, deep, 610 - p.y);
  c = over(c, navy, min(pill(p, vec2f(300, 400), vec2f(300, 640), 16), pill(p, vec2f(700, 400), vec2f(700, 640), 16)));
  c = over(c, navy, min(wedge(p, vec2f(120, 40), vec2f(910, 170), vec2f(120, 560)), wedge(p, vec2f(910, 170), vec2f(910, 480), vec2f(120, 560))) - 22);
  return toLight(vec4f(c, 1));
}
