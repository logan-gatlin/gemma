name Checks;

fn draw(at: vec2f) -> vec4f {
  let cell = floor(settle(at) / 56.67);
  return toLight(vec4f(mix(white, vec3f(0.86, 0.84, 0.81), abs(cell.x + cell.y) % 2), 1));
}
