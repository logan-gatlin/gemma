name Bar;
input places: array<vec2f>;
input passed: array<f32>;
input limit: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = over(cream, deep, 340 - limit - p.y);
  c = over(c, white, abs(p.y - 340 + limit) - 8);
  for (var i = 0; i < placesCount; i++) {
    c = over(c, select(pale, coral, passed[i] > 0.5), ball(p, vec2f(510 + places[i].x, 340 - places[i].y), 34));
  }
  return toLight(vec4f(c, 1));
}
