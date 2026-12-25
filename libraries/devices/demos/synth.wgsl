name Synthesizer;

fn keys(p: vec2f, low: vec2f, high: vec2f, count: i32) -> vec4f {
  let far = box(p, low, high, 8);
  let wide = (high.x - low.x) / f32(count);
  let x = (p.x - low.x) / wide;
  let i = i32(floor(x));
  var c = over(white, navy, min(fract(x), 1 - fract(x)) * wide - 2.5);
  let n = i32(round(x)) % 7;
  if (n != 0 && n != 3) { c = over(c, navy, max(abs(x - round(x)) * wide - 0.3 * wide, p.y - mix(low.y, high.y, 0.6))); }
  return vec4f(c, edge(far));
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = deep;
  c = over(c, yellow, pill(p, vec2f(-20, 190), vec2f(250, 190), 13));
  c = over(c, coral, box(p, vec2f(190, 80), vec2f(980, 600), 44));
  let k = keys(p, vec2f(230, 330), vec2f(940, 570), 14);
  c = mix(c, k.rgb, k.a);
  for (var i = 0; i < 4; i++) {
    let hub = vec2f(310 + 184 * f32(i), 200);
    let a = select(2.3 * fract(0.41 * f32(i) + 0.2) - 1.2, 0.9, i == 0);
    c = over(c, select(navy, yellow, i == 0), ball(p, hub, 66));
    if (i == 0) { c = over(c, yellow, ring(p, hub, 84, 8)); }
    c = over(c, select(white, navy, i == 0), pill(p - hub, 20 * vec2f(sin(a), -cos(a)), 50 * vec2f(sin(a), -cos(a)), 8));
  }
  return toLight(vec4f(c, 1));
}
