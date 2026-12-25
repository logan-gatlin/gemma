name Field;
input weight: array<f32>;
input across: i32 = 15;
input center: vec2f;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = navy;
  let cell = vec2i(floor((p - vec2f(0, 0)) / 68));
  let i = clamp(cell.y, 0, 9) * across + clamp(cell.x, 0, across - 1);
  let spot = (vec2f(cell) + 0.5) * 68;
  c = over(c, mix(blue, yellow, weight[i]), ball(p, spot, 7 + 25 * weight[i]));
  return toLight(vec4f(c, 1));
}
