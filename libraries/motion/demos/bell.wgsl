name Bell;
input left: f32;
input ringing: f32;
input time: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = mix(deep, yellow, ringing);
  let shake = ringing * 0.12 * sin(time * 75);
  let hub = vec2f(510, 380);
  let q = mat2x2f(cos(shake), sin(shake), -sin(shake), cos(shake)) * (p - hub);
  let side = vec2f(abs(q.x), q.y);
  if (ringing > 0.5) {
    c = over(c, white, min(ring(side, vec2f(150, -200), 130, 20), ring(side, vec2f(150, -200), 180, 20)) + 1e3 * f32(dot(normalize(side - vec2f(150, -200)), normalize(vec2f(1, -0.8))) < 0.8));
  }
  c = over(c, navy, pill(side, vec2f(120, 180), vec2f(170, 250), 18));
  c = over(c, coral, max(ball(side, vec2f(150, -170), 92), dot(side - vec2f(150, -170), normalize(vec2f(-0.75, 1)))));
  c = over(c, navy, length(q) - 226);
  c = over(c, cream, length(q) - 192);
  let turn = fract(atan2(q.x, -q.y) / 6.2831853 + 1);
  if (turn < left) { c = over(c, coral, length(q) - 164); }
  c = over(c, navy, pill(q, vec2f(0), 164 * vec2f(sin(6.2831853 * left), -cos(6.2831853 * left)), 10));
  c = over(c, navy, length(q) - 22);
  return toLight(vec4f(c, 1));
}
