name Over;
input under: texture;
input image: texture;

fn draw(at: vec2f) -> vec4f {
  let c = look(image, at);
  return c + (1 - c.a) * look(under, at);
}
