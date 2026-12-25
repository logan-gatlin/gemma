name Keyboard;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = coral;
  let wide = 1020.0 / 9;
  let x = p.x / wide;
  let i = i32(floor(x));
  let held = i == 1 || i == 3 || i == 5;
  let down = select(0.0, 18, held);
  c = over(c, navy, 150 - p.y);
  c = over(c, select(white, yellow, held), box(p, vec2f(f32(i) * wide + 4, 100), vec2f(f32(i + 1) * wide - 4, 636 + down), 16));
  c = over(c, navy, p.y - 170);
  c = over(c, coral, p.y - 150);
  let near = i32(round(x));
  let n = (near + 7) % 7;
  if (near > 0 && near < 9 && n != 0 && n != 3) { c = over(c, navy, box(p, vec2f(f32(near) * wide - 34, 100), vec2f(f32(near) * wide + 34, 410), 10)); }
  for (var k = 0; k < 3; k++) { c = over(c, navy, ball(p, vec2f((1.5 + 2 * f32(k)) * wide, 560 + 18), 24)); }
  return toLight(vec4f(over(c, coral, p.y - 150), 1));
}
