name Loud;
input level: f32 = 0, 0 to 1;
input wave: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let sun = length(p - vec2f(510, 240));
  let r = 50 + 190 * level;
  var c = sky(p);
  c = over(c, vec3f(1, 0.72, 0.6), sun - 1.3 * r);
  c = over(c, coral, sun - r);
  c = over(c, deep, 486 - p.y);
  let wide = 1020 / f32(waveCount);
  let i = min(i32(p.x / wide), waveCount - 1);
  let x = (f32(i) + 0.5) * wide;
  let tall = 70 * min(1.5 * abs(wave[i]), 1);
  c = over(c, cream, pill(p, vec2f(x, 583 - tall), vec2f(x, 583 + tall), 0.3 * wide));
  return toLight(vec4f(c, 1));
}
