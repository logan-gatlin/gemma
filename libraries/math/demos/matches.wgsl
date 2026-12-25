name Matches;
input one: array<f32>;
input two: array<f32>;
input same: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let wide = 1020 / f32(oneCount);
  let i = min(i32(p.x / wide), oneCount - 1);
  let x = (f32(i) + 0.5) * wide;
  let yes = same[i] > 0.5;
  var c = navy;
  if (yes) { c = over(c, yellow, box(p, vec2f(x - 0.44 * wide, 40), vec2f(x + 0.44 * wide, 640), 40)); }
  c = over(c, select(blue, coral, yes), shape(p, vec2f(x, 190), 58, i32(one[i])));
  c = over(c, select(blue, coral, yes), shape(p, vec2f(x, 490), 58, i32(two[i])));
  if (yes) { c = over(c, navy, min(box(p, vec2f(x - 34, 318), vec2f(x + 34, 332), 0), box(p, vec2f(x - 34, 346), vec2f(x + 34, 360), 0))); }
  return toLight(vec4f(c, 1));
}
