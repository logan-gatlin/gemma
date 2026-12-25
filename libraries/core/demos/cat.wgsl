name Cat;
input back: color = #90b7e0;
input clear: bool = false;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let q = vec2f(510 + abs(p.x - 510), p.y);
  let head = length((q - vec2f(510, 390)) / vec2f(1.22, 1)) - 212;
  let ear = wedge(q, vec2f(590, 230), vec2f(745, 330), vec2f(735, 80)) - 14;
  let shape = min(min(head, ear), box(p, vec2f(380, 540), vec2f(640, 900), 60));
  var c = coral;
  c = over(c, peach, wedge(q, vec2f(645, 220), vec2f(722, 275), vec2f(718, 135)) - 4);
  c = over(c, coral, head);
  c = over(c, navy, pill(q, vec2f(510, 190), vec2f(510, 262), 13));
  c = over(c, navy, pill(q, vec2f(566, 196), vec2f(556, 246), 12));
  c = over(c, navy, max(pill(q, vec2f(700, 372), vec2f(790, 352), 11), head));
  c = over(c, navy, max(pill(q, vec2f(704, 418), vec2f(790, 418), 11), head));
  c = over(c, white, length((q - vec2f(510, 484)) / vec2f(1.35, 1)) - 78);
  c = over(c, white, length((q - vec2f(612, 356)) / vec2f(1, 1.1)) - 50);
  c = over(c, navy, length((q - vec2f(604, 360)) / vec2f(0.75, 1.2)) - 32);
  c = over(c, white, ball(p, vec2f(424, 340), 10));
  c = over(c, white, ball(p, vec2f(612, 340), 10));
  c = over(c, navy, wedge(q, vec2f(482, 436), vec2f(538, 436), vec2f(510, 464)) - 6);
  c = over(c, navy, max(ring(q, vec2f(544, 470), 34, 11), 474 - q.y));
  let hairs = min(pill(q, vec2f(650, 474), vec2f(830, 440), 5), pill(q, vec2f(650, 500), vec2f(836, 512), 5));
  let cover = edge(min(shape, hairs));
  c = over(c, navy, hairs);
  return toLight(vec4f(c, 1)) * cover + select(back, vec4f(), clear) * (1 - cover);
}
