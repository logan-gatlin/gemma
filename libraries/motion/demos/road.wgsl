name Road;
input progress: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(pale, blue, 420 - p.y);
  let x = 100 + 800 * progress;
  c = over(c, navy, pill(p, vec2f(100, 480), vec2f(900, 480), 36));
  c = over(c, yellow, pill(p, vec2f(100, 480), vec2f(x, 480), 36));
  c = over(c, white, box(p, vec2f(894, 150), vec2f(908, 480), 0));
  c = over(c, coral, wedge(p, vec2f(908, 150), vec2f(1010, 205), vec2f(908, 260)));
  c = over(c, coral, ball(p, vec2f(x, 392), 70));
  let turn = 9 * progress;
  c = over(c, white, ball(p, vec2f(x, 392) + 42 * vec2f(sin(turn), -cos(turn)), 14));
  return toLight(vec4f(c, 1));
}
