name Night;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let half = dot(p - vec2f(510, 340), normalize(vec2f(1, 0.42)));
  let night = edge(-half);
  var day = pale;
  var dark = ink;
  day = over(day, coral, box(p, vec2f(90, 70), vec2f(930, 610), 44));
  dark = over(dark, blue, box(p, vec2f(90, 70), vec2f(930, 610), 44));
  day = over(day, white, box(p, vec2f(116, 160), vec2f(904, 584), 22));
  dark = over(dark, navy, box(p, vec2f(116, 160), vec2f(904, 584), 22));
  for (var i = 0; i < 3; i++) {
    let dot = ball(p, vec2f(150 + 48 * f32(i), 116), 15);
    day = over(day, white, dot);
    dark = over(dark, pale, dot);
  }
  let hub = p - vec2f(300, 340);
  let turn = 6.2832 / 10;
  let angle = atan2(hub.y, hub.x);
  let near = angle - turn * round(angle / turn);
  day = over(day, yellow, min(length(hub) - 68, pill(length(hub) * vec2f(cos(near), sin(near)), vec2f(100, 0), vec2f(126, 0), 12)));
  dark = over(dark, cream, max(ball(p, vec2f(720, 340), 100), -ball(p, vec2f(766, 306), 88)));
  dark = over(dark, pale, min(ball(p, vec2f(850, 250), 9), min(ball(p, vec2f(800, 420), 7), ball(p, vec2f(610, 230), 7))));
  for (var i = 0; i < 2; i++) {
    let y = 500 + 44 * f32(i);
    let line = pill(p, vec2f(170, y), vec2f(850 - 160 * f32(i), y), 11);
    day = over(day, peach, line);
    dark = over(dark, deep, line);
  }
  return toLight(vec4f(mix(day, dark, night), 1));
}
