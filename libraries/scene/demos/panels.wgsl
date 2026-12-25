name Panels;
input one: picture;
input two: picture;
input three: picture;

fn draw(at: vec2f) -> vec4f {
  let third = size.x / 3;
  let i = i32(at.x / third);
  let place = vec2f(at.x - (f32(i) + 0.5) * third + 0.5 * size.x, at.y);
  let c = array<vec4f, 3>(look(one, place), look(two, place), look(three, place))[clamp(i, 0, 2)];
  let far = min(abs(at.x - third), abs(at.x - 2 * third));
  return mix(c, toLight(vec4f(cream, 1)), saturate(0.004 * size.x - far + 0.5));
}
