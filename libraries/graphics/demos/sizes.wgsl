name Sizes;
input wide: texture;
input tall: texture;
input small: texture;

fn put(c: vec3f, p: vec2f, middle: vec2f, own: vec2f, light: vec4f) -> vec3f {
  return mix(over(c, white, box(p, middle - 0.5 * own - 10, middle + 0.5 * own + 10, 6)), paint(light), edge(box(p, middle - 0.5 * own, middle + 0.5 * own, 0)));
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let a = vec2f(textureDimensions(wide)); let b = vec2f(textureDimensions(tall)); let d = vec2f(textureDimensions(small));
  var c = coral;
  c = put(c, p, vec2f(215, 340), b, look(tall, ((p - vec2f(215, 340)) / b + 0.5) * size));
  c = put(c, p, vec2f(695, 175), a, look(wide, ((p - vec2f(695, 175)) / a + 0.5) * size));
  c = put(c, p, vec2f(590, 490), d, look(small, ((p - vec2f(590, 490)) / d + 0.5) * size));
  c = over(c, navy, min(arrow(p, vec2f(880, 550), vec2f(960, 630), 16), arrow(p, vec2f(880, 550), vec2f(800, 470), 16)));
  return toLight(vec4f(c, 1));
}
