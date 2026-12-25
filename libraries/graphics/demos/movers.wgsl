name Movers;
input part: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = ink;
  let tones = array<vec3f, 3>(coral, yellow, pale);
  for (var i = 0; i < 3; i++) {
    let a = 6.2831853 * (part * select(1.0, -1, i == 1) + f32(i) / 3);
    let spot = array<vec2f, 3>(vec2f(240, 230), vec2f(760, 250), vec2f(510, 500))[i] + vec2f(130, 90) * vec2f(cos(a), sin(a));
    let q = p - spot;
    c = over(c, tones[i], length(q) - 112);
    c = over(c, mix(tones[i], navy, 0.8), max(length(q) - 112, min(min(length(q) - 30, abs(length(q) - 74) - 9), min(abs(q.x + q.y) - 8, abs(q.x - q.y) - 8))));
  }
  return toLight(vec4f(c, 1));
}
