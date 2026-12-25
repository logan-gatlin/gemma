fn draw(at: vec2f) -> vec4f {
  let far = length(fromMiddle(at));
  let inside = saturate(400.0 - far);
  return vec4f(0.1, 0.4, 1.0, 1.0) * inside;
}
