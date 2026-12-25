name Trees;
input before: array<f32>;
input after: array<f32>;
input colorsBefore: array<color>;
input colorsAfter: array<color>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = sky(p);
  c = over(c, pale, 300 - p.y);
  c = over(c, white, 340 - p.y);
  c = over(c, deep, 640 - p.y);
  let wide = 1020 / f32(beforeCount);
  let i = min(i32(p.x / wide), beforeCount - 1);
  let foot = (f32(i) + 0.5) * wide;
  c = over(c, displayRGB(colorsBefore[i].rgb), tree(p, vec2f(foot, 296), before[i]));
  c = over(c, displayRGB(colorsAfter[i].rgb), tree(p, vec2f(foot, 636), after[i]));
  return toLight(vec4f(c, 1));
}
