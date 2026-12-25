name Bands;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let tones = array<vec3f, 5>(coral, cream, deep, yellow, pale);
  let y = p.y / 62;
  var c = tones[(i32(floor(y)) + 10) % 5];
  return toLight(vec4f(c, 1));
}
