name Carried;
input first: array<vec2f>;
input after: array<vec2f>;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = navy;
  for (var i = 0; i < firstCount; i++) { c = over(c, deep, pill(p, vec2f(510, 340) + first[i] * vec2f(1, -1), vec2f(510, 340) + after[i] * vec2f(1, -1), 3)); }
  for (var i = 0; i < firstCount; i++) {
    let n = (i + 1) % firstCount;
    c = over(c, pale, pill(p, vec2f(510, 340) + first[i] * vec2f(1, -1), vec2f(510, 340) + first[n] * vec2f(1, -1), 7));
    c = over(c, coral, pill(p, vec2f(510, 340) + after[i] * vec2f(1, -1), vec2f(510, 340) + after[n] * vec2f(1, -1), 11));
  }
  for (var i = 0; i < firstCount; i++) {
    c = over(c, white, ball(p, vec2f(510, 340) + first[i] * vec2f(1, -1), 15));
    c = over(c, yellow, ball(p, vec2f(510, 340) + after[i] * vec2f(1, -1), 26));
  }
  return toLight(vec4f(c, 1));
}
