name Code;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let q = (p - vec2f(720, 340)) / 100;
  let v = sin(1.7 * q.x + sin(1.3 * q.y)) + sin(1.9 * q.y + 1.4 * sin(q.x)) + 0.9 * sin(2.2 * length(q));
  let tones = array<vec3f, 5>(deep, blue, cream, yellow, coral);
  let k = clamp((v + 2.6) / 5.2, 0, 0.999) * 5;
  var c = mix(tones[i32(k)], tones[min(i32(k) + 1, 4)], smoothstep(0.96, 1, fract(k)));
  c = over(c, navy, p.x - 440);
  let widths = array<vec4f, 8>(vec4f(60, 130, 0, 0), vec4f(100, 90, 150, 1), vec4f(100, 170, 60, 2), vec4f(150, 80, 120, 1), vec4f(150, 140, 0, 3), vec4f(100, 60, 0, 2), vec4f(100, 120, 90, 3), vec4f(60, 40, 0, 0));
  let inks = array<vec3f, 4>(coral, yellow, pale, cream);
  for (var i = 0; i < 8; i++) {
    let y = 80 + 75 * f32(i);
    let w = widths[i];
    c = over(c, inks[i32(w.w)], pill(p, vec2f(w.x, y), vec2f(w.x + w.y, y), 13));
    if (w.z > 0) { c = over(c, inks[(i32(w.w) + 2) % 4], pill(p, vec2f(w.x + w.y + 45, y), vec2f(min(w.x + w.y + 45 + w.z, 400), y), 13)); }
  }
  return toLight(vec4f(c, 1));
}
