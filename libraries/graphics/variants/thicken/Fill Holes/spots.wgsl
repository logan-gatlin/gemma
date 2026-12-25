name Spots;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let q = vec2f(510 + abs(p.x - 510), p.y);
  let far = min(ball(q, vec2f(630, 250), 160), wedge(q, vec2f(750, 354), vec2f(510, 610), vec2f(510, 200)));
  let cell = floor(p / 57);
  let r = fract(sin(vec2f(dot(cell, vec2f(127.1, 311.7)), dot(cell, vec2f(269.5, 183.3)))) * 43758.55);
  let speck = length(p - (cell + 0.25 + 0.5 * r) * 57) - 4 - 6 * r.x;
  let on = edge(far) * (1 - edge(speck));
  return toLight(vec4f(vec3f(on), 1));
}
