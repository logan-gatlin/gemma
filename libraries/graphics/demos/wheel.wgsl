name Wheel;
input strong: array<color>;
input gentle: array<color>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at) - vec2f(510, 340);
  let count = f32(strongCount);
  let turned = fract(atan2(p.x, -p.y) / 6.2831853 + 0.5 / count) * count;
  let i = i32(floor(turned));
  let r = length(p);
  let gap = (0.5 - abs(fract(turned) - 0.5)) * 6.2831853 / count * r - 5;
  var c = navy;
  c = mix(c, paint(strong[i]), edge(max(abs(r - 245) - 70, -gap)));
  c = mix(c, paint(gentle[i]), edge(max(abs(r - 120) - 45, -gap)));
  return toLight(vec4f(c, 1));
}
