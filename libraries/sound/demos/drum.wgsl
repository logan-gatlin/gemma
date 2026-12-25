name Drum;
input level: f32;
input since: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = deep;
  let hop = 4 * since * (1 - since);
  let dip = 26 * level * (1 - since);
  c = over(c, coral, max(max(abs(p.x - 510) - 270, 400 - p.y), length((p - vec2f(510, 590)) / vec2f(1, 0.24)) - 270 + 1e3 * f32(p.y < 590)));
  c = over(c, coral, box(p, vec2f(240, 400), vec2f(780, 590), 0));
  for (var i = 0; i < 6; i++) {
    let x = 240 + 90 * f32(i);
    c = over(c, cream, max(min(pill(p, vec2f(x, 430), vec2f(x + 45, 620), 6), pill(p, vec2f(x + 45, 620), vec2f(x + 90, 430), 6)), abs(p.x - 510) - 270));
  }
  c = over(c, navy, length((p - vec2f(510, 412)) / vec2f(1, 0.27)) - 284);
  c = over(c, white, length((p - vec2f(510, 398 + 0.4 * dip)) / vec2f(1, 0.25)) - 268);
  c = over(c, mix(white, yellow, saturate(1.4 * level)), length((p - vec2f(510, 398 + dip)) / vec2f(1, 0.25)) - 268 * saturate(0.25 + since * 1.6));
  c = over(c, white, ball(p, vec2f(510, 340 - 230 * hop + dip), 58));
  return toLight(vec4f(c, 1));
}
