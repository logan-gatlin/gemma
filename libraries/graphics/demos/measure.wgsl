name Measure;
input image: texture;
input measured: vec2f;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = yellow;
  let scale = 660 / measured.x;
  let low = vec2f(290, 40);
  let wide = measured * scale;
  let high = low + wide;
  c = over(c, white, box(p, low - 10, high + 10, 6));
  c = mix(c, paint(look(image, (p - low) / scale)), edge(box(p, low, high, 0)));
  let y = high.y + 76; let x = low.x - 90;
  c = over(c, navy, min(arrow(p, vec2f(510, y), vec2f(low.x, y), 16), arrow(p, vec2f(510, y), vec2f(high.x, y), 16)));
  c = over(c, navy, min(arrow(p, vec2f(x, 250), vec2f(x, low.y), 16), arrow(p, vec2f(x, 250), vec2f(x, high.y), 16)));
  let across = low.x + scale * 100 * clamp(round((p.x - low.x) / scale / 100), 0, floor(measured.x / 100));
  let down = low.y + scale * 100 * clamp(round((p.y - low.y) / scale / 100), 0, floor(measured.y / 100));
  c = over(c, coral, min(pill(p, vec2f(across, high.y + 110), vec2f(across, high.y + 134), 6), pill(p, vec2f(x - 34, down), vec2f(x - 58, down), 6)));
  return toLight(vec4f(c, 1));
}
