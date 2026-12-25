name Fireflies;
input part: f32 = 0;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = ink;
  for (var i = 0; i < 9; i++) { c = over(c, mix(ink, navy, 0.9), tree(p, vec2f(40 + 120 * f32(i), 690), 300 + 190 * fract(f32(i) * 0.43))); }
  let spots = array<vec3f, 6>(vec3f(190, 190, 46), vec3f(420, 340, 30), vec3f(620, 160, 58), vec3f(850, 300, 38), vec3f(700, 480, 26), vec3f(250, 520, 34));
  for (var i = 0; i < 6; i++) { c = mix(c, yellow, edge(ball(p, spots[i].xy, spots[i].z))); }
  return toLight(vec4f(c, 1));
}
