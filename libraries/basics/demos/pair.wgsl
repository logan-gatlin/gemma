name Pair;
input on: array<f32>;
input push: bool = false;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let i = select(0, 1, p.x > 510);
  let lit = on[i];
  let middle = vec2f(255 + 510 * f32(i), 340);
  let q = p - middle;
  var c = mix(navy, cream, lit);
  if (push) {
    let turn = abs(fract(atan2(q.y, q.x) * 12 / 6.2831853) - 0.5) - 0.13;
    c = mix(c, over(c, yellow, max(turn * 200, abs(length(q) - 205) - 18)), lit);
    c = over(c, mix(ink, deep, lit), length(q - vec2f(0, 24)) - 156);
    c = over(c, mix(blue, coral, lit), length(q - vec2f(0, mix(-34.0, 12, lit))) - 132);
    c = over(c, mix(pale, vec3f(1, 0.5, 0.38), lit), length(q - vec2f(0, mix(-44.0, 6, lit))) - 104);
  } else {
    c = over(c, mix(deep, coral, lit), pill(q, vec2f(-90, 0), vec2f(90, 0), 104));
    c = over(c, mix(pale, white, lit), length(q - vec2f(mix(-90.0, 90, lit), 0)) - 80);
  }
  return toLight(vec4f(c, 1));
}
