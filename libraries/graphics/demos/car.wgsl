name Car;
input under: texture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = toScreen(look(under, at)).rgb;
  c = over(c, navy, 540 - p.y);
  c = over(c, ink, length((p - vec2f(500, 610)) / vec2f(1, 0.07)) - 380);
  let q = p - vec2f(500, 480);
  c = over(c, navy, box(q, vec2f(-190, -190), vec2f(130, 20), 90));
  c = over(c, white, box(q, vec2f(-160, -162), vec2f(-40, 0), 50));
  c = over(c, white, box(q, vec2f(-16, -162), vec2f(100, 0), 50));
  c = over(c, coral, box(q, vec2f(-360, -72), vec2f(360, 80), 60));
  c = over(c, yellow, box(q, vec2f(300, -34), vec2f(356, 10), 18));
  c = over(c, cream, box(q, vec2f(-356, 14), vec2f(340, 32), 6));
  for (var i = 0; i < 2; i++) {
    let hub = vec2f(-210 + 420 * f32(i), 84);
    c = over(c, navy, ball(q, hub, 74));
    c = over(c, pale, ball(q, hub, 36));
  }
  return toLight(vec4f(c, 1));
}
