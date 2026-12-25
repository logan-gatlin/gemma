name Woods;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = mix(blue, deep, saturate(length(p - vec2f(560, 270)) / 560));
  c = over(c, white, ball(p, vec2f(560, 270), 120));
  c = over(c, deep, tree(p, vec2f(700, 640), 420));
  c = over(c, deep, tree(p, vec2f(330, 640), 360));
  for (var i = 0; i < 7; i++) {
    let x = 60 + 156 * f32(i) + 30 * sin(f32(i) * 5);
    c = over(c, navy, pill(p, vec2f(x, -40), vec2f(x + 16, 720), 15 + 8 * fract(f32(i) * 0.37)));
    c = over(c, navy, pill(p, vec2f(x, 150 + 40 * f32(i % 3)), vec2f(x + 70, 70 + 40 * f32(i % 3)), 7));
  }
  c = over(c, ink, 610 - p.y + 16 * sin(p.x / 90));
  return toLight(vec4f(c, 1));
}
