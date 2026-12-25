name Taken;
input list: array<color>;
input item: color;
input index: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(cream, peach, 250 - p.y);
  let step = 900 / f32(listCount);
  let place = 60 + (index + 0.5) * step;
  c = over(c, white, max(wedge(p, vec2f(place, 40), vec2f(place + 300, 690), vec2f(place - 300, 690)), 250 - p.y));
  c = over(c, navy, box(p, vec2f(40, 60), vec2f(980, 250), 40));
  for (var i = 0; i < listCount; i++) {
    let spot = vec2f(60 + (f32(i) + 0.5) * step, 155);
    c = over(c, select(paint(list[i]), ink, i == i32(index)), square(p, spot, 0.38 * step));
  }
  c = over(c, paint(item), square(p, vec2f(place, 470), 140));
  return toLight(vec4f(c, 1));
}
