name Cut;
input before: array<f32>;
input after: array<f32>;
input low: f32;
input high: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let place = saturate(p.x / 1020) * f32(beforeCount - 1);
  let i = min(i32(place), beforeCount - 2);
  let raw = 340 - mix(before[i], before[i + 1], fract(place));
  let kept = 340 - mix(after[i], after[i + 1], fract(place));
  let slope = length(vec2f(1, (before[i + 1] - before[i]) * f32(beforeCount - 1) / 1020));
  var c = cream;
  c = over(c, vec3f(1, 0.72, 0.6), (raw - p.y) / slope);
  c = over(c, blue, (kept - p.y) / slope);
  c = over(c, coral, abs(p.y - 340 + high) - 7);
  c = over(c, coral, abs(p.y - 340 + low) - 7);
  c = over(c, navy, max(340 - low + 7 - p.y, 0) - 0.5 * f32(p.y > 340 - low + 7));
  return toLight(vec4f(c, 1));
}
