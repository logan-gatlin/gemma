name Blades;
input part: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at) - vec2f(510, 340);
  let slice = 6.2831853 / 6;
  let turned = atan2(p.y, p.x) / slice - part;
  let far = (abs(fract(turned) - 0.5) - 0.25) * slice * length(p);
  var c = over(deep, select(coral, yellow, (i32(floor(turned)) + 12) % 2 == 0), far);
  return toLight(vec4f(c, 1));
}
