name Chained;
input one: array<color>;
input two: array<color>;
input joined: array<color>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(cream, peach, 430 - p.y);
  c = over(c, navy, pill(p, vec2f(-20, 130), vec2f(90 + 130 * f32(oneCount), 130), 7));
  c = over(c, navy, pill(p, vec2f(930 - 130 * f32(twoCount), 290), vec2f(1040, 290), 7));
  c = over(c, navy, pill(p, vec2f(-20, 550), vec2f(1040, 550), 7));
  for (var i = 0; i < oneCount; i++) { c = over(c, paint(one[i]), ball(p, vec2f(90 + 140 * f32(i), 130), 56)); }
  for (var i = 0; i < twoCount; i++) { c = over(c, paint(two[i]), ball(p, vec2f(930 - 140 * f32(twoCount - 1 - i), 290), 56)); }
  for (var i = 0; i < joinedCount; i++) { c = over(c, paint(joined[i]), ball(p, vec2f(90 + 140 * f32(i), 550), 56)); }
  return toLight(vec4f(c, 1));
}
