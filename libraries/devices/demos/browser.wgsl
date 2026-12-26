name Browser;
input page: f32;
input section: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = blue;
  let q = p + vec2f(0, 900 * page - 250);
  c = over(c, navy, box(p, vec2f(70, 40), vec2f(950, 640), 44));
  var inside = white;
  for (var i = 0; i < 24; i++) {
    let y = 70 * f32(i) - 130;
    let long = select(740.0, 520, i % 4 == 3);
    inside = over(inside, pale, pill(q, vec2f(160, y), vec2f(long, y), 13));
  }
  inside = over(inside, deep, box(q, vec2f(136, 240), vec2f(780, 620), 26));
  let turn = 3.14 * (1 - section);
  let hill = abs(length((q - vec2f(458, 560)) / vec2f(1, 0.9)) - 230) - 8;
  inside = over(inside, blue, max(hill, q.y - 560));
  inside = over(inside, blue, pill(q, vec2f(190, 560), vec2f(726, 560), 8));
  inside = over(inside, yellow, ball(q, vec2f(458, 560) + 230 * vec2f(cos(turn), -0.9 * sin(turn)), 54));
  inside = over(inside, pale, pill(p, vec2f(866, 180), vec2f(866, 570), 20));
  let thumb = mix(180.0, 450, page);
  inside = over(inside, coral, pill(p, vec2f(866, thumb), vec2f(866, thumb + 120), 28));
  c = mix(c, inside, edge(box(p, vec2f(96, 130), vec2f(924, 614), 22)));
  c = over(c, coral, ball(p, vec2f(130, 86), 15));
  c = over(c, yellow, ball(p, vec2f(178, 86), 15));
  c = over(c, white, ball(p, vec2f(226, 86), 15));
  return toLight(vec4f(c, 1));
}
