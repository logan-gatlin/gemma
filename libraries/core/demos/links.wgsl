name Links;
input above: array<color>;
input below: array<color>;
input origin: array<f32>;
input kind: i32 = 0;
input night: bool = false;

fn spot(i: i32, count: i32, y: f32) -> vec2f {
  let step = min(1000 / f32(count), 190.0);
  return vec2f(510 + (f32(i) - 0.5 * f32(count - 1)) * step, y);
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = select(cream, navy, night);
  c = over(c, select(deep, ink, night), 420 - p.y);
  for (var i = 0; i < originCount; i++) {
    let start = spot(i32(round(origin[i])), aboveCount, 180);
    c = over(c, select(select(peach, pale, p.y > 420), select(deep, blue, p.y > 420), night), pill(p, start, spot(i, belowCount, 550), 9));
  }
  for (var i = 0; i < aboveCount; i++) { c = over(c, paint(above[i]), shape(p, spot(i, aboveCount, 180), min(46, 440 / f32(aboveCount)), kind)); }
  for (var i = 0; i < belowCount; i++) { c = over(c, paint(below[i]), shape(p, spot(i, belowCount, 550), min(46, 440 / f32(belowCount)), kind)); }
  return toLight(vec4f(c, 1));
}
