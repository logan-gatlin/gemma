name Bubbles;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = deep;
  for (var i = 0; i < 3; i++) {
    let y = 120 + 220 * f32(i);
    let x = 60 + 80 * f32(i);
    let tail = wedge(p, vec2f(x + 40, y + 70), vec2f(x + 130, y + 70), vec2f(x + 10, y + 122));
    c = over(c, select(select(yellow, white, i == 1), pale, i == 2), min(box(p, vec2f(x, y - 86), vec2f(x + 740, y + 86), 60), tail));
  }
  return toLight(vec4f(c, 1));
}
