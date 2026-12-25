name Tags;
input split: bool = false;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(cream, peach, select(340 - p.y, p.y - 340, split));
  let y = select(190.0, 490, split);
  c = over(c, coral, box(p, vec2f(40, y - 90), vec2f(340, y + 90), 36));
  c = over(c, yellow, box(p, vec2f(360, y - 90), vec2f(660, y + 90), 36));
  c = over(c, blue, box(p, vec2f(680, y - 90), vec2f(980, y + 90), 36));
  c = over(c, navy, box(p, vec2f(40, 590 - y), vec2f(980, 770 - y), 36));
  return toLight(vec4f(c, 1));
}
