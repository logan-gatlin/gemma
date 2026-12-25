name Pinwheel;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at) - vec2f(510, 340);
  let slice = 6.2831853 / 6;
  let turned = atan2(p.y, p.x) / slice;
  let i = i32(floor(turned) + 6) % 6;
  let a = fract(turned) * slice;
  let q = length(p) * vec2f(cos(a), sin(a));
  let far = wedge(q, vec2f(0, 0), vec2f(290, 0), vec2f(150, 170));
  let tones = array<vec3f, 3>(coral, yellow, cream);
  return toLight(vec4f(tones[i % 3], 1)) * edge(far);
}
