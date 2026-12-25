name Gate;
input live: vec2f;
input held: vec2f;
input open: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = mix(navy, yellow, open);
  c = over(c, mix(deep, cream, open), box(p, vec2f(60, 60), vec2f(960, 620), 50));
  let a = vec2f(510 + 330 * live.x, 340 - 170 * live.y);
  let b = vec2f(510 + 330 * held.x, 340 - 170 * held.y);
  c = over(c, mix(blue, pale, open), pill(p, a, b, 8));
  c = over(c, coral, ball(p, b, 84));
  c = over(c, mix(pale, navy, open), ring(p, a, 84, 16));
  return toLight(vec4f(c, 1));
}
