name Stage;
input levels: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = ink;
  let tones = array<vec3f, 5>(coral, yellow, white, pale, coral);
  c = over(c, navy, 560 - p.y);
  for (var i = 0; i < levelsCount; i++) {
    let x = 110 + 200 * f32(i);
    let goal = mix(x, 510, 0.45);
    let beam = wedge(p, vec2f(x, 40), vec2f(goal + 130, 600), vec2f(goal - 130, 600));
    c = mix(c, tones[i], 0.72 * levels[i] * edge(beam) * f32(p.y < 600));
    c = mix(c, tones[i], 0.85 * levels[i] * edge(length((p - vec2f(goal, 600)) / vec2f(1, 0.2)) - 130));
  }
  c = over(c, blue, p.y - 34);
  for (var i = 0; i < levelsCount; i++) {
    let x = 110 + 200 * f32(i);
    let lean = (mix(x, 510, 0.45) - x) / 560;
    let q = vec2f(p.x - x - lean * (p.y - 30), p.y);
    c = over(c, pale, box(q, vec2f(-44, 24), vec2f(44, 112), 14));
    c = over(c, mix(navy, tones[i], levels[i]), box(q, vec2f(-44, 100), vec2f(44, 116), 4));
  }
  return toLight(vec4f(c, 1));
}
