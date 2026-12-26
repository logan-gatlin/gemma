name Script;
input out: bool;
input level: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = select(pale, coral, out);
  c = over(c, navy, box(p, vec2f(50, 130), vec2f(560, 550), 36));
  c = over(c, white, box(p, vec2f(72, 208), vec2f(538, 528), 18));
  c = over(c, select(coral, yellow, out), ball(p, vec2f(100, 170), 13));
  c = over(c, select(yellow, pale, out), ball(p, vec2f(142, 170), 13));
  c = over(c, white, ball(p, vec2f(184, 170), 13));
  let q = p - vec2f(305, 368);
  let side = vec2f(abs(q.x), q.y);
  c = over(c, navy, min(pill(side, vec2f(110, -76), vec2f(178, 0), 17), pill(side, vec2f(110, 76), vec2f(178, 0), 17)));
  c = over(c, select(blue, coral, out), pill(q, vec2f(-36, 92), vec2f(36, -92), 17));
  let ends = select(vec4f(585, 340, 705, 340), vec4f(700, 340, 580, 340), out);
  c = over(c, white, arrow(p, ends.xy, ends.zw, 24));
  let hub = p - vec2f(845, 340);
  let a = (level - 0.5) * 4.7;
  let turn = atan2(hub.x, -hub.y);
  let far = max(abs(length(hub) - 120) - 9, (abs(turn) - 2.35) * 100);
  c = over(c, deep, far);
  if (turn < a) { c = over(c, yellow, far); }
  c = over(c, navy, length(hub) - 92);
  c = over(c, white, pill(hub, 32 * vec2f(sin(a), -cos(a)), 68 * vec2f(sin(a), -cos(a)), 11));
  return toLight(vec4f(c, 1));
}
