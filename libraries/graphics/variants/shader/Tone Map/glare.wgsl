name Glare;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let far = length(p - vec2f(510, 330));
  var c = toLight(vec4f(blue, 1)).rgb * 0.9;
  let tones = array<vec3f, 5>(coral, yellow, coral, yellow, cream);
  for (var i = 0; i < 5; i++) { c = mix(c, toLight(vec4f(tones[i], 1)).rgb * pow(2.0, 1.5 + 0.75 * f32(i)), edge(far - (300 - 58 * f32(i)))); }
  let hills = min(wedge(p, vec2f(200, 430), vec2f(620, 760), vec2f(-220, 760)), wedge(p, vec2f(820, 470), vec2f(1200, 760), vec2f(440, 760)));
  c = mix(c, toLight(vec4f(navy, 1)).rgb, edge(hills));
  return vec4f(c, 1);
}
