name Beats;
input bar: f32;
input beat: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let now = i32(floor(bar));
  let cell = min(i32(p.x / 255), 3);
  let q = p - vec2f(127.5 + 255 * f32(cell), 340);
  let on = cell == now;
  let glow = pow(1 - beat, 1.5);
  var c = navy;
  if (on) { c = over(c, mix(navy, select(yellow, coral, cell == 0), 0.55 * glow), box(q, vec2f(-116, -300), vec2f(116, 300), 40)); }
  let r = select(58.0, 62 + 42 * glow, on);
  c = over(c, select(blue, select(yellow, coral, cell == 0), on), length(q) - r);
  return toLight(vec4f(c, 1));
}
