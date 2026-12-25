name Sky;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  return toLight(vec4f(over(sky(p), deep, 486 - p.y), 1));
}
