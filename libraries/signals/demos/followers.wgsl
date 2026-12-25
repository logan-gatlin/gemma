name Followers;
input lead: vec2f;
input after: array<vec2f>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = deep;
  for (var i = 0; i < 96; i++) {
    let a = f32(i) / 96 * 6.2831853;
    c = over(c, blue, ball(p, vec2f(510 + 380 * sin(a), 340 - 210 * sin(2 * a)), 6));
  }
  for (var i = afterCount - 1; i >= 0; i--) { c = over(c, mix(pale, blue, f32(i) / f32(afterCount)), ball(p, vec2f(510 + 380 * after[i].x, 340 - 210 * after[i].y), 62 - 8 * f32(i))); }
  c = over(c, coral, ball(p, vec2f(510 + 380 * lead.x, 340 - 210 * lead.y), 74));
  return toLight(vec4f(c, 1));
}
