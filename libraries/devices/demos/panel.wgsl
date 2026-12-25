name Panel;
input value: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = yellow;
  c = over(c, navy, pill(p, vec2f(800, 340), vec2f(1040, 340), 13));
  c = over(c, navy, box(p, vec2f(50, 60), vec2f(840, 620), 50));
  for (var i = 0; i < 3; i++) {
    let hub = vec2f(180 + 265 * f32(i), 210);
    let on = i == 1;
    let part = select(select(0.25, 0.6, i == 2), value, on);
    let a = (part - 0.5) * 4.7;
    let q = p - hub;
    let turn = atan2(q.x, -q.y);
    let far = max(abs(length(q) - 106) - 8, (abs(turn) - 2.35) * 100);
    c = over(c, deep, far);
    if (turn < a) { c = over(c, select(blue, yellow, on), far); }
    c = over(c, select(blue, coral, on), length(q) - 82);
    c = over(c, white, pill(q, 30 * vec2f(sin(a), -cos(a)), 64 * vec2f(sin(a), -cos(a)), 9));
  }
  for (var i = 0; i < 4; i++) {
    let x = 150 + 196 * f32(i);
    let y = 440 + 100 * fract(0.37 * f32(i) + 0.3);
    c = over(c, deep, pill(p, vec2f(x, 400), vec2f(x, 570), 9));
    c = over(c, pale, box(p, vec2f(x - 44, y - 20), vec2f(x + 44, y + 20), 10));
  }
  return toLight(vec4f(c, 1));
}
