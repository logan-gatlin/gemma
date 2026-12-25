name Radio;
input sent: color;
input heard: color;
input part: f32;
input close: bool = false;

fn waves(c: vec3f, p: vec2f, at: vec2f, reach: f32, color: vec3f) -> vec3f {
  var made = c;
  for (var i = 0; i < 4; i++) {
    let on = (f32(i) + fract(part)) / 4;
    made = mix(made, color, 0.8 * smoothstep(0, 0.12, on) * smoothstep(1, 0.7, on) * edge(abs(length(p - at) - 70 - reach * on) - 9));
  }
  return made;
}
fn mast(c: vec3f, p: vec2f, foot: vec2f, tall: f32, color: vec3f) -> vec3f {
  let q = (p - foot) / tall;
  var far = min(pill(q, vec2f(0, -0.95), vec2f(-0.24, 0), 0.026), pill(q, vec2f(0, -0.95), vec2f(0.24, 0), 0.026));
  far = min(far, min(pill(q, vec2f(-0.18, -0.24), vec2f(0.18, -0.24), 0.02), pill(q, vec2f(-0.1, -0.56), vec2f(0.1, -0.56), 0.02)));
  far = min(far, min(pill(q, vec2f(-0.18, -0.24), vec2f(0.1, -0.56), 0.016), pill(q, vec2f(-0.24, 0), vec2f(0.18, -0.24), 0.016)));
  return over(over(c, white, far * tall), color, (length(q - vec2f(0, -1)) - 0.12) * tall);
}
fn set_(c: vec3f, p: vec2f, at: vec2f, scale: f32, color: vec3f) -> vec3f {
  let q = (p - at) / scale;
  var made = over(c, white, pill(q, vec2f(60, -70), vec2f(108, -150), 6) * scale);
  made = over(made, white, (length(q - vec2f(108, -150)) - 12) * scale);
  made = over(made, cream, box(q, vec2f(-120, -72), vec2f(120, 78), 26) * scale);
  made = over(made, navy, (length(q - vec2f(-46, 3)) - 54) * scale);
  made = over(made, color, (length(q - vec2f(-46, 3)) - 40) * scale);
  made = over(made, navy, min(pill(q, vec2f(36, -26), vec2f(92, -26), 8), min(pill(q, vec2f(36, 4), vec2f(92, 4), 8), pill(q, vec2f(36, 34), vec2f(92, 34), 8))) * scale);
  return made;
}
fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let color = paint(sent);
  let lamp = paint(heard);
  var c = deep;
  if (close) {
    c = waves(c, p, vec2f(170, 130), 900, color);
    c = over(c, navy, 560 - p.y);
    c = mast(c, p, vec2f(170, 560), 430, color);
    c = set_(c, p, vec2f(660, 420), 2.1, lamp);
  } else {
    c = waves(c, p, vec2f(510, 190), 560, color);
    c = over(c, navy, 520 - p.y);
    c = mast(c, p, vec2f(510, 520), 330, color);
    c = set_(c, p, vec2f(160, 540), 0.95, lamp);
    c = set_(c, p, vec2f(860, 540), 0.95, lamp);
    c = set_(c, p, vec2f(510, 586), 0.95, lamp);
  }
  return toLight(vec4f(c, 1));
}
