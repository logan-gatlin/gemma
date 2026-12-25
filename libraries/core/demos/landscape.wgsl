name Landscape;
input night: f32 = 0, 0 to 1;
input drift: f32 = 0, 0 to 1;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let dark = saturate(night);
  let shore = 486.0;
  var c = mix(sky(p), mix(ink, navy, edge(200 - p.y)), dark);
  let slide = 40 * sin(6.2831853 * drift);
  let puff = min(pill(p, vec2f(120 + slide, 134), vec2f(278 + slide, 134), 30), pill(p, vec2f(196 + slide, 176), vec2f(330 + slide, 176), 24));
  c = mix(c, mix(white, deep, dark), edge(puff));
  let sun = vec2f(664, 232);
  c = mix(c, mix(coral, cream, dark), edge(length(p - sun) - 96));
  c = mix(c, mix(pale, blue, dark), edge(wedge(p, vec2f(890, 286), vec2f(1290, 570), vec2f(610, 520))));
  c = mix(c, mix(pale, blue, dark), edge(wedge(p, vec2f(410, 232), vec2f(760, 560), vec2f(60, 560))));
  let snow = max(wedge(p, vec2f(410, 232), vec2f(760, 560), vec2f(60, 560)), p.y - 300 - 14 * (abs(fract(p.x / 54) - 0.5) * 4 - 1));
  c = mix(c, mix(white, pale, dark), edge(snow));
  c = mix(c, mix(blue, deep, dark), edge(wedge(p, vec2f(684, 358), vec2f(1010, 560), vec2f(410, 560))));
  c = mix(c, mix(deep, navy, dark), edge(shore - p.y));
  let glow = mix(coral, cream, dark);
  let sway = 10 * sin(6.2831853 * drift);
  c = mix(c, glow, edge(min(min(pill(p, vec2f(572 + sway, 530), vec2f(752 + sway, 530), 8), pill(p, vec2f(612 - sway, 566), vec2f(716 - sway, 566), 8)), pill(p, vec2f(640 + sway, 602), vec2f(690 + sway, 602), 8))));
  let hill = length((p - vec2f(170, 860)) / vec2f(1.55, 1)) - 268;
  c = mix(c, mix(navy, ink, dark), edge(min(min(tree(p, vec2f(76, 606), 262), tree(p, vec2f(252, 612), 230)), tree(p, vec2f(164, 600), 322))));
  c = mix(c, mix(ink, ink * 0.6, dark), edge(hill));
  for (var i = 0; i < 13; i++) {
    let k = f32(i) / 12;
    let lamp = vec2f(-20 + 1060 * k, 330 + 400 * k * (1 - k));
    c = mix(c, select(yellow, coral, i % 3 == 1), dark * edge(length(p - lamp) - 11));
  }
  return toLight(vec4f(c, 1));
}
