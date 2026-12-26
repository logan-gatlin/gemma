name Mountain;
input image: texture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(ink, navy, 200 - p.y);
  c = over(c, deep, wedge(p, vec2f(150, 380), vec2f(420, 660), vec2f(-160, 660)));
  c = over(c, deep, wedge(p, vec2f(890, 340), vec2f(1240, 660), vec2f(590, 660)));
  let shown = look(image, at);
  let lit = toLight(vec4f(c, 1)) * (1 - shown.a) + shown;
  let body = max(wedge(p, vec2f(510, 330), vec2f(870, 640), vec2f(150, 640)), 400 - p.y);
  let front = toLight(vec4f(over(blue, ink, 610 - p.y), 1));
  return mix(lit, front, edge(min(body, 610 - p.y)));
}
