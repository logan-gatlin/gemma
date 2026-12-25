name Swirls;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at) / 170;
  let a = p + 0.9 * vec2f(sin(p.y * 1.3 + 1), cos(p.x * 1.1));
  let push = 0.5 + 0.5 * vec2f(sin(a.y * 1.4 + a.x), sin(a.x * 1.7 - 0.6 * a.y));
  return toLight(vec4f(push, 0, 1));
}
