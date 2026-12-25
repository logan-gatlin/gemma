name Flowers;
input back: color = #1c4b7d;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = back;
  let spots = array<vec4f, 4>(vec4f(300, 380, 215, 0), vec4f(720, 230, 175, 1), vec4f(800, 580, 150, 2), vec4f(60, 60, 120, 1));
  for (var i = 0; i < 4; i++) {
    let q = p - spots[i].xy;
    let r = spots[i].z;
    let tones = array<vec3f, 3>(coral, cream, pale);
    let hearts = array<vec3f, 3>(yellow, coral, white);
    let kind = i32(spots[i].w);
    let slice = 6.2831853 / 8;
    let turned = atan2(q.y, q.x) + 0.3 * f32(i);
    let a = turned - slice * round(turned / slice);
    let s = length(q) * vec2f(cos(a), sin(a));
    let leaf = length((s - vec2f(0.62 * r, 0)) / vec2f(2, 1)) - 0.19 * r;
    c = mix(c, toLight(vec4f(tones[kind], 1)), edge(leaf));
    c = mix(c, toLight(vec4f(mix(tones[kind], navy, 0.35), 1)), edge(pill(s, vec2f(0.3 * r, 0), vec2f(0.72 * r, 0), 0.022 * r)));
    c = mix(c, toLight(vec4f(hearts[kind], 1)), edge(length(q) - 0.29 * r));
    c = mix(c, toLight(vec4f(navy, 1)), edge(length(q) - 0.11 * r));
  }
  return c;
}
