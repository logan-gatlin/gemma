name Faders;
input levels: array<f32>;
input one: array<f32>;
input two: array<f32>;
input three: array<f32>;
input sum: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(navy, cream, 400 - p.x);
  let tones = array<vec3f, 3>(coral, yellow, blue);
  let step = 620 / f32(sumCount - 1);
  let i = i32((p.x - 400) / step);
  for (var row = 0; row < 3; row++) {
    let x = 80 + 120 * f32(row);
    c = over(c, deep, pill(p, vec2f(x, 90), vec2f(x, 590), 10));
    let y = 590 - 500 * levels[row];
    c = over(c, tones[row], box(p, vec2f(x - 46, y - 32), vec2f(x + 46, y + 32), 14));
    c = over(c, white, box(p, vec2f(x - 30, y - 4), vec2f(x + 30, y + 4), 4));
  }
  var far = vec4f(1e6);
  for (var k = max(i - 6, 0); k <= min(i + 6, sumCount - 2); k++) {
    let a = vec4f(one[k], two[k], three[k], sum[k]);
    let b = vec4f(one[k + 1], two[k + 1], three[k + 1], sum[k + 1]);
    let x = 400 + f32(k) * step;
    let y = vec4f(80, 200, 320, 520);
    for (var n = 0; n < 4; n++) {
      let tall = select(52.0, 75, n == 3);
      far[n] = min(far[n], pill(p, vec2f(x, y[n] - tall * a[n]), vec2f(x + step, y[n] - tall * b[n]), select(7.0, 13, n == 3)));
    }
  }
  if (p.x > 400) { for (var n = 0; n < 4; n++) { c = over(c, select(array<vec3f, 4>(coral, yellow, blue, navy)[n], navy, n == 3), far[n]); } }
  return toLight(vec4f(c, 1));
}
