name Waves;
input one: array<f32>;
input two: array<f32>;
input three: array<f32>;

fn line(p: vec2f, y: f32, a: f32, b: f32, c: f32, x: f32, step: f32) -> f32 {
  return min(pill(p, vec2f(x - step, y - a), vec2f(x, y - b), 13), pill(p, vec2f(x, y - b), vec2f(x + step, y - c), 13));
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let row = min(i32(p.y / 226.67), 2);
  let y = 113.33 + 226.67 * f32(row);
  var c = select(select(coral, yellow, row == 1), blue, row == 2);
  let step = 1020 / f32(oneCount - 1);
  let i = i32(round(p.x / step));
  var far = 1e6;
  for (var k = max(i - 2, 1); k <= min(i + 2, oneCount - 2); k++) {
    var v = vec3f(one[k - 1], one[k], one[k + 1]);
    if (row == 1) { v = vec3f(two[k - 1], two[k], two[k + 1]); }
    if (row == 2) { v = vec3f(three[k - 1], three[k], three[k + 1]); }
    v *= 72;
    far = min(far, line(p, y, v.x, v.y, v.z, f32(k) * step, step));
  }
  return toLight(vec4f(over(c, select(white, navy, row == 1), far), 1));
}
