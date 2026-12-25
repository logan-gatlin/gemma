name Stick;
input image: picture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = blue;
  c = over(c, navy, pill(p, vec2f(510, 340), vec2f(510, 720), 14));
  let light = look(image, at);
  c = toScreen(toLight(vec4f(c, 1)) * (1 - light.a) + light).rgb;
  c = over(c, navy, ball(p, vec2f(510, 340), 26));
  return toLight(vec4f(c, 1));
}
