name Rider;
input image: texture;
input position: vec2f;
input tangent: vec2f;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = toScreen(look(image, at)).rgb;
  let x = normalize(tangent * vec2f(1, -1));
  let spot = vec2f(510 + position.x, 340 - position.y);
  let q = vec2f(dot(p - spot, x), dot(p - spot, vec2f(-x.y, x.x)));
  c = over(c, navy, wedge(q, vec2f(86, 0), vec2f(-64, 62), vec2f(-64, -62)) - 22);
  c = over(c, coral, wedge(q, vec2f(86, 0), vec2f(-64, 62), vec2f(-64, -62)) - 8);
  c = over(c, white, ball(q, vec2f(-16, 0), 20));
  return toLight(vec4f(c, 1));
}
