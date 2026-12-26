name Hand;
input image: texture;
input position: vec2f;

fn draw(at: vec2f) -> vec4f {
  let p = settle(at);
  var c = toScreen(look(image, at)).rgb;
  let tip = vec2f(510 + position.x, 340 - position.y);
  let q = p - tip;
  let hand = min(min(wedge(q, vec2f(0, 0), vec2f(0, 210), vec2f(46, 160)), wedge(q, vec2f(0, 0), vec2f(150, 150), vec2f(46, 160))), pill(q, vec2f(60, 150), vec2f(98, 236), 17));
  c = over(c, navy, hand - 12);
  c = over(c, white, hand - 1);
  return toLight(vec4f(c, 1));
}
