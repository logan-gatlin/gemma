name Fingers;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = blue;
  let tips = array<vec2f, 5>(vec2f(300, 330), vec2f(405, 120), vec2f(515, 74), vec2f(622, 112), vec2f(722, 214));
  let roots = array<vec2f, 5>(vec2f(420, 500), vec2f(432, 360), vec2f(512, 342), vec2f(590, 356), vec2f(656, 396));
  let wide = array<f32, 5>(42, 41, 43, 41, 35);
  let wrist = vec2f(530, 596);
  var far = min(pill(p, vec2f(530, 560), vec2f(530, 760), 92), box(p, vec2f(392, 330), vec2f(690, 610), 90));
  for (var i = 0; i < 5; i++) { far = min(far, pill(p, tips[i], roots[i], wide[i])); }
  far = min(far, pill(p, roots[0], vec2f(480, 560), 50));
  c = over(c, yellow, far);
  c = over(c, coral, max(p.y * -1 + 650, box(p, vec2f(410, 640), vec2f(650, 800), 0)));
  var lines = 1e3;
  var dots = 1e3;
  for (var i = 0; i < 5; i++) {
    lines = min(lines, min(pill(p, tips[i], roots[i], 7), pill(p, roots[i], wrist, 7)));
    if (i > 0) { lines = min(lines, pill(p, roots[i], roots[max(i - 1, 1)], 7)); }
    for (var k = 0; k < 4; k++) { dots = min(dots, ball(p, mix(roots[i], tips[i], f32(k) / 3), 17)); }
  }
  dots = min(dots, ball(p, wrist, 17));
  c = over(c, navy, lines);
  c = over(c, navy, dots - 7);
  c = over(c, white, dots);
  return toLight(vec4f(c, 1));
}
