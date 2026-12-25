name Gather;
input list: array<color>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = cream;
  let step = 600 / f32(listCount);
  c = over(c, navy, box(p, vec2f(690, 24), vec2f(940, 656), 60));
  for (var i = 0; i < listCount; i++) {
    let y = 340 + (f32(i) - 0.5 * f32(listCount - 1)) * step;
    let start = vec2f(select(130.0, 230, i % 2 == 1), y);
    let tone = paint(list[i]);
    c = over(c, mix(tone, cream, 0.55), pill(p, start, vec2f(815, y), 10));
    c = over(c, tone, shape(p, start, 58, i % 3));
    c = over(c, tone, shape(p, vec2f(815, y), 58, i % 3));
  }
  return toLight(vec4f(c, 1));
}
