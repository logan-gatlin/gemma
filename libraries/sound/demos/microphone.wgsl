name Microphone;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = yellow;
  let q = p - vec2f(510, 260);
  let side = abs(q.x);
  if (side > 0 && abs(q.y) < 0.8 * side) { for (var i = 0; i < 3; i++) { c = over(c, white, ring(q, vec2f(0), 230 + 80 * f32(i), 26)); } }
  c = over(c, navy, max(ring(q, vec2f(0, 40), 160, 28), 40 - q.y));
  c = over(c, navy, min(box(p, vec2f(496, 450), vec2f(524, 600), 0), pill(p, vec2f(420, 606), vec2f(600, 606), 18)));
  c = over(c, coral, pill(q, vec2f(0, -90), vec2f(0, 50), 108));
  let grid = min(abs(fract(q.y / 44) - 0.5) * 44, 1e3) - 5;
  c = over(c, navy, max(max(grid, pill(q, vec2f(0, -90), vec2f(0, 50), 108)), q.y - 20));
  return toLight(vec4f(c, 1));
}
