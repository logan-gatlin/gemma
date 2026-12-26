name Reel;
input image: texture;
input part: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = navy;
  let light = look(image, vec2f((p.x - 150) / 720, (p.y - 100) / 480) * size);
  c = mix(c, paint(light), edge(box(p, vec2f(150, 100), vec2f(870, 580), 26)));
  let y = (fract((p.y + part * 680) / 113.333) - 0.5) * 113.333;
  c = over(c, cream, min(box(vec2f(p.x, y), vec2f(45, -32), vec2f(105, 32), 12), box(vec2f(p.x, y), vec2f(915, -32), vec2f(975, 32), 12)));
  return toLight(vec4f(c, 1));
}
