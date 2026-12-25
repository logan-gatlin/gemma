name Loudspeaker;
input level: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = pale;
  for (var i = 0; i < 2; i++) {
    let x = 260 + 500 * f32(i);
    let q = p - vec2f(x, 340);
    c = over(c, navy, box(q, vec2f(-190, -300), vec2f(190, 300), 36));
    c = over(c, blue, ball(q, vec2f(0, -190), 66));
    c = over(c, ink, ball(q, vec2f(0, -190), 28));
    c = over(c, cream, ball(q, vec2f(0, 90), 156));
    c = over(c, coral, ball(q, vec2f(0, 90), 98 + 46 * level));
    c = over(c, navy, ball(q, vec2f(0, 90), 36 + 26 * level));
  }
  return toLight(vec4f(c, 1));
}
