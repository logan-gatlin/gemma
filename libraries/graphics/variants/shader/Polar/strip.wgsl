name Strip;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = mix(deep, navy, 0);
  let i = floor(p.x / 85);
  let k = i32(i) % 4;
  let q = vec2f(p.x - (i + 0.5) * 85, p.y);
  let ground = 470.0;
  if (k == 1) {
    c = over(c, cream, box(q, vec2f(-28, 330), vec2f(28, 500), 0));
    c = over(c, coral, wedge(q, vec2f(0, 260), vec2f(40, 334), vec2f(-40, 334)));
    c = over(c, navy, box(q, vec2f(-10, 380), vec2f(10, 420), 0));
  } else if (k == 3) {
    c = over(c, yellow, box(q, vec2f(-24, 270), vec2f(24, 500), 0));
    c = over(c, navy, min(box(q, vec2f(-9, 300), vec2f(9, 330), 0), box(q, vec2f(-9, 370), vec2f(9, 400), 0)));
  } else {
    c = over(c, pale, box(q, vec2f(-5, 360), vec2f(5, 500), 0));
    c = over(c, pale, length((q - vec2f(0, 330)) / vec2f(0.55, 1.2)) - 48);
  }
  for (var n = 0; n < 6; n++) { c = over(c, white, length((p - vec2f(90 + 170 * f32(n), 60 + 60 * f32(n % 3))) / vec2f(0.4, 1)) - 9); }
  c = over(c, coral, ground - p.y);
  c = over(c, yellow, ground + 60 - p.y);
  return toLight(vec4f(c, 1));
}
