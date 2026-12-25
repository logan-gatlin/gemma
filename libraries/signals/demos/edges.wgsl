name Rises;
input signal: array<f32>;
input pulse: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let step = 1020 / f32(signalCount - 1);
  let i = clamp(i32(p.x / step), 0, signalCount - 2);
  var c = over(cream, pale, select(1.0, -1, signal[i + 1] > 0.5 && p.y > 300 && p.y < 560));
  c = over(c, navy, 560 - p.y);
  var far = 1e6;
  for (var k = max(i - 6, 0); k <= min(i + 6, signalCount - 2); k++) {
    far = min(far, pill(p, vec2f(f32(k) * step, 560 - 260 * signal[k]), vec2f(f32(k + 1) * step, 560 - 260 * signal[k + 1]), 9));
    if (pulse[k + 1] > 0.5 && pulse[k] < 0.5) {
      let x = f32(k + 1) * step;
      c = over(c, coral, arrow(p, vec2f(x, 520), vec2f(x, 90), 26));
    }
  }
  c = over(c, navy, far);
  return toLight(vec4f(c, 1));
}
