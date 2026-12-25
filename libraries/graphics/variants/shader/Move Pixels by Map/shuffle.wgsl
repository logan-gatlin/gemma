name Shuffle;

fn draw(at: vec2f) -> vec4f {
  let part = at / size * vec2f(4, 3);
  let cell = floor(part);
  let goal = vec2f((cell.x + 1 + cell.y) % 4, (cell.y + cell.x) % 3);
  let from_ = (goal + fract(part)) / vec2f(4, 3);
  return toLight(vec4f(from_.x, 1 - from_.y, 0, 1));
}
