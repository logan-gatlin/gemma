name Watch;
input elapsed: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let q = p - vec2f(510, 340);
  var c = coral;
  c = over(c, white, length(q) - 290);
  let turn = fract(atan2(q.x, -q.y) / 6.2831853 + 1);
  let ticks = (abs(fract(turn * 12 + 0.5) - 0.5) / 12 * 6.2831853) * length(q);
  c = over(c, navy, max(ticks - 9, abs(length(q) - 246) - 22));
  let part = elapsed * 1.5707963;
  c = over(c, navy, pill(q, vec2f(0), 130 * vec2f(sin(-0.9), -cos(-0.9)), 17));
  c = over(c, coral, pill(q, -50 * vec2f(sin(part), -cos(part)), 225 * vec2f(sin(part), -cos(part)), 9));
  c = over(c, coral, length(q) - 30);
  return toLight(vec4f(c, 1));
}
