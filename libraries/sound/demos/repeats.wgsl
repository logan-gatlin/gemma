name Repeats;
input level: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = blue;
  let i = levelCount - 1 - i32((p.x - 180) / 840 * f32(levelCount));
  let hub = vec2f(120, 340);
  let far = length(p - hub);
  let k = levelCount - 1 - clamp(i32((far - 110) / 940 * f32(levelCount)), 0, levelCount - 1);
  let reach = abs(atan2(p.y - hub.y, p.x - hub.x));
  if (far > 118) { c = mix(c, white, floor(saturate((level[k] - 0.25) * 2) * 6 + 0.5) / 6 * edge((reach - 0.62) * far)); }
  c = over(c, navy, ball(p, hub, 100));
  c = over(c, yellow, ball(p, hub, 50 + 40 * level[levelCount - 1]));
  return toLight(vec4f(c, 1));
}
