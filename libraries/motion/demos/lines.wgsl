name Lines;
input before: array<f32>;
input after: array<f32>;

const last = 880.0;
fn spot(i: i32, value: f32, count: i32) -> vec2f { return vec2f(last * f32(i) / f32(count - 1), 590 - 480 * value); }
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(ink, navy, 200 - p.y);
  let here = i32(round(p.x / last * f32(beforeCount - 1)));
  var one = 1e6;
  var two = 1e6;
  for (var i = max(here - 4, 1); i <= min(here + 4, beforeCount - 1); i++) {
    one = min(one, pill(p, spot(i - 1, before[i - 1], beforeCount), spot(i, before[i], beforeCount), 7));
    two = min(two, pill(p, spot(i - 1, after[i - 1], afterCount), spot(i, after[i], afterCount), 11));
  }
  let end = beforeCount - 1;
  c = over(c, pale, min(one, length(p - spot(end, before[end], beforeCount)) - 34));
  c = over(c, coral, min(two, length(p - spot(end, after[end], afterCount)) - 48));
  return toLight(vec4f(c, 1));
}
