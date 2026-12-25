name Pendulums;
input values: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(cream, blue, p.y - 60);
  let lengths = array<f32, 3>(480, 360, 240);
  let tones = array<vec3f, 3>(coral, yellow, navy);
  for (var i = 0; i < 3; i++) {
    let hook = vec2f(230 + 290 * f32(i), 60);
    let a = (values[i] - 0.5) * 0.72;
    let bob = hook + lengths[i] * vec2f(sin(a), cos(a));
    c = over(c, navy, pill(p, hook, bob, 6));
    c = over(c, tones[i], ball(p, bob, 74));
  }
  return toLight(vec4f(c, 1));
}
