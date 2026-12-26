name Tray;
input image: texture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = toLight(vec4f(yellow, 1));
  let low = vec2f(270, 36);
  let high = vec2f(750, 356);
  c = mix(c, toLight(vec4f(white, 1)), edge(box(p, low - 18, high + 18, 20)));
  c = mix(c, look(image, (p - low) / (high - low) * size), edge(box(p, low, high, 6)));
  c = mix(c, toLight(vec4f(navy, 1)), edge(arrow(p, vec2f(510, 396), vec2f(510, 560), 40)));
  let tray = min(min(pill(p, vec2f(190, 470), vec2f(190, 620), 24), pill(p, vec2f(830, 470), vec2f(830, 620), 24)), pill(p, vec2f(190, 620), vec2f(830, 620), 24));
  return mix(c, toLight(vec4f(coral, 1)), edge(tray));
}
