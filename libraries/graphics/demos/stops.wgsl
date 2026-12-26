name Stops;
input image: texture;
input tones: array<color>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = toScreen(look(image, at)).rgb;
  c = over(c, white, pill(p, vec2f(102, 340), vec2f(918, 340), 7));
  for (var i = 0; i < tonesCount; i++) {
    let spot = vec2f(102 + 816 * f32(i) / f32(tonesCount - 1), 340);
    c = over(c, white, ball(p, spot, 62));
    c = over(c, paint(tones[i]), ball(p, spot, 46));
  }
  return toLight(vec4f(c, 1));
}
