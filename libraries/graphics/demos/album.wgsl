name Album;
input image: texture;

fn turned(p: vec2f, a: f32) -> vec2f { return vec2f(p.x * cos(a) - p.y * sin(a), p.x * sin(a) + p.y * cos(a)); }
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = coral;
  let far = turned(p - vec2f(540, 350), -0.16);
  c = over(c, navy, box(far, vec2f(-350, -270), vec2f(350, 280), 10));
  let q = turned(p - vec2f(510, 335), 0.09);
  c = over(c, white, box(q, vec2f(-370, -280), vec2f(370, 280), 10));
  let light = look(image, (q / vec2f(690, 460) + 0.5) * size);
  c = mix(c, paint(light), edge(box(q, vec2f(-340, -250), vec2f(340, 203), 0)));
  c = mix(c, yellow, 0.92 * edge(box(q, vec2f(-90, -316), vec2f(90, -250), 0)));
  return toLight(vec4f(c, 1));
}
