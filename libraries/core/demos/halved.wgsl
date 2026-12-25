name Halved;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(cream, yellow, 340 - p.y);
  return toLight(vec4f(over(c, navy, wedge(p, vec2f(480, 330), vec2f(540, 330), vec2f(510, 368))), 1));
}
