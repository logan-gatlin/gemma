name Call;
input image: picture;
input two: picture;
input three: picture;

fn tile(c: vec3f, p: vec2f, low: vec2f, high: vec2f, light: vec4f) -> vec3f { return mix(c, paint(light), edge(box(p, low, high, 18))); }
fn place(p: vec2f, low: vec2f, high: vec2f) -> vec2f { return ((p - 0.5 * (low + high)) / (high.y - low.y) * size.y) + 0.5 * size; }
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = blue;
  c = over(c, navy, box(p, vec2f(120, 40), vec2f(900, 580), 36));
  c = over(c, pale, box(p, vec2f(40, 575), vec2f(980, 630), 27));
  c = over(c, deep, box(p, vec2f(410, 575), vec2f(610, 597), 10));
  let a = vec2f(150, 90); let b = vec2f(620, 550);
  c = over(c, yellow, box(p, a - 10, b + 10, 26));
  c = tile(c, p, a, b, look(image, place(p, a, b)));
  let d = vec2f(646, 80); let e = vec2f(876, 308);
  c = tile(c, p, d, e, look(two, place(p, d, e)));
  let f = vec2f(646, 330); let g = vec2f(876, 560);
  c = tile(c, p, f, g, look(three, place(p, f, g)));
  c = over(c, coral, ball(p, vec2f(510, 63), 9));
  return toLight(vec4f(c, 1));
}
