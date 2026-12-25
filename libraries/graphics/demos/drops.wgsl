name Drops;
input one: color;
input two: color;
input mixed: color;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = cream;
  let a = ball(p, vec2f(355, 340), 270);
  let b = ball(p, vec2f(665, 340), 270);
  c = over(c, paint(one), a);
  c = over(c, paint(two), b);
  c = over(c, paint(mixed), max(a, b));
  return toLight(vec4f(c, 1));
}
