name Area;
input scene: vec2f;
input position: vec2f;
input window: vec2f;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = yellow;
  let scale = 860 / window.x;
  let high = window.y * scale;
  let low = vec2f(80, 0.5 * (680 - high) + 36);
  let end = low + vec2f(860, high);
  c = over(c, navy, box(p, low - vec2f(24, 96), end + 24, 40));
  c = over(c, coral, ball(p, low + vec2f(22, -46), 15));
  c = over(c, white, ball(p, low + vec2f(70, -46), 15));
  c = over(c, pale, ball(p, low + vec2f(118, -46), 15));
  var inside = white;
  for (var i = 0; i < 8; i++) {
    let y = low.y + 46 + 66 * f32(i);
    inside = over(inside, pale, pill(p, vec2f(low.x + 50, y), vec2f(low.x + select(810.0, 560, i % 3 == 2), y), 12));
  }
  let middle = 0.5 * (low + end) + vec2f(1, -1) * position * scale;
  let a = middle - 0.5 * scene * scale;
  let b = middle + 0.5 * scene * scale;
  inside = over(inside, white, box(p, a - 24, b + 24, 20));
  inside = over(inside, deep, box(p, a, b, 6));
  let q = p - a;
  inside = over(inside, white, min(arrow(q, vec2f(320, 60), vec2f(110, 60), 16), arrow(q, vec2f(320, 60), vec2f(b.x - a.x - 24, 60), 16)));
  inside = over(inside, white, min(arrow(q, vec2f(60, 200), vec2f(60, 110), 16), arrow(q, vec2f(60, 200), vec2f(60, b.y - a.y - 24), 16)));
  inside = over(inside, coral, ball(q, vec2f(270, 200), 66));
  inside = over(inside, yellow, wedge(q, vec2f(400, 134), vec2f(480, 266), vec2f(320, 266)));
  c = mix(c, inside, edge(box(p, low, end, 18)));
  return toLight(vec4f(c, 1));
}
