name Before and After;
input before: picture;
input after: picture;
input place: f32 = 0.5, 0 to 1 %;

fn draw(at: vec2f) -> vec4f {
  let away = at.x - place * size.x;
  let c = mix(look(before, at), look(after, at), saturate(away + 0.5));
  return mix(c, toLight(vec4f(cream, 1)), saturate(0.004 * size.x - abs(away) + 0.5));
}
