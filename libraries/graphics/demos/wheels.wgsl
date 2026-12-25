name Wheels;
input image: picture;
input tones: array<color>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = toScreen(look(image, at)).rgb;
  c = over(c, navy, 500 - p.y);
  let shades = array<vec3f, 3>(ink, blue, white);
  for (var i = 0; i < 3; i++) {
    let q = p - vec2f(200 + 310 * f32(i), 590);
    let hue = atan2(q.y, q.x);
    let round_ = 0.5 + 0.5 * cos(vec3f(hue, hue - 2.094, hue + 2.094));
    c = over(c, mix(vec3f(0.6), round_, 0.8), abs(length(q) - 66) - 8);
    c = over(c, shades[i], length(q) - 50);
    c = over(c, paint(tones[i]), length(q) - 30);
  }
  return toLight(vec4f(c, 1));
}
