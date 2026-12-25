name Reels;
input wave: array<f32>;
input part: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = coral;
  c = over(c, navy, box(p, vec2f(60, 50), vec2f(960, 630), 50));
  c = over(c, cream, box(p, vec2f(110, 100), vec2f(910, 400), 30));
  for (var i = 0; i < 2; i++) {
    let hub = vec2f(300 + 420 * f32(i), 250);
    let q = p - hub;
    c = over(c, navy, length(q) - 112);
    let turn = atan2(q.y, q.x) - 6.2831853 * part;
    c = over(c, white, length(q) - 74);
    c = over(c, navy, max(abs(fract(turn * 3 / 6.2831853) - 0.5) * length(q) * 2.1 - 13, length(q) - 80));
    c = over(c, navy, length(q) - 26);
  }
  let step = 800 / f32(waveCount - 1);
  let k0 = clamp(i32((p.x - 110) / step), 0, waveCount - 2);
  var far = 1e6;
  for (var k = max(k0 - 4, 0); k <= min(k0 + 4, waveCount - 2); k++) {
    far = min(far, pill(p, vec2f(110 + f32(k) * step, 515 - 65 * wave[k]), vec2f(110 + f32(k + 1) * step, 515 - 65 * wave[k + 1]), 9));
  }
  c = over(c, yellow, far);
  c = over(c, coral, ball(p, vec2f(910, 515 - 65 * wave[waveCount - 1]), 28));
  return toLight(vec4f(c, 1));
}
