name Burst;
input tone: color;
input kind: f32;
input flash: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let q = p - vec2f(510, 340);
  var c = navy;
  let turn = abs(fract(atan2(q.y, q.x) * 10 / 6.2831853) - 0.5) - 0.22;
  let far = length(q);
  c = mix(c, over(c, yellow, max(turn * far * 0.6, abs(far - 235) - 40)), flash);
  c = over(c, paint(tone), shape(p, vec2f(510, 340), 150, i32(kind)));
  return toLight(vec4f(c, 1));
}
