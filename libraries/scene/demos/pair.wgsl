name Pair;
input one: texture;
input two: texture;

fn draw(at: vec2f) -> vec4f {
  let half = 0.5 * size.x;
  let place = vec2f(at.x + select(0.25, -0.25, at.x > half) * size.x, at.y);
  let c = select(look(one, place), look(two, place), at.x > half);
  return mix(c, toLight(vec4f(cream, 1)), saturate(0.004 * size.x - abs(at.x - half) + 0.5));
}
