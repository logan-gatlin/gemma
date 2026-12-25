name Steps;
input wave: array<f32>;
input kept: array<f32>;
input fired: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let step = 1020 / f32(waveCount - 1);
  let i = min(i32(p.x / step), waveCount - 2);
  var c = over(peach, deep, 540 - 420 * kept[i + 1] - p.y);
  var far = 1e6;
  for (var k = max(i - 4, 0); k <= min(i + 4, waveCount - 2); k++) {
    far = min(far, pill(p, vec2f(f32(k) * step, 540 - 420 * wave[k]), vec2f(f32(k + 1) * step, 540 - 420 * wave[k + 1]), 9));
  }
  c = over(c, yellow, far);
  for (var k = max(i - 6, 0); k <= min(i + 7, waveCount - 1); k++) {
    if (fired[k] > 0.5 && (k == 0 || fired[max(k - 1, 0)] < 0.5)) { c = over(c, coral, ball(p, vec2f(f32(k) * step, 540 - 420 * kept[k]), 30)); }
  }
  return toLight(vec4f(c, 1));
}
