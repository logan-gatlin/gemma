name Circle;
input wave: array<f32>;
input side: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let hub = vec2f(230, 340);
  let r = 170.0;
  let tip = hub + r * vec2f(side, -wave[0]);
  var c = over(peach, cream, 400 - p.x);
  c = over(c, white, ball(p, hub, r));
  c = over(c, blue, ring(p, hub, r, 16));
  let place = clamp((p.x - 480) / 540 * f32(waveCount - 1), 0, f32(waveCount - 1));
  let i = min(i32(place), waveCount - 2);
  var far = 1e6;
  for (var k = max(i - 3, 0); k <= min(i + 3, waveCount - 2); k++) {
    let step = 540 / f32(waveCount - 1);
    far = min(far, pill(p, vec2f(480 + f32(k) * step, 340 - r * wave[k]), vec2f(480 + f32(k + 1) * step, 340 - r * wave[k + 1]), 9));
  }
  c = over(c, blue, far);
  c = over(c, navy, pill(p, hub, tip, 7));
  c = over(c, yellow, pill(p, tip, vec2f(480, tip.y), 5));
  c = over(c, coral, ball(p, tip, 34));
  c = over(c, coral, ball(p, vec2f(480, tip.y), 34));
  return toLight(vec4f(c, 1));
}
