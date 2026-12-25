name Count;
input number: f32;
input image: picture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(yellow, coral, p.x - 480);
  for (var i = 0; i < i32(number); i++) {
    let spot = vec2f(610 + 130 * f32(i % 3), 340 + 130 * (f32(i / 3) - 0.5 * f32((i32(number) - 1) / 3)));
    c = over(c, navy, ball(p, spot, 50));
  }
  let word = look(image, at);
  return toLight(vec4f(c, 1)) * (1 - word.a) + word;
}
