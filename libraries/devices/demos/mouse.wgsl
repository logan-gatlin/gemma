name Mouse;
input position: vec2f;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let tip = vec2f(510 + position.x, 340 - position.y);
  var c = deep;
  c = over(c, blue, abs(p.x - tip.x) - 4);
  c = over(c, blue, abs(p.y - tip.y) - 4);
  c = over(c, yellow, pill(p, vec2f(tip.x, 660), vec2f(tip.x, 690), 13));
  c = over(c, yellow, pill(p, vec2f(-10, tip.y), vec2f(20, tip.y), 13));
  c = over(c, coral, ring(p, tip, 70, 18));
  let q = (p - tip) / 1.7;
  let hand = min(min(wedge(q, vec2f(0, 0), vec2f(0, 210), vec2f(46, 160)), wedge(q, vec2f(0, 0), vec2f(150, 150), vec2f(46, 160))), pill(q, vec2f(60, 150), vec2f(98, 236), 17));
  c = over(c, navy, hand * 1.7 - 14);
  c = over(c, white, hand * 1.7 - 1.5);
  return toLight(vec4f(c, 1));
}
