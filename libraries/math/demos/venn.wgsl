name Venn;
input places: array<vec2f>;
input both: array<f32>;
input one: vec2f;
input two: vec2f;
input reach: f32;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let a = ball(p, toPixelOf(one), reach);
  let b = ball(p, toPixelOf(two), reach);
  var c = over(cream, pale, a);
  c = over(c, pale, b);
  c = over(c, blue, max(a, b));
  let cell = 68.0;
  for (var i = 0; i < placesCount; i++) {
    let spot = toPixelOf(places[i]);
    if (distance(spot, p) < 40) { c = over(c, select(white, coral, both[i] > 0.5), ball(p, spot, select(10.0, 25, both[i] > 0.5))); }
  }
  return toLight(vec4f(c, 1));
}
fn toPixelOf(place: vec2f) -> vec2f { return vec2f(510 + place.x, 340 - place.y); }
