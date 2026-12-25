name Between;
input place: array<f32>;
input large: array<f32>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = deep;
  c = over(c, blue, wedge(p, vec2f(-70, 340), vec2f(1000, 122), vec2f(1000, 558)));
  for (var i = 0; i < placeCount; i++) {
    let spot = vec2f(place[i], 340);
    let end = i == 0 || i == placeCount - 1;
    let part = f32(i) / f32(placeCount - 1);
    c = over(c, mix(yellow, coral, part), ball(p, spot, large[i]));
    if (!end) { c = over(c, blue, ball(p, spot, large[i] - 12)); }
  }
  return toLight(vec4f(c, 1));
}
