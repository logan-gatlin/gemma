fn draw(at: vec2f) -> vec4f {
  let part = at.x / size.x;
  return vec4f(part, 0.4, 1.0, 1.0);
}
