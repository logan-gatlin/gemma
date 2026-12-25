name Comet;
input trail: array<vec2f>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = ink;
  for (var i = 0; i < trailCount; i++) {
    let part = f32(i) / f32(trailCount - 1);
    let spot = vec2f(510 + 370 * trail[i].x, 340 - 220 * trail[i].y);
    c = over(c, mix(deep, mix(coral, yellow, part), part), ball(p, spot, 14 + 50 * part * part));
  }
  return toLight(vec4f(c, 1));
}
