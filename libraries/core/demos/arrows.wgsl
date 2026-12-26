name Arrows;
input image: texture;
input motionMap: texture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = mix(toScreen(look(image, at)).rgb, navy, 0.2);
  let cell = 68.0;
  let spot = (floor(p / cell) + 0.5) * cell;
  let way = look(motionMap, spot / vec2f(1020, 680) * size).rg * -1.0;
  let far = length(way);
  if (far > 2) {
    let d = way / far * clamp(far * 3.4, 26, 33);
    c = over(c, white, arrow(p, spot - d, spot + d, 8));
  } else { c = over(c, blue, ball(p, spot, 4)); }
  return toLight(vec4f(c, 1));
}
