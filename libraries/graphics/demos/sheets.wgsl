name Sheets;
input one: texture;
input two: texture;
input three: texture;
input whole: texture;

fn sheet(c: vec3f, p: vec2f, at: vec2f, scale: f32, image: vec4f, ground: vec3f) -> vec3f {
  let q = p - at;
  let far = box(q, vec2f(-150, -100) * scale, vec2f(150, 100) * scale, 8);
  let base = mix(c, ground, 0.55 + 0.45 * f32(scale > 1.2));
  let full = toScreen(toLight(vec4f(base, 1)) * (1 - image.a) + image).rgb;
  return mix(over(c, navy, far - 6), full, edge(far));
}
fn place(p: vec2f, at: vec2f, scale: f32) -> vec2f { return ((p - at) / scale / vec2f(300, 200) + 0.5) * vec2f(1020, 680); }
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = yellow;
  c = sheet(c, p, vec2f(200, 136), 1.05, look(one, place(p, vec2f(200, 136), 1.05)), white);
  c = sheet(c, p, vec2f(200, 340), 1.05, look(two, place(p, vec2f(200, 340), 1.05)), white);
  c = sheet(c, p, vec2f(200, 544), 1.05, look(three, place(p, vec2f(200, 544), 1.05)), white);
  c = over(c, navy, arrow(p, vec2f(385, 340), vec2f(475, 340), 20));
  c = sheet(c, p, vec2f(740, 340), 1.62, look(whole, place(p, vec2f(740, 340), 1.62)), white);
  return toLight(vec4f(c, 1));
}
