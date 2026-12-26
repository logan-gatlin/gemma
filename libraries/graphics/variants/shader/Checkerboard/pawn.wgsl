name Pawn;
input under: texture;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  let body = min(min(ball(p, vec2f(510, 200), 84), box(p, vec2f(410, 270), vec2f(610, 306), 18)), wedge(p, vec2f(510, 210), vec2f(610, 520), vec2f(410, 520)));
  let foot = min(body, box(p, vec2f(370, 500), vec2f(650, 580), 24));
  let shadow = length((p - vec2f(560, 570)) / vec2f(1, 0.16)) - 250;
  var c = toScreen(look(under, at)).rgb;
  c = mix(c, ink, 0.45 * edge(shadow));
  c = over(c, navy, foot - 9);
  c = over(c, coral, foot);
  return toLight(vec4f(c, 1));
}
