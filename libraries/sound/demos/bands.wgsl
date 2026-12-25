name Bands;
input levels: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = navy;
  let wide = 1020 / f32(levelsCount);
  let i = min(i32(p.x / wide), levelsCount - 1);
  let x = (f32(i) + 0.5) * wide;
  let part = f32(i) / f32(levelsCount - 1);
  let tone = mix(coral, mix(yellow, pale, saturate(2 * part - 1)), saturate(2 * part));
  let cell = floor((660 - p.y) / 44);
  let far = box(p, vec2f(x - 0.42 * wide, 660 - 44 * cell - 38), vec2f(x + 0.42 * wide, 660 - 44 * cell), 6);
  if (cell >= 0) { c = over(c, select(deep, tone, (cell + 0.5) / 14 < levels[i]), far); }
  return toLight(vec4f(c, 1));
}
