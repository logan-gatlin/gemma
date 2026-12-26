name Television;
input image: texture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = yellow;
  c = over(c, navy, min(pill(p, vec2f(500, 110), vec2f(400, 20), 8), pill(p, vec2f(520, 110), vec2f(640, 10), 8)));
  c = over(c, navy, min(pill(p, vec2f(250, 600), vec2f(230, 650), 16), pill(p, vec2f(770, 600), vec2f(790, 650), 16)));
  c = over(c, coral, box(p, vec2f(110, 90), vec2f(910, 620), 60));
  c = over(c, navy, box(p, vec2f(160, 140), vec2f(710, 570), 60));
  let light = look(image, at);
  let gray = toScreen(light).r;
  c = mix(c, mix(deep, cream, gray), edge(box(p, vec2f(180, 160), vec2f(690, 550), 44)));
  c = over(c, navy, ball(p, vec2f(810, 220), 46));
  c = over(c, navy, ball(p, vec2f(810, 350), 46));
  c = over(c, cream, pill(p, vec2f(810, 220), vec2f(834, 196), 8));
  c = over(c, cream, pill(p, vec2f(810, 350), vec2f(810, 316), 8));
  for (var i = 0; i < 4; i++) { c = over(c, navy, pill(p, vec2f(770, 450 + 30 * f32(i)), vec2f(850, 450 + 30 * f32(i)), 7)); }
  return toLight(vec4f(c, 1));
}
