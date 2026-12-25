name Rays;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at) - vec2f(510, 340);
  let slice = 6.2831853 / 16;
  let turned = atan2(p.y, p.x) / slice;
  let r = length(p);
  let far = (abs(fract(turned) - 0.5) - 0.25) * slice * r;
  var c = over(yellow, coral, far);
  c = over(c, navy, r - 60);
  return toLight(vec4f(c, 1));
}
