name Coil;
input goal: f32;
input value: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(cream, navy, p.y - 50);
  let end = 560 - 380 * value;
  c = over(c, yellow, abs(p.y - 560 + 380 * goal) - 9);
  let turns = 6.0;
  let part = clamp((p.y - 50) / (end - 130), 0, 1);
  let swing = 4 * abs(fract(part * turns) - 0.5) - 1;
  let slope = 105 * 4 * turns / max(end - 130, 60);
  let far = abs(p.x - 510 - 105 * swing) / length(vec2f(1, slope)) - 9;
  c = over(c, blue, max(far, max(50 - p.y, p.y - end + 80)));
  c = over(c, coral, ball(p, vec2f(510, end), 96));
  return toLight(vec4f(c, 1));
}
