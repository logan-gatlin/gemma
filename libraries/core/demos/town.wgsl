name Town;
input night: bool = false;

fn chance(v: vec2f) -> f32 { return fract(sin(dot(v, vec2f(12.99, 78.23))) * 43758.55); }
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = select(pale, ink, night);
  c = over(c, select(cream, cream, night), ball(p, vec2f(850, 110), 62));
  for (var row = 0; row < 5; row++) {
    let base = 250 + 112 * f32(row);
    let wide = 128.0;
    let x = p.x + 64 * f32(row % 2) + 13 * f32(row);
    let i = floor(x / wide);
    let id = vec2f(i, f32(row));
    let q = vec2f(x - (i + 0.5) * wide, p.y);
    let top = base - 78 - 50 * chance(id);
    let tones = array<vec3f, 5>(coral, cream, yellow, blue, peach);
    let roofs = array<vec3f, 5>(navy, coral, deep, navy, blue);
    let kind = i32(floor(chance(id + 7) * 4.99));
    let wall = select(tones[kind], mix(navy, tones[kind], 0.16), night);
    let roof = select(roofs[kind], ink, night);
    c = over(c, wall, max(abs(q.x) - 60, top - q.y));
    c = over(c, roof, wedge(q, vec2f(0, top - 52), vec2f(72, top + 4), vec2f(-72, top + 4)));
    for (var k = 0; k < 4; k++) {
      let spot = vec2f(select(-26.0, 26, k % 2 == 1), top + 34 + 46 * f32(k / 2));
      let on = chance(id * 3 + f32(k)) > 0.35;
      let glass = select(select(navy, deep, kind == 0), select(navy, select(yellow, white, chance(id + f32(k)) > 0.7), on), night);
      c = over(c, glass, box(q, spot - vec2f(12, 15), spot + vec2f(12, 15), 2));
    }
  }
  return toLight(vec4f(c, 1));
}
