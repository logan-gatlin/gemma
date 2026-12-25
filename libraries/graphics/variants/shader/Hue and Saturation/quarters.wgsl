name Quarters;
input one: picture;
input two: picture;
input three: picture;
input four: picture;

fn draw(at: vec2f) -> vec4f {
  let part = 2 * at / size;
  let cell = floor(part);
  let place = fract(part) * size;
  let i = i32(cell.x + 2 * cell.y);
  let c = array<vec4f, 4>(look(one, place), look(two, place), look(three, place), look(four, place));
  return c[clamp(i, 0, 3)];
}
