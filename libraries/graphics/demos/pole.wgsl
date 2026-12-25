name Pole;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = pale;
  c = over(c, white, min(pill(p, vec2f(700, 600), vec2f(900, 600), 40), pill(p, vec2f(790, 555), vec2f(820, 555), 40)));
  c = over(c, navy, pill(p, vec2f(120, 50), vec2f(120, 720), 15));
  c = over(c, yellow, ball(p, vec2f(120, 40), 28));
  return toLight(vec4f(c, 1));
}
