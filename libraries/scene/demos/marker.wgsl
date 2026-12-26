name Marker;
input image: texture;
input position: vec2f;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = toScreen(look(image, at)).rgb;
  let spot = vec2f(510 + position.x, 340 - position.y);
  c = over(c, navy, min(ring(p, spot, 74, 26), pill(p, spot + vec2f(74, -20), vec2f(1040, spot.y - 20), 0) - 0.01));
  c = over(c, yellow, ring(p, spot, 74, 14));
  let q = abs(p - spot);
  c = over(c, yellow, max(min(q.x, q.y) - 6, abs(max(q.x, q.y) - 90) - 26));
  return toLight(vec4f(c, 1));
}
