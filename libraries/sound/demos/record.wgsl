name Disc;
input level: array<f32>;
input turn: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = coral;
  let hub = vec2f(330, 340);
  let q = p - hub;
  let far = length(q);
  c = over(c, navy, far - 290);
  let a = fract(atan2(q.x, -q.y) / 6.2831853 + 1);
  let place = (290 - far) / 180;
  if (place > 0 && place < 1) {
    let i = clamp(i32(place * f32(levelCount)), 0, levelCount - 1);
    c = mix(c, blue, 0.35 * f32(abs(fract(a + turn) - 0.5) > 0.42 || abs(fract(a + turn + 0.5) - 0.5) > 0.42));
    c = over(c, ink, abs(fract(place * 6) - 0.5) * 30 - 1.6);
  }
  c = over(c, yellow, far - 104);
  c = over(c, navy, length(q - 62 * vec2f(sin(6.2831853 * turn), -cos(6.2831853 * turn))) - 15);
  c = over(c, white, far - 16);
  for (var i = 0; i < levelCount; i++) {
    let x = 690 + 300 * f32(i) / f32(levelCount - 1);
    let tall = 10 + 240 * level[levelCount - 1 - i];
    c = over(c, white, pill(p, vec2f(x, 340 - tall), vec2f(x, 340 + tall), 100 / f32(levelCount)));
  }
  return toLight(vec4f(c, 1));
}
