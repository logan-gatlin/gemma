name Flag;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = coral;
  c = over(c, cream, p.x - 340);
  c = over(c, blue, 680 - p.x);
  c = over(c, yellow, ball(p, vec2f(510, 340), 130));
  return toLight(vec4f(c, 1));
}
