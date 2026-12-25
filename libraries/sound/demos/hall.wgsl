name Hall;
input level: array<f32>;

fn arch(p: vec2f, half: f32) -> f32 {
  let top = 660 - 1.75 * half;
  let q = vec2f(abs(p.x - 510), p.y);
  if (q.y > top) { return q.x - half; }
  return length(q - vec2f(-0.35 * half, top)) - 1.35 * half;
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = navy;
  let count = 7;
  for (var i = 0; i < count; i++) {
    let half = 350 - 46 * f32(i);
    let past = level[levelCount - 1 - (count - 1 - i) * (levelCount - 1) / (count - 1)];
    c = over(c, ink, arch(p, half + 7));
    c = over(c, mix(deep, yellow, smoothstep(0.25, 0.9, past)), arch(p, half));
  }
  c = over(c, ink, 645 - p.y);
  c = over(c, coral, ball(p, vec2f(510, 596), 34 + 16 * level[levelCount - 1]));
  return toLight(vec4f(c, 1));
}
